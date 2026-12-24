"""The amounts of a bill of quantities. README.md explains each test."""

from collections.abc import Iterator
from decimal import Decimal
from fractions import Fraction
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
    find,
    read_str,
    write_string,
)
from gaeb_amounts import calculated, costs_by_type, thousandths
from gaeb_schemas import Edition, each_version_and_phase, each_with_takeoffs
from gaeb_steps import has_costs
from gaeb_takeoffs import formulas, takeoffs
from gaeb_xml import canonical
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree

YES = st.sampled_from([None, None, None, "Yes"])
# Many of these lead to half cents, or to cents left over when splitting.
QUANTITIES = st.sampled_from(["1", "3", "0.5", "73.789", "0.001", "12.345"])
USUAL = ["9.77", "0.01", "0.005", "150", "333.33", "-20.5"]
# The last price gives some totals more digits than GAEB allows.
PRICES = st.sampled_from([*USUAL * 3, "9999999999.99"])
AMOUNTS = st.sampled_from(["0.01", "150", "333.33", "-20.5"])
PERCENT = st.sampled_from(["1.5", "10", "33.333333", "-5", "0"])
RATES = st.sampled_from([None, None, "19", "19.00", "7"])

PRICE = st.builds(
    Price,
    unit=PRICES,
    components=st.lists(st.none() | PRICES, max_size=6),
    discount_percent=st.none() | PERCENT,
)
FLAGS = st.builds(
    ItemFlags,
    provisional=st.sampled_from([None, None, None, "WithTotal", "WithoutTotal"]),
    provisional_accepted=YES,
    lump_sum=YES,
    not_applicable=YES,
    markup=YES,
)
ALTERNATIVE = st.none() | st.builds(
    Alternative,
    group=st.just("1"),
    number=st.sampled_from(["0", "1"]),
    accepted=st.sampled_from([None, None, "AltAccept", "BasReject"]),
)
TOTALS = st.one_of(
    st.builds(Totals, vat=RATES),
    st.builds(Totals, vat=RATES, discount_percent=PERCENT),
    st.builds(Totals, vat=RATES, discount_amount=AMOUNTS),
    st.builds(Totals, vat=RATES, lump_sum=AMOUNTS),
)

APPROACH = st.builds(
    CostApproach,
    cost_type=st.sampled_from(["wages", "material"]),
    quantity=st.none() | QUANTITIES,
    performance=st.none() | QUANTITIES,
    value=st.none() | PRICES,
)


def _agreement(draw: st.DrawFn, ids: Iterator[str], items: list[str]) -> Entry:
    """Items for master agreements."""
    group = []
    for _ in range(draw(st.integers(0, 4))):
        id = next(ids)
        hourly = st.builds(
            Item,
            id=st.just(id),
            quantity=st.none() | QUANTITIES,
            price=st.none() | st.builds(Price, unit=PRICES),
            flags=st.builds(ItemFlags, markup=YES),
        )
        markup = st.builds(
            MarkupItem,
            id=st.just(id),
            items=st.lists(st.sampled_from(items or ["none"]), max_size=3),
            markup=st.none() | PERCENT | PERCENT,
        )
        material = st.builds(MaterialItem, id=st.just(id), predicted_total=AMOUNTS)
        kinds = {
            MasterAgreementItem.Hourly: hourly,
            MasterAgreementItem.Material: material,
            MasterAgreementItem.ClientMarkup: markup,
            MasterAgreementItem.ContractorMarkup: markup,
        }
        kind = draw(st.sampled_from(list(kinds)))
        group.append(kind(draw(kinds[kind])))
        if kind is MasterAgreementItem.Hourly:
            items.append(id)
    return Entry.MasterAgreementItems(MasterAgreementItems(items=group))


