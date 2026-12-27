"""How a tender becomes a bid, and what a conversion only writes in another way."""

import re
from collections.abc import Callable
from decimal import ROUND_HALF_UP, Decimal
from functools import partial
from typing import Any, TypeAlias

from bimrails_gaeb import (
    Address,
    Article,
    AwardInfo,
    BillOfQuantities,
    CatalogueAssignment,
    Category,
    Content,
    ContractParty,
    CostDetermination,
    CostEntry,
    CostSection,
    Creation,
    Description,
    Document,
    Entry,
    Invoice,
    Item,
    LotGroup,
    MarkedQuantity,
    MarkupItem,
    Price,
    Product,
    Project,
    Text,
    TextComplement,
    TextNode,
    Totals,
    WageChangeGroup,
    edit,
    find_all,
)
from gaeb_schemas import (
    PHASES,
    Edition,
    has_costs,
    is_invoice,
    is_time_contract,
    kind_of,
)
from hypothesis import strategies as st
from lxml import etree

Step: TypeAlias = Callable[[Document], Document]

# The entries for which the bidder of a time contract gives a markup.
MARKED_UP = Entry.Category | Entry.ContractorMarkup
WITH_TOTALS = (BillOfQuantities, Category, LotGroup)


def _every(kind: type, /, **missing: Any) -> Step:
    """Fills in missing fields in every value of a class."""

    def change(it: Any) -> Any:
        return it.__replace__(
            **{name: getattr(it, name) or missing[name] for name in missing}
        )

    return lambda document: edit(document, kind, change)


ADDRESS = Address(name="Bau GmbH", street="Weg 1", postal_code="1", city="Ulm")


def in_phase(document: Document, edition: Edition, phase: str) -> Document:
    """The document with another version and phase, and the same content."""
    document = document.__replace__(version=edition.name, kind=kind_of(phase))
    return with_numbering(document, phase)


def with_numbering(document: Document, phase: str) -> Document:
    """Says how the phase numbers the costs. Phases without costs do not say it."""
    costs = document.cost_determination
    if has_costs(phase):
        costs = costs or CostDetermination()
    if not costs:
        return document
    numbers: Any = "full" if phase.endswith(".2") else "part"
    numbers = numbers if has_costs(phase) else None
    return document.__replace__(cost_determination=costs.__replace__(numbers=numbers))


def without_empty_award(document: Document, phase: str) -> Document:
    """In phase 31 the award has no element, so an empty one is the same as none."""
    # A bid can still have what its file does not contain.
    file = Document.from_xml(document.to_xml()) if document.kind == "bid" else document
    is_nothing = phase == "31" and file.award == AwardInfo()
    return document.__replace__(award=None) if is_nothing else document


def as_written_in(document: Document, phase: str) -> Document:
    """The same content in the way that another phase expresses it."""
    document = with_numbering(document, phase)
    ways = [
        _with_bill_in_place,
        _with_cash_discounts,
        _with_billed_parts,
        _with_numbers,
        _with_references,
        _with_discounts,
        _with_common_items,
    ]
    for way in ways:
        document = way(document, phase)
    return document


def _with_bill_in_place(document: Document, phase: str) -> Document:
    """Moves the bill into the cost determination or out of it, as the phase needs.

    The currency of the bill and the catalogues that it uses are next to it.
    """
    bill, costs = document.bill_of_quantities, document.cost_determination
    if has_costs(phase) and bill:
        costs = costs or CostDetermination()
        bills = [*costs.bills_of_quantities, bill]
        currency, award = costs.currency, document.award
        if award and not currency:
            currency, award = award.currency, award.__replace__(currency=None)
        costs = costs.__replace__(bills_of_quantities=bills, currency=currency)
        return document.__replace__(
            award=None if award == AwardInfo() else award,
            bill_of_quantities=None,
            cost_determination=costs,
        )
    if has_costs(phase) or bill or not costs:
        return document
    bills = costs.bills_of_quantities
    if len(bills) != 1:
        return document
    bill, award = bills[0], document.award
    if costs.currency:
        award = award or AwardInfo()
        award = award.__replace__(currency=award.currency or costs.currency)
    alone = Document(
        version=document.version, kind=document.kind, bill_of_quantities=bill
    )
    used = {it.catalogue_id for it in find_all(alone, CatalogueAssignment)}
    own = {it.id for it in bill.catalogues}
    catalogues = [it for it in costs.catalogues if it.id in used - own]
    bill = bill.__replace__(catalogues=[*bill.catalogues, *catalogues])
    costs = costs.__replace__(bills_of_quantities=())
    return document.__replace__(
        award=award, bill_of_quantities=bill, cost_determination=costs
    )


def _with_cash_discounts(document: Document, phase: str) -> Document:
    """Moves the cash discounts of the award to a new invoice."""
    award = document.award
    if not is_invoice(phase) or not award or not award.cash_discounts:
        return document
    invoice = document.invoice or Invoice()
    return document.__replace__(
        award=award.__replace__(cash_discounts=()),
        invoice=invoice.__replace__(cash_discounts=award.cash_discounts),
    )


