"""The amounts of a bill of quantities. README.md explains each test."""

from itertools import count
from typing import Any

from bimrails_gaeb import (
    Alternative,
    BillOfQuantities,
    Breakdown,
    Category,
    Content,
    CostApproach,
    CostDetermination,
    CostElement,
    CostEntry,
    CostReference,
    CostSection,
    CostType,
    Document,
    Entry,
    Item,
    ItemFlags,
    LotGroup,
    MarkedQuantity,
    MarkupItem,
    MasterAgreementItem,
    MasterAgreementItems,
    MaterialItem,
    Price,
    Property,
    QuantityDetermination,
    QuantityDeterminationLine,
    Reference,
    ReferenceGroup,
    Totals,
    edit,
    find_all,
    from_xml,
    to_xml,
)
from gaeb_amounts import check_amounts, costs_by_type
from gaeb_schemas import (
    Edition,
    each_with_amounts,
    each_with_takeoffs,
    is_invoice,
)
from gaeb_steps import has_costs
from gaeb_takeoffs import GIVEN, formulas, mostly, rounded, takeoffs
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree
from mpmath import mpf

# Most entries have to count, so that the sums are not empty.
YES = mostly(st.none(), st.just("Yes"))
# Many of these lead to half cents, or to cents left over when splitting.
QUANTITIES = mostly(
    st.sampled_from(["1", "3", "0.5", "73.789", "0.001", "12.345"]), st.none()
)
USUAL = ["9.77", "0.01", "0.005", "150", "333.33", "-20.5"] * 3
# The last price gives some totals more digits than GAEB allows.
PRICES = st.sampled_from([*USUAL, "9999999999.99"])
COMPONENTS = st.sampled_from([*USUAL, "9999999999.99", "not a number"])
AMOUNTS = st.sampled_from(["0.01", "150", "333.33", "-20.5"])
PERCENT = st.sampled_from(["1.5", "10", "33.333333", "-5", "0"])
RATES = st.sampled_from([None, None, "19", "19.00", "7"])
# The identifiers of items and categories, see `_with_ids`. Some do not exist.
ITEM_IDS = st.integers(0, 9).map("item{}".format)
CATEGORY_IDS = st.integers(0, 3).map("category{}".format)

UNIT_PRICE = st.builds(Price, unit=PRICES)
PRICE = st.builds(
    Price,
    unit=PRICES,
    components=st.lists(st.none() | COMPONENTS, max_size=6),
    discount_percent=st.none() | PERCENT,
)
FLAGS = st.builds(
    ItemFlags,
    provisional=mostly(st.none(), st.just("WithTotal"), st.just("WithoutTotal")),
    provisional_awarded=YES,
    lump_sum=YES,
    not_applicable=YES,
    marked=st.sampled_from([None, "Yes"]),
)
ALTERNATIVE = mostly(
    st.none(),
    st.builds(
        Alternative,
        group=st.just("1"),
        number=st.sampled_from(["0", "1"]),
        awarded=st.sampled_from([None, "AltAccept", "BasReject"]),
    ),
)
TOTALS = st.one_of(
    st.builds(Totals, vat_percent=RATES),
    st.builds(Totals, vat_percent=RATES, discount_percent=PERCENT),
    st.builds(Totals, vat_percent=RATES, discount_amount=AMOUNTS),
    st.builds(Totals, vat_percent=RATES, lump_sum=AMOUNTS),
)