def _positions(
    draw: st.DrawFn, ids: Iterator[str], items: list[str], phase: str
) -> Content:
    entries = []
    for _ in range(draw(st.integers(0, 6))):
        if phase[0] == "5" and draw(st.integers(0, 3)) == 0:
            entries.append(_agreement(draw, ids, items))
            continue
        id = next(ids)
        if draw(st.integers(0, 2)):
            item = st.builds(
                Item,
                id=st.just(id),
                quantity=st.none() | QUANTITIES,
                price=st.none() | PRICE | PRICE,
                vat=RATES,
                flags=FLAGS,
                alternative=ALTERNATIVE,
                cost_approaches=st.lists(APPROACH, max_size=2),
            )
            entries.append(Entry.Item(draw(item)))
            items.append(id)
            continue
        listed = st.builds(
            MarkedQuantity,
            item=st.sampled_from(items or ["none"]),
            quantity=st.none() | QUANTITIES,
        )
        markup = st.builds(
            MarkupItem,
            id=st.just(id),
            kind=st.sampled_from(["AllInCat", "IdentAsMark", "ListInSubQty"]),
            marked_quantities=st.lists(listed, max_size=3),
            markup=st.none() | PERCENT | PERCENT,
            discount_percent=st.none() | PERCENT,
            flags=FLAGS,
            alternative=ALTERNATIVE,
        )
        entries.append(Entry.MarkupItem(draw(markup)))
    return Content.Items(entries)


@st.composite
def bills(
    draw: st.DrawFn, phase: str, ids: Iterator[str], items: list[str]
) -> BillOfQuantities:
    """Bills with lots, titles in some of them, and lot groups.

    The identifiers of the items are added to `items`.
    """

    def category(depth: int) -> Category:
        id = next(ids)
        if depth and draw(st.booleans()):
            titles = [category(depth - 1) for _ in range(draw(st.integers(0, 2)))]
            content = Content.Categories([Entry.Category(title) for title in titles])
        else:
            content = _positions(draw, ids, items, phase)
        return Category(
            id=id,
            content=content,
            totals=draw(TOTALS),
            alternative=draw(ALTERNATIVE),
            not_applicable=draw(YES),
        )

    lots = [category(1) for _ in range(draw(st.integers(1, 3)))]
    names = st.lists(st.sampled_from([lot.id for lot in lots]), min_size=1, max_size=2)
    groups = st.builds(LotGroup, id=st.just(next(ids)), lots=names, totals=TOTALS)
    return BillOfQuantities(
        id=next(ids),
        cost_types=[CostType(key="wages"), CostType(key="material")],
        breakdown=[Breakdown(kind="Lot"), Breakdown(kind="BoQLevel")],
        totals=draw(TOTALS),
        content=Content.Categories([Entry.Category(lot) for lot in lots]),
        lot_groups=draw(st.lists(groups, max_size=1)),
    )


PROPERTIES = st.lists(
    # A given value is wrong as soon as it can be calculated.
    st.builds(Property, formula=formulas(), value=st.none() | AMOUNTS),
    max_size=2,
)
# Only some values of the item are replaced.
REPLACED = st.builds(
    Item,
    quantity=st.none() | QUANTITIES,
    price=st.none() | PRICE,
    flags=st.builds(ItemFlags, lump_sum=YES),
)


@st.composite
def costs(draw: st.DrawFn, phase: str) -> CostDetermination:
    """Costs with sections, elements in elements, and references to items."""
    ids = map("id{}".format, count())
    items: list[str] = []
    own = [draw(bills(phase, ids, items)) for _ in range(draw(st.integers(0, 2)))]

    def element(depth: int) -> CostElement:
        ids_of_items = st.sampled_from(items or ["none"])
        reference = st.builds(CostReference, id=ids_of_items, item=REPLACED)
        references = draw(st.lists(reference, max_size=2))
        group = ReferenceGroup(references=[*map(Reference.Item, references)])
        count = draw(st.integers(0, 2)) if depth else 0
        return CostElement(
            id=next(ids),
            quantity=draw(st.none() | QUANTITIES),
            price=draw(st.none() | st.builds(Price, unit=PRICES)),
            markup=draw(st.none() | PERCENT),
            # It counts only where nothing can be calculated.
            total=draw(st.none() | AMOUNTS),
            properties=draw(PROPERTIES),
            reference_groups=[group] if references else [],
            elements=[element(depth - 1) for _ in range(count)],
        )

    # Elements cannot contain others in 50.1.
    nested = 0 if phase == "50.1" else 2

    def section(depth: int) -> CostSection:
        return CostSection(
            id=next(ids),
            content=entries(depth),
            totals=draw(TOTALS),
            properties=draw(PROPERTIES),
        )

    def entries(depth: int) -> list[CostEntry]:
        are_sections = draw(st.lists(st.booleans(), max_size=3))
        return [
            CostEntry.Section(section(depth - 1))
            if depth and is_section
            else CostEntry.Element(element(nested))
            for is_section in are_sections
        ]

    return CostDetermination(
        id="costs", bills_of_quantities=own, totals=draw(TOTALS), content=entries(2)
    )