def _with_billed_parts(document: Document, phase: str) -> Document:
    """Reduces the quantities that a markup applies to as far as a new invoice bills them.

    Without a quantity, the markup applies to all that is billed of the item.
    """
    if not is_invoice(phase) or is_invoice(PHASES[document.kind]):
        return document
    items = {it.id: it for it in find_all(document, Item)}

    def change(marked: MarkedQuantity) -> MarkedQuantity:
        item = items.get(marked.item)
        if not item or not item.quantity or not marked.quantity:
            return marked
        part, ordered = Decimal(marked.quantity), Decimal(item.quantity)
        if part == ordered:
            return marked.__replace__(quantity=None)
        if not item.billed_quantity or not ordered:
            return marked
        billed = part * Decimal(item.billed_quantity) / ordered
        billed = billed.quantize(Decimal("0.001"), ROUND_HALF_UP)
        return marked.__replace__(quantity=str(billed))

    return edit(document, MarkedQuantity, change)


def _with_discounts(document: Document, phase: str) -> Document:
    """Writes the markups of a time contract as discounts, if the phase has only these."""
    if not is_time_contract(PHASES[document.kind]) or is_time_contract(phase):
        return document
    return edit(
        document,
        BillOfQuantities,
        lambda it: it.__replace__(content=_with_discount(it.content, None)),
    )


def _with_discount(value: Any, above: str | None) -> Any:
    """The value without markups. `above` is the markup of the category."""
    if isinstance(value, tuple):
        return [_with_discount(it, above) for it in value]
    if isinstance(value, Entry.Item):
        item, price = value.value, value.value.price
        markup = _markup(item) or above
        if markup and price and price.unit is not None:
            # The prices of a time contract have no discount yet.
            discount = f"{-Decimal(markup).normalize():f}"
            price = price.__replace__(discount_percent=discount)
            item, markup = item.__replace__(price=price), None
        return Entry.Item(item.__replace__(markup=markup))
    if isinstance(value, Category):
        content = _with_discount(value.content, _markup(value) or above)
        return value.__replace__(content=content, markup=None)
    if isinstance(value, Content.Categories | Content.Items | Entry.Category):
        return type(value)(_with_discount(value.value, above))
    return value


def _markup(it: Item | Category) -> str | None:
    """The markup in percent. A zero is the same as none."""
    return it.markup if it.markup and Decimal(it.markup) else None


def _with_common_items(document: Document, phase: str) -> Document:
    """Replaces the entries that only master agreements have."""
    if is_time_contract(phase) or phase[0] == "5":
        return document

    def change(entry: Entry) -> Entry:
        if isinstance(entry, Entry.Hourly):
            flags = entry.value.flags.__replace__(hourly="Yes")
            return Entry.Item(entry.value.__replace__(flags=flags))
        if isinstance(entry, Entry.ClientMarkup | Entry.ContractorMarkup):
            return Entry.MarkupItem(entry.value.__replace__(kind="ListInSubQty"))
        return entry

    return edit(document, Entry, change)


def _with_numbers(document: Document, phase: str) -> Document:
    """Gives sections and elements the numbers that the phase needs."""
    costs = document.cost_determination
    if not has_costs(phase) or not costs:
        return document
    content = [_with_number(entry, "", phase) for entry in costs.content]
    return document.__replace__(cost_determination=costs.__replace__(content=content))


def _with_references(document: Document, phase: str) -> Document:
    """Gives the items of a call order their numbers in the time contract."""
    if phase != "86ZE" or document.kind == "call order":
        return document
    for kind in (Item, MarkupItem):
        document = edit(document, kind, _with_reference)
    return document


def _with_reference(item: Any) -> Any:
    number = item.full_number
    if number and not re.fullmatch(r"[0-9]+(\.[0-9]+)*", number):
        number = None
    if number is None and item.description is None:
        return item
    description = item.description or Description()
    new = description.__replace__(catalogue_number=number)
    return item.__replace__(description=new)


def _with_number(value: Any, above: str, phase: str) -> Any:
    if isinstance(value, CostEntry):
        return type(value)(_with_number(value.value, above, phase))
    part, full = value.number, value.full_number
    joined = None if part is None else ".".join(filter(None, [above, part]))
    if above and part == "":
        joined = f"{above}."
    own = joined if full is None else full
    if phase.endswith("2"):
        full = own
    elif part is None:
        part = full.removeprefix(f"{above}.") if full and above else full
        # A number that is not below the one above it cannot be put together again.
        full = full if above and part == full else None
    elif full == joined:
        full = None
    field = "content" if isinstance(value, CostSection) else "elements"
    own = above if own is None else own
    below = [_with_number(it, own, phase) for it in getattr(value, field)]
    return value.__replace__(number=part, full_number=full, **{field: below})


def can_be_answered(tender: etree._Element) -> bool:
    """Whether the bidder only has to complete long texts, as GAEB requires."""
    in_short_text = "{*}Award//{*}OutlTxt//{*}TextComplement[@Kind='Bidder']"
    return tender.find(in_short_text) is None


