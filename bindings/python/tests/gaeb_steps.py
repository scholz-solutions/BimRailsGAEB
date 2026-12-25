"""The steps in which people turn a file into the next one."""

import re
from collections.abc import Callable
from typing import Any, TypeAlias

from bimrails_gaeb import (
    Address,
    Article,
    AwardInfo,
    Bank,
    BillOfQuantities,
    Breakdown,
    CatalogueAssignment,
    Category,
    Content,
    ContractParty,
    CostBasis,
    CostDetermination,
    CostElement,
    CostEntry,
    CostSection,
    Creation,
    Currency,
    Description,
    Document,
    IndividualOrder,
    Invoice,
    InvoiceShare,
    Item,
    LifeCycleStage,
    LotGroup,
    MarkupItem,
    MasterAgreement,
    MasterAgreementItem,
    MasterAgreementItems,
    MaterialItem,
    NamedAddress,
    Order,
    OrderItem,
    PerformanceDescription,
    Price,
    Product,
    Project,
    ProjectItemReference,
    Property,
    QuantityDeterminationInfo,
    QuantitySplit,
    RawMaterialPrice,
    Remark,
    Site,
    Span,
    SubDescription,
    SustainabilityIndicator,
    Text,
    TextComplement,
    TextNode,
    Totals,
    WageChangeGroup,
    Weight,
    edit,
    find_all,
)
from gaeb_schemas import is_invoice, is_time_contract, is_trade
from hypothesis import strategies as st
from lxml import etree

Step: TypeAlias = Callable[[Document], Document]


def _every(kind: type, /, **missing: Any) -> Step:
    """Fills in missing fields in every value of a class."""

    def change(it: Any) -> Any:
        return it.__replace__(
            **{name: getattr(it, name) or missing[name] for name in missing}
        )

    return lambda document: edit(document, kind, change)


ADDRESS = Address(name="Bau GmbH", street="Weg 1", postal_code="1", city="Ulm")
TOTALS = Totals(vat="19")
BREAKDOWN = [Breakdown(kind="Item", length="4", numeric="Yes")]
LABEL = Text(
    content=[TextNode.Paragraph(Text(content=[TextNode.Span(Span(text="Mauerwerk"))]))]
)
TEXTS = Text(content=[TextNode.Text(LABEL)])
DESCRIPTION = Description(outline=TEXTS, detail=TEXTS, catalogue_number="1.1")


def _add_quantity(sub: SubDescription) -> SubDescription:
    requested = None if sub.quantity_to_be_determined else "Yes"
    return sub.__replace__(
        quantity=sub.quantity or "1",
        quantity_requested=sub.quantity_requested or requested,
    )


def _add_duration(agreement: MasterAgreement) -> MasterAgreement:
    duration = agreement.duration or (None if agreement.end else "1")
    return agreement.__replace__(duration=duration)


def _add_leading_description(item: Item) -> Item:
    is_leading = "Yes" if item.sub_descriptions else None
    return item.__replace__(leading_description=is_leading)


def _add_first_lot(bill: Any) -> Any:
    # A lot group refers to lots of its bill by their identifiers.
    entries = [entry.value for entry in bill.content.value]
    lots = [it.id for it in entries if isinstance(it, Category)] or [bill.id or "new"]
    groups = [
        group.__replace__(lots=group.lots or lots[:1]) for group in bill.lot_groups
    ]
    return bill.__replace__(lot_groups=groups)


def _add_number(value: Any) -> Any:
    if value.number is not None or value.full_number is not None:
        return value
    return value.__replace__(number="1")


def with_missing_numbers(document: Document) -> Document:
    """Gives a number to the sections and elements that have none."""
    return edit(edit(document, CostSection, _add_number), CostElement, _add_number)


def _add_costs(costs: CostDetermination) -> Step:
    return lambda it: it.__replace__(cost_determination=it.cost_determination or costs)


def _add_bill(bill: BillOfQuantities) -> Step:
    def add(document: Document) -> Document:
        # The document may already have a bill in another place.
        document = with_bill_in_place(document, "80")
        return document.__replace__(
            bill_of_quantities=document.bill_of_quantities or bill
        )

    return add


def _add_texts(description: Description) -> Description:
    if description.detail or description.outline:
        return description
    return description.__replace__(detail=TEXTS)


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
    document = with_bill_in_place(document, phase)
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
    field = "items" if isinstance(value, MasterAgreementItems) else "content"
    below = getattr(value, field, None)
    if below is None:
        return value
    return value.__replace__(**{field: _with_reference(below, above)})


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


