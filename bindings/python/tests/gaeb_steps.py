"""How a tender becomes a bid, and what a conversion only writes in another way."""

import re
from collections.abc import Callable
from functools import partial
from typing import Any, TypeAlias

from bimrails_gaeb import (
    Address,
    Article,
    AwardInfo,
    BillOfQuantities,
    Category,
    ContractParty,
    CostDetermination,
    CostEntry,
    CostSection,
    Description,
    Document,
    Entry,
    Item,
    LotGroup,
    MarkupItem,
    MaterialItem,
    Price,
    Product,
    Project,
    Span,
    Text,
    TextComplement,
    TextNode,
    Totals,
    WageChangeGroup,
    edit,
    find_all,
)
from gaeb_schemas import is_time_contract
from hypothesis import strategies as st
from lxml import etree

Step: TypeAlias = Callable[[Document], Document]

# The entries for which the bidder of a time contract gives a markup.
MARKED_UP = Entry.Category | Entry.Material | Entry.ContractorMarkup
WITH_TOTALS = (BillOfQuantities, Category, LotGroup)


def _every(kind: type, /, **missing: Any) -> Step:
    """Fills in missing fields in every value of a class."""

    def change(it: Any) -> Any:
        return it.__replace__(
            **{name: getattr(it, name) or missing[name] for name in missing}
        )

    return lambda document: edit(document, kind, change)


ADDRESS = Address(name="Bau GmbH", street="Weg 1", postal_code="1", city="Ulm")


def has_costs(phase: str) -> bool:
    """Whether the files of a phase contain the costs of a project."""
    return phase[:2] in {"50", "51"}


def without_empty_award(document: Document, phase: str) -> Document:
    """In phase 31 the award has no element, so an empty one is the same as none."""
    is_nothing = phase == "31" and document.award == AwardInfo()
    return document.__replace__(award=None) if is_nothing else document


def with_bill_in_place(document: Document, phase: str) -> Document:
    """Moves the bill into the cost determination or out of it, as the phase needs."""
    bill, costs = document.bill_of_quantities, document.cost_determination
    if has_costs(phase) and bill:
        costs = costs or CostDetermination()
        bills = [*costs.bills_of_quantities, bill]
        costs = costs.__replace__(bills_of_quantities=bills)
        return document.__replace__(bill_of_quantities=None, cost_determination=costs)
    if has_costs(phase) or bill or not costs:
        return document
    bills = costs.bills_of_quantities
    if len(bills) != 1:
        return document
    costs = costs.__replace__(bills_of_quantities=())
    return document.__replace__(bill_of_quantities=bills[0], cost_determination=costs)


def with_numbers(document: Document, phase: str) -> Document:
    """Gives sections and elements the numbers that the phase needs."""
    costs = document.cost_determination
    if not has_costs(phase) or not costs:
        return document
    content = [_with_number(entry, "", phase) for entry in costs.content]
    return document.__replace__(cost_determination=costs.__replace__(content=content))


def with_references(document: Document, phase: str) -> Document:
    """Gives the items of an individual order their numbers in the time contract."""
    if phase != "86ZE" or document.phase == phase:
        return document
    bill = document.bill_of_quantities
    if not bill:
        return document
    return document.__replace__(bill_of_quantities=_with_reference(bill, []))


def _with_reference(value: Any, above: list[str]) -> Any:
    if isinstance(value, tuple):
        return [_with_reference(it, above) for it in value]
    if hasattr(value, "__match_args__"):
        return type(value)(_with_reference(value.value, above))
    if isinstance(value, Item | MarkupItem | MaterialItem):
        return _with_own_reference(value, above)
    if isinstance(value, Category):
        above = [*above, value.number or ""]
    if getattr(value, "content", None) is None:
        return value
    return value.__replace__(content=_with_reference(value.content, above))


def _with_own_reference(item: Any, above: list[str]) -> Any:
    number = ".".join([*above, item.number or ""])
    if item.index is not None or not re.fullmatch(r"[0-9]+(\.[0-9]+)*", number):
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
        full = None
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
    is_time = is_time_contract(document.phase)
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
        span = TextNode.Span(Span(text=data.draw(words)))
        return complement.__replace__(
            body=Text(content=[TextNode.Paragraph(Text(content=[span]))])
        )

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
        kinds = (Category, MaterialItem, MarkupItem)
        steps += [_every(kind, markup=markup) for kind in kinds]
        steps.append(_every(AwardInfo, bid_date="2026-12-24"))
    else:
        # Not every bidder repeats the VAT rate of the client.
        totals = Totals(vat_percent=data.draw(st.none() | st.just("7")))
        steps += [
            partial(edit, kind=kind, change=lambda it: it.__replace__(totals=totals))
            for kind in WITH_TOTALS
        ]
    return data.draw(st.permutations(steps))


def vat_rates(document: Document) -> list[str | None]:
    """The VAT rates of the bill, its categories and lot groups."""
    parts = [part for kind in WITH_TOTALS for part in find_all(document, kind)]
    return [part.totals.vat_percent for part in parts]


def answers(document: Document) -> list[str | None]:
    """The prices, markups, products and text complements of the bidder."""
    texts = find_all(document, TextComplement)
    items = find_all(document, Item)
    entries = find_all(document, Entry)
    return [
        *[it.value.markup for it in entries if isinstance(it, MARKED_UP)],
        *[str(text.body) for text in texts if text.completed_by == "Bidder"],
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
        return item.__replace__(
            price=price, markup=None, product=None, sustainability=(), vat_percent=None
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