def _document(edition: Edition, phase: str, **content: Any) -> Document:
    header = edition.header(phase)
    kinds = {"3": "QtyDeterm", "5": "ElementalCosting", "8": "Award"}
    kind = "Award" if phase == "52" else kinds[phase[0]]
    empty = (
        f'<GAEB xmlns="{edition.namespace(phase)}"><GAEBInfo>'
        f"<Version>{header['Version']}</Version>"
        f"<VersDate>{header['VersDate']}</VersDate></GAEBInfo>"
        f"<{kind}><DP>{phase}</DP></{kind}></GAEB>"
    )
    return read_str(empty).__replace__(**content)


@each_version_and_phase
@given(data=st.data())
def test_all_amounts_are_right_to_the_cent(
    edition: Edition, phase: str, data: st.DataObject
):
    if has_costs(phase):
        content = {"cost_determination": data.draw(costs(phase))}
    else:
        ids = map("id{}".format, count())
        content = {"bill_of_quantities": data.draw(bills(phase, ids, []))}
    document = _document(edition, phase, **content)
    written = write_string(document)
    note(written)
    file = etree.fromstring(written)
    assert written == canonical(calculated(file))

    # The amounts in the document are the same as in the file.
    for bill in find(document, BillOfQuantities):
        node = next(file.iterfind(f".//{{*}}BoQ[@ID='{bill.id}']"))
        shown = {"Total": bill.totals.total, "TotalGross": bill.totals.total_gross}
        for path, amount in shown.items():
            sent = node.findtext(f"{{*}}BoQInfo/{{*}}Totals/{{*}}{path}")
            assert sent is None or Decimal(sent) == amount
        if phase != "31":
            # The costs by type are not in the file, so they are compared here.
            totals = [kind.total for kind in bill.cost_types]
            assert totals == costs_by_type(file, node)
    for approach in find(document, CostApproach):
        assert _cost_per_unit(approach) == approach.cost_per_unit


def _cost_per_unit(approach: CostApproach) -> str | None:
    """The value times the output, divided by the quantity (chapter 10.3.2)."""
    if approach.value is None or approach.quantity is None:
        return None
    cost = Fraction(approach.value) * Fraction(approach.performance or 1)
    return thousandths(cost / Fraction(approach.quantity))


def _with_takeoff(id: str, rows: list[str]) -> Entry:
    lines = [QuantityDeterminationLine(takeoff=row) for row in rows]
    # A given quantity is wrong as soon as it can be calculated.
    takeoff = QuantityDetermination(quantity="42", lines=lines)
    return Entry.Item(Item(id=id, quantity_determination=takeoff))


@each_with_takeoffs
@given(items=takeoffs())
def test_all_quantities_follow_from_the_takeoff(
    edition: Edition, phase: str, items: list[list[str]]
):
    entries = [_with_takeoff(f"id{i}", rows) for i, rows in enumerate(items)]
    bill = BillOfQuantities(id="bill", name="LV", content=Content.Items(entries))
    document = _document(edition, phase, bill_of_quantities=bill)
    written = write_string(document)
    note("\n".join(row for rows in items for row in rows))
    assert written == canonical(calculated(etree.fromstring(written)))

    # The quantities in the document are the same as in the file.
    nodes = etree.fromstring(written).iterfind(".//{*}Item/{*}QtyDeterm")
    shown = [it.quantity for it in find(document, QuantityDetermination)]
    assert shown == [node.findtext("{*}Qty") for node in nodes]