def _add_hours(item: MasterAgreementItem) -> MasterAgreementItem:
    if not isinstance(item, MasterAgreementItem.Hourly):
        return item
    return MasterAgreementItem.Hourly(item.value.__replace__(unit="h"))


def _add_marked_item(document: Document) -> Document:
    # A markup under a time contract refers to items of the bill. The schema accepts
    # any identifier.
    own = [bill.id or "new" for bill in find_all(document, BillOfQuantities)][:1]
    return edit(document, MarkupItem, lambda it: it.__replace__(items=it.items or own))


def _steps_to_a_time_contract(phase: str) -> list[Step]:
    """Adds what only the files of a time contract require."""
    day = "2026-12-24"
    # A time contract allows only one of the values that other phases have.
    terms = {"procedure": "OpenCall", "currency": Currency(code="EUR")}
    agreement: dict[str, Any] = {
        "label": LABEL,
        "description": LABEL,
        "start": day,
        "end": day,
        "date": day,
    }
    new_agreement = MasterAgreement(bidding_up_down="Yes", **agreement)
    award: dict[str, Any] = {
        "bid_date": day,
        "contract_number": "1",
        "contract_date": day,
        "master_agreement": new_agreement,
    }
    new_award = AwardInfo(**award, **terms)
    site = Site(construction=NamedAddress(address=ADDRESS))
    order = IndividualOrder() if phase == "86ZE" else None
    return [
        lambda it: it.__replace__(award=it.award or new_award),
        lambda it: it.__replace__(sites=it.sites or [site]),
        lambda it: it.__replace__(individual_order=it.individual_order or order),
        _add_marked_item,
        lambda it: edit(it, MasterAgreementItem, _add_hours),
        lambda it: edit(it, AwardInfo, lambda own: own.__replace__(**terms)),
        lambda it: edit(
            it, MasterAgreement, lambda own: own.__replace__(bidding_up_down="Yes")
        ),
        lambda it: edit(
            it, BillOfQuantities, lambda own: own.__replace__(breakdown=BREAKDOWN)
        ),
        _every(AwardInfo, **award),
        _every(MasterAgreement, **agreement),
        _every(Creation, date=day, time="14:00:00", software="a", converter="b"),
        _every(ContractParty, award_number="1"),
        _every(BillOfQuantities, date=day),
        _every(Category, markup_requested="Yes"),
        _every(Item, markup_requested="Yes", markup="1", description=DESCRIPTION),
        _every(Item, quantity="1", predicted_quantity="1", price=Price(unit="1")),
        _every(MaterialItem, predicted_total="1", markup="1", description=DESCRIPTION),
        _every(Description, detail=TEXTS, outline=TEXTS, catalogue_number="1.1"),
    ]