def steps_to_a_bid(document: Document, data: st.DataObject) -> list[Step]:
    """Everything a bidder fills in, item by item and in random order."""
    amounts = st.decimals(0, 9999, places=2).map(str)
    words = st.text("abcäß", min_size=1, max_size=9)

    percent = st.decimals(-99, 99, places=2).map(str)
    is_time = is_time_contract(PHASES[document.kind])
    entries = find_all(document, Entry)
    hourly = {it.value.id for it in entries if isinstance(it, Entry.Hourly)}

    def offer(item: Item) -> Step:
        price = Price(unit=data.draw(amounts))
        product = Product(articles=[Article(brand=data.draw(words), outline=Text())])
        answer: dict[str, Any] = {"price": price}
        if not is_time:
            answer |= {"product": product, "sustainability": ()}
        elif item.id not in hourly:
            # The client has set the price.
            answer = {"markup": data.draw(percent)}

        def change(other: Item) -> Item:
            return other.__replace__(**answer) if other.id == item.id else other

        return lambda document: edit(document, Item, change)

    def fill(complement: TextComplement) -> TextComplement:
        if complement.completed_by != "Bidder":
            return complement
        answer = Text.from_str(data.draw(words))
        return complement.__replace__(body=Text(content=[TextNode.Paragraph(answer)]))

    bidder = ContractParty(address=ADDRESS)
    steps: list[Step] = [
        *map(offer, find_all(document, Item)),
        lambda document: edit(document, TextComplement, fill),
        lambda document: document.__replace__(contractor=bidder),
        # A bid needs the name of the project, which the tender may lack.
        _every(Project, name="Neubau"),
        _every(WageChangeGroup, factor="1"),
    ]
    if is_time:
        markup = data.draw(percent)
        steps += [_every(kind, markup=markup) for kind in (Category, MarkupItem)]
        steps.append(_every(AwardInfo, bid_date="2026-12-24"))
        steps.append(_every(Creation, time="12:00:00", software="a", converter="b"))
    else:
        # Not every bidder repeats the VAT rate of the client.
        totals = Totals(vat_percent=data.draw(st.none() | st.just("7")))
        steps += [
            partial(edit, kind=kind, change=lambda it: it.__replace__(totals=totals))
            for kind in WITH_TOTALS
        ]
    return data.draw(st.permutations(steps))


def with_leading_zeros(bid: bytes) -> bytes:
    """The bid with zeros in front of its numbers, if this leaves them unique."""
    root = etree.fromstring(bid)
    entries = [it for it in root.iter() if it.get("RNoPart", "").isdecimal()]
    numbers = {it.get("RNoPart", "") for it in entries}
    if len(set(map(int, numbers))) < len(numbers):
        return bid
    for it in entries:
        it.set("RNoPart", f"0{it.get('RNoPart')}")
    return etree.tostring(root)


def vat_rates(document: Document) -> list[str | None]:
    """The VAT rates of the bill, its categories and lot groups."""
    parts = [part for kind in WITH_TOTALS for part in find_all(document, kind)]
    return [part.totals.vat_percent for part in parts]


def answers(document: Document) -> list[Any]:
    """The prices, markups, products and text complements of the bidder."""
    texts = find_all(document, TextComplement)
    items = find_all(document, Item)
    entries = find_all(document, Entry)
    return [
        *[it.value.markup for it in entries if isinstance(it, MARKED_UP)],
        *[text.body for text in texts if text.completed_by == "Bidder"],
        *[it.markup or (it.price.unit if it.price else None) for it in items],
        *[item.product.articles[0].brand if item.product else None for item in items],
    ]


def without_answers(document: Document) -> Document:
    """The document without the answers of the bidder."""

    def clear(complement: TextComplement) -> TextComplement:
        if complement.completed_by != "Bidder":
            return complement
        return complement.__replace__(body=None, value=None, empty=None)

    def clear_item(item: Item) -> Item:
        # Both sides can fill in these fields; the bidder's value replaces the client's.
        # Only the prices that a markup is requested for are those of the client.
        price = item.price if item.markup_requested else None
        is_free = item.quantity_to_be_determined == "Yes"
        return item.__replace__(
            quantity=None if is_free else item.quantity,
            price=price,
            markup=None,
            product=None,
            sustainability=(),
            vat_percent=None,
        )

    def clear_markup(entry: Entry) -> Entry:
        if not isinstance(entry, MARKED_UP):
            return entry
        kind: Any = type(entry)
        return kind(entry.value.__replace__(markup=None))

    for kind in WITH_TOTALS:
        document = edit(document, kind, lambda part: part.__replace__(totals=Totals()))
    document = edit(document, WageChangeGroup, lambda it: it.__replace__(factor=None))
    document = edit(document, AwardInfo, lambda it: it.__replace__(bid_date=None))
    document = edit(document, Entry, clear_markup)
    document = edit(document, Item, clear_item)
    document = edit(document, TextComplement, clear)
    return document.__replace__(contractor=None)