APPROACH = st.builds(
    CostApproach,
    cost_type=st.sampled_from(["wages", "material"]),
    quantity=QUANTITIES,
    output=QUANTITIES,
    value=st.none() | PRICES,
)
ITEM = st.builds(
    Item,
    quantity=QUANTITIES,
    billed_quantity=QUANTITIES,
    price=mostly(PRICE, st.none()),
    vat_percent=RATES,
    flags=FLAGS,
    alternative=ALTERNATIVE,
    cost_approaches=st.lists(APPROACH, max_size=2),
)
MARKUP = st.builds(
    MarkupItem,
    kind=st.sampled_from(["AllInCat", "IdentAsMark", "ListInSubQty", None]),
    marked_quantities=st.lists(
        st.builds(MarkedQuantity, item=ITEM_IDS, quantity=QUANTITIES),
        max_size=3,
    ),
    markup=mostly(PERCENT, st.none()),
    discount_percent=st.none() | PERCENT,
    flags=FLAGS,
    alternative=ALTERNATIVE,
)
HOURLY = st.builds(
    Item,
    quantity=QUANTITIES,
    price=st.none() | UNIT_PRICE,
    flags=st.builds(ItemFlags, marked=st.just("Yes")),
)
MARKUP_ON_LIST = st.builds(
    MarkupItem,
    items=st.lists(ITEM_IDS, max_size=3),
    markup=mostly(PERCENT, st.none()),
)
AGREEMENT = st.builds(
    MasterAgreementItems,
    items=st.lists(
        st.one_of(
            HOURLY.map(MasterAgreementItem.Hourly),
            st.builds(MaterialItem, predicted_total=AMOUNTS).map(
                MasterAgreementItem.Material
            ),
            MARKUP_ON_LIST.map(MasterAgreementItem.ClientMarkup),
            MARKUP_ON_LIST.map(MasterAgreementItem.ContractorMarkup),
        ),
        max_size=4,
    ),
)
POSITION = ITEM.map(Entry.Item) | MARKUP.map(Entry.MarkupItem)


def _categories(content: st.SearchStrategy[Content]) -> st.SearchStrategy[Entry]:
    return st.builds(
        Category,
        content=content,
        totals=TOTALS,
        alternative=ALTERNATIVE,
        not_applicable=YES,
    ).map(Entry.Category)


def _bills(entry: st.SearchStrategy[Entry]) -> st.SearchStrategy[BillOfQuantities]:
    """Bills with lots, titles in some of them, and lot groups."""
    items = st.lists(entry, min_size=2, max_size=6).map(Content.Items)
    titles = st.lists(_categories(items), max_size=2).map(Content.Categories)
    lots = st.lists(_categories(items | titles), min_size=1, max_size=3)
    group = st.builds(
        LotGroup, lots=st.lists(CATEGORY_IDS, min_size=1, max_size=2), totals=TOTALS
    )
    return st.builds(
        BillOfQuantities,
        cost_types=st.just([CostType(key="wages"), CostType(key="material")]),
        breakdown=st.just([Breakdown(kind="Lot"), Breakdown(kind="BoQLevel")]),
        totals=TOTALS,
        content=lots.map(Content.Categories),
        lot_groups=st.lists(group, max_size=1),
    )


BILLS = _bills(POSITION)
# Only the phases 50 to 52 have items for master agreements.
CALCULATIONS = _bills(POSITION | AGREEMENT.map(Entry.MasterAgreementItems))


def _property(formula: tuple[str, str | None], given: str | None) -> Property:
    """A property with the correct value as its name.

    The given value is wrong as soon as there is a result.
    """
    text, result = formula
    return Property(name=result or str(given), formula=text, value=given)


PROPERTIES = st.lists(st.builds(_property, formulas(), st.none() | AMOUNTS), max_size=2)
# Only some values of the item are replaced.
REPLACED = st.builds(
    Item,
    quantity=QUANTITIES,
    price=st.none() | PRICE,
    flags=st.builds(ItemFlags, lump_sum=YES),
)
REFERENCE = st.builds(CostReference, id=ITEM_IDS, item=REPLACED).map(Reference.Item)
GROUP = st.builds(
    ReferenceGroup, references=st.lists(REFERENCE, min_size=1, max_size=2)
)


def _elements(
    elements: st.SearchStrategy[list[CostElement]],
) -> st.SearchStrategy[CostElement]:
    return st.builds(
        CostElement,
        quantity=QUANTITIES,
        price=st.none() | UNIT_PRICE,
        markup=st.none() | PERCENT,
        # It counts only where nothing can be calculated.
        total=st.none() | AMOUNTS,
        properties=PROPERTIES,
        reference_groups=st.lists(GROUP, max_size=1),
        elements=elements,
    )