def steps_to_a_valid_file(phase: str) -> list[Step]:
    """Adds everything that a file may lack in a phase; existing values stay."""
    party = ContractParty(address=ADDRESS, award_number="1")
    takeoffs = QuantityDeterminationInfo(method="REB23003-2009")
    bill = BillOfQuantities(
        id="new",
        name="LV",
        title="LV",
        date="2026-12-24",
        outline_completeness="AllTxt",
        breakdown=BREAKDOWN,
        content=Content.Items([]),
        totals=TOTALS,
        quantity_determination=takeoffs,
    )
    costs = CostDetermination(id="costs", name="KE")
    assignment = CatalogueAssignment(catalogue_id="1", code="1")
    place = NamedAddress(address=ADDRESS, tax_number="1")
    invoice: dict[str, Any] = {
        "number": "1",
        "date": "2026-12-24",
        "kind": "single invoice",
        "service_start": "2026-12-01",
        "service_end": "2026-12-24",
        "issuer": place,
        "recipient": place,
        "shares": [InvoiceShare(kind="subtotal", label="", amount="1")],
        "currency": Currency(code="EUR"),
        "total_gross": "1",
    }
    new_invoice = Invoice(**invoice) if is_invoice(phase) else None
    if is_trade(phase):
        order = Order(inquiry_kind="project-inquires")
        add_content = lambda it: it.__replace__(order=it.order or order)
    else:
        add_content = _add_costs(costs) if has_costs(phase) else _add_bill(bill)
    steps: list[Step] = [
        lambda it: it.__replace__(contractor=it.contractor or party),
        lambda it: it.__replace__(owner=it.owner or party),
        add_content,
        lambda it: it.__replace__(invoice=it.invoice or new_invoice),
        _every(CostDetermination, id="costs", name="KE"),
        _every(CostBasis, date="2026-12-24"),
        _every(CostSection, label=LABEL),
        _every(CostElement, label=LABEL),
        _every(Property, name="Fläche", unit="m2"),
        _every(ProjectItemReference, bill="LV", number="1"),
        _every(CostElement, unit="m2"),
        _every(ContractParty, address=ADDRESS),
        _every(NamedAddress, address=ADDRESS, tax_number="1", registration_number="1"),
        _every(Address, street="Weg 1", postal_code="1", city="Ulm"),
        _every(Bank, bank_code="1", account_number="1"),
        _every(MasterAgreement, label=LABEL, start="2026-12-24"),
        _every(Project, name="Neubau"),
        _every(BillOfQuantities, title="LV", outline_completeness="AllTxt"),
        _every(BillOfQuantities, breakdown=BREAKDOWN),
        _every(BillOfQuantities, id="new", name="LV"),
        _every(BillOfQuantities, quantity_determination=takeoffs),
        _every(QuantityDeterminationInfo, method="REB23003-2009"),
        _every(Category, label=LABEL),
        _every(Item, unit="m2"),
        _every(QuantitySplit, catalogue_assignments=[assignment]),
        _every(MarkupItem, kind="AllInCat", markup="1"),
        _every(PerformanceDescription, label="Mauern", descriptions=[DESCRIPTION]),
        _every(Article, outline=Text()),
        _every(WageChangeGroup, factor="1"),
        _every(SustainabilityIndicator, value="1", unit="kg"),
        _every(LifeCycleStage, value="1"),
        _every(Order, inquiry_kind="project-inquires"),
        _every(OrderItem, quantity="1", unit="MTR"),
        _every(Invoice, **invoice),
        _every(RawMaterialPrice, weight=Weight(value="100", unit="KGM")),
        *[
            _every(kind, description=DESCRIPTION)
            for kind in (SubDescription, MarkupItem, Remark)
        ],
        lambda it: edit(it, SubDescription, _add_quantity),
        lambda it: edit(it, MasterAgreement, _add_duration),
        lambda it: edit(it, Item, _add_leading_description),
        lambda it: edit(it, BillOfQuantities, _add_first_lot),
    ]
    if is_invoice(phase):
        steps.append(_every(Item, billed_quantity="1", description=DESCRIPTION))
        steps.append(_every(Item, price=Price(unit="1")))
    if is_time_contract(phase):
        steps += _steps_to_a_time_contract(phase)
    if phase != "84":
        # The only texts in a bid are the answers of the bidder.
        steps.append(lambda it: edit(it, Description, _add_texts))
    return steps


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
    hourly = {
        it.value.id
        for it in find_all(document, MasterAgreementItem)
        if isinstance(it, MasterAgreementItem.Hourly)
    }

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
    return data.draw(st.permutations(steps))


def answers(document: Document) -> list[str | None]:
    """The prices, markups, products and text complements of the bidder."""
    texts = find_all(document, TextComplement)
    items = find_all(document, Item)
    offered = (MasterAgreementItem.Material, MasterAgreementItem.ContractorMarkup)
    agreed = find_all(document, MasterAgreementItem)
    return [
        *[it.markup for it in find_all(document, Category)],
        *[it.value.markup for it in agreed if isinstance(it, offered)],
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
            price=price, markup=None, product=None, sustainability=(), vat=None
        )

    def clear_agreed(item: MasterAgreementItem) -> MasterAgreementItem:
        if not isinstance(
            item, MasterAgreementItem.Material | MasterAgreementItem.ContractorMarkup
        ):
            return item
        kind: Any = type(item)
        return kind(item.value.__replace__(markup=None))

    for kind in (BillOfQuantities, Category, LotGroup):
        document = edit(document, kind, lambda part: part.__replace__(totals=Totals()))
    document = edit(document, WageChangeGroup, lambda it: it.__replace__(factor=None))
    document = edit(document, AwardInfo, lambda it: it.__replace__(bid_date=None))
    document = edit(document, Category, lambda it: it.__replace__(markup=None))
    document = edit(document, MasterAgreementItem, clear_agreed)
    document = edit(document, Item, clear_item)
    document = edit(document, TextComplement, clear)
    return document.__replace__(contractor=None)
