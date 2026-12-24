"""The steps in which people turn a file into the next one."""

from collections.abc import Callable
from typing import Any, TypeAlias

from bimrails_gaeb import (
    Address,
    Article,
    Bank,
    BillOfQuantities,
    Breakdown,
    CatalogueAssignment,
    Category,
    Content,
    ContractParty,
    Description,
    Document,
    Item,
    LifeCycleStage,
    LotGroup,
    MarkupItem,
    MasterAgreement,
    NamedAddress,
    PerformanceDescription,
    Price,
    Product,
    Project,
    QuantityDeterminationInfo,
    QuantitySplit,
    Remark,
    Span,
    SubDescription,
    SustainabilityIndicator,
    Text,
    TextComplement,
    TextNode,
    Totals,
    WageChangeGroup,
    edit,
    find,
)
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
LABEL = Text(
    content=[TextNode.Paragraph(Text(content=[TextNode.Span(Span(text="Mauerwerk"))]))]
)
TEXTS = Text(content=[TextNode.Text(LABEL)])
DESCRIPTION = Description(outline=TEXTS, detail=TEXTS)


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


def _add_first_lot(document: Document) -> Document:
    # A lot group refers to its lots by their identifiers.
    entries = [*find(document, Category), *find(document, BillOfQuantities)]
    return _every(LotGroup, lots=[entry.id for entry in entries][:1])(document)


def _add_texts(description: Description) -> Description:
    if description.detail or description.outline:
        return description
    return description.__replace__(detail=TEXTS)


def steps_to_a_valid_file(phase: str) -> list[Step]:
    """Adds everything that a file may lack in a phase; existing values stay."""
    party = ContractParty(address=ADDRESS)
    breakdown = [Breakdown(kind="Item", length="4", numeric="Yes")]
    takeoffs = QuantityDeterminationInfo(method="REB23003-2009")
    bill = BillOfQuantities(
        id="new",
        name="LV",
        title="LV",
        outline_completeness="AllTxt",
        breakdown=breakdown,
        content=Content.Items([]),
        totals=TOTALS,
        quantity_determination=takeoffs,
    )
    assignment = CatalogueAssignment(catalogue_id="1", code="1")
    steps: list[Step] = [
        lambda it: it.__replace__(contractor=it.contractor or party),
        lambda it: it.__replace__(owner=it.owner or party),
        lambda it: it.__replace__(bill_of_quantities=it.bill_of_quantities or bill),
        _every(ContractParty, address=ADDRESS),
        _every(NamedAddress, address=ADDRESS),
        _every(Address, street="Weg 1", postal_code="1", city="Ulm"),
        _every(Bank, bank_code="1", account_number="1"),
        _every(MasterAgreement, label=LABEL, start="2026-12-24"),
        _every(Project, name="Neubau"),
        _every(BillOfQuantities, title="LV", outline_completeness="AllTxt"),
        _every(BillOfQuantities, breakdown=breakdown),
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
        *[
            _every(kind, description=DESCRIPTION)
            for kind in (SubDescription, MarkupItem, Remark)
        ],
        lambda it: edit(it, SubDescription, _add_quantity),
        lambda it: edit(it, MasterAgreement, _add_duration),
        lambda it: edit(it, Item, _add_leading_description),
        _add_first_lot,
    ]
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

    def offer(item: Item) -> Step:
        price = Price(unit=data.draw(amounts))
        product = Product(articles=[Article(brand=data.draw(words), outline=Text())])

        def change(other: Item) -> Item:
            if other.id != item.id:
                return other
            return other.__replace__(price=price, product=product, sustainability=())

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
        *map(offer, find(document, Item)),
        lambda document: edit(document, TextComplement, fill),
        lambda document: document.__replace__(contractor=bidder),
        # A bid needs the name of the project, which the tender may lack.
        _every(Project, name="Neubau"),
        _every(WageChangeGroup, factor="1"),
    ]
    return data.draw(st.permutations(steps))


def answers(document: Document) -> list[str | None]:
    """The prices, products and text complements of the bidder."""
    texts = find(document, TextComplement)
    items = find(document, Item)
    return [
        *[str(text.body) for text in texts if text.completed_by == "Bidder"],
        *[item.price.unit if item.price else None for item in items],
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
        return item.__replace__(price=None, product=None, sustainability=(), vat=None)

    for kind in (BillOfQuantities, Category, LotGroup):
        document = edit(document, kind, lambda part: part.__replace__(totals=Totals()))
    document = edit(document, WageChangeGroup, lambda it: it.__replace__(factor=None))
    document = edit(document, Item, clear_item)
    document = edit(document, TextComplement, clear)
    return document.__replace__(contractor=None)