def _costs(
    element: st.SearchStrategy[CostElement],
) -> st.SearchStrategy[CostDetermination]:
    """Costs with sections in sections, and the bills that they refer to."""
    entry = element.map(CostEntry.Element)
    for _ in range(2):
        section = st.builds(
            CostSection,
            content=st.lists(entry, max_size=3),
            totals=TOTALS,
            properties=PROPERTIES,
        )
        entry = element.map(CostEntry.Element) | section.map(CostEntry.Section)
    return st.builds(
        CostDetermination,
        bills_of_quantities=st.lists(CALCULATIONS, max_size=2),
        totals=TOTALS,
        content=st.lists(entry, max_size=3),
    )


ELEMENT = _elements(st.just([]))
COSTS = _costs(ELEMENT)
NESTED_COSTS = _costs(
    _elements(st.lists(_elements(st.lists(ELEMENT, max_size=2)), max_size=2))
)


def _document(edition: Edition, phase: str, **content: Any) -> Document:
    header = edition.header(phase)
    kinds = {"3": "QtyDeterm", "5": "ElementalCosting", "8": "Award"}
    kind = "Award" if phase == "52" else kinds[phase[0]]
    kind = "Invoice" if is_invoice(phase) else kind
    empty = (
        f'<GAEB xmlns="{edition.namespace(phase)}"><GAEBInfo>'
        f"<Version>{header['Version']}</Version>"
        f"<VersDate>{header['VersDate']}</VersDate></GAEBInfo>"
        f"<{kind}><DP>{phase}</DP></{kind}></GAEB>"
    )
    return from_xml(empty).__replace__(**content)


def _with_ids(document: Document) -> Document:
    """Gives the items and categories the identifiers that others refer to."""
    for kind, name in [(Item, "item"), (Category, "category")]:
        ids = map(f"{name}{{}}".format, count())
        document = edit(
            document, kind, lambda it, ids=ids: it.__replace__(id=next(ids))
        )
    return document


def _cost_per_unit(it: CostApproach) -> str | None:
    """The value times the output, divided by the quantity (chapter 10.3.2)."""
    if it.value is None or it.quantity is None:
        return None
    value, output, quantity = map(mpf, [it.value, it.output or "1", it.quantity])
    return rounded(lambda: value * output / quantity, 13)


@each_with_amounts
@given(data=st.data())
def test_all_amounts_are_right_to_the_cent(
    edition: Edition, phase: str, data: st.DataObject
):
    if has_costs(phase):
        # Elements cannot contain others in 50.1.
        costs = COSTS if phase == "50.1" else NESTED_COSTS
        content = {"cost_determination": data.draw(costs)}
    else:
        bills = CALCULATIONS if phase == "52" else BILLS
        content = {"bill_of_quantities": data.draw(bills)}
    document = _with_ids(_document(edition, phase, **content))
    written = to_xml(document)
    note(written)
    file = etree.fromstring(written)
    check_amounts(file)

    # The file does not contain these results.
    if phase != "31":
        totals = [kind.total for kind in find_all(document, CostType)]
        assert totals == costs_by_type(file)
    for approach in find_all(document, CostApproach):
        assert approach.cost_per_unit == _cost_per_unit(approach)
    for it in find_all(document, Property):
        # Each property is named after the value that its formula has.
        assert str(it.value) == it.name


@each_with_takeoffs
@given(items=takeoffs())
def test_all_quantities_follow_from_the_takeoff(
    edition: Edition, phase: str, items: list[tuple[list[str], str | None]]
):
    note("\n".join(row for rows, _ in items for row in rows))
    entries = []
    for i, (rows, _) in enumerate(items):
        lines = [QuantityDeterminationLine(takeoff=row) for row in rows]
        takeoff = QuantityDetermination(quantity=GIVEN, lines=lines)
        entries.append(Entry.Item(Item(id=f"id{i}", quantity_determination=takeoff)))
    bill = BillOfQuantities(id="bill", name="LV", content=Content.Items(entries))
    document = _document(edition, phase, bill_of_quantities=bill)

    quantities = [quantity for _, quantity in items]
    takeoffs = find_all(document, QuantityDetermination)
    assert [it.quantity for it in takeoffs] == quantities
    file = etree.fromstring(to_xml(document))
    nodes = file.iterfind(".//{*}Item/{*}QtyDeterm")
    assert [node.findtext("{*}Qty") for node in nodes] == quantities
