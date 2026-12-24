"""The amounts of a bill of quantities. README.md explains each test."""

from collections.abc import Iterator
from decimal import Decimal
from itertools import count

from bimrails_gaeb import (
    Alternative,
    BillOfQuantities,
    Breakdown,
    Category,
    Content,
    Document,
    Entry,
    Item,
    ItemFlags,
    LotGroup,
    MarkedQuantity,
    MarkupItem,
    Price,
    QuantityDetermination,
    QuantityDeterminationLine,
    Totals,
    find,
    read_str,
    write_string,
)
from gaeb_amounts import calculated
from gaeb_schemas import Edition, each_version_and_phase, each_with_takeoffs
from gaeb_takeoffs import takeoffs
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


def _positions(draw: st.DrawFn, ids: Iterator[str], items: list[str]) -> Content:
    entries = []
    for _ in range(draw(st.integers(0, 6))):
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
def bills(draw: st.DrawFn) -> BillOfQuantities:
    """Bills with lots, titles in some of them, and lot groups."""
    ids = map("id{}".format, count())
    items: list[str] = []

    def category(depth: int) -> Category:
        id = next(ids)
        if depth and draw(st.booleans()):
            titles = [category(depth - 1) for _ in range(draw(st.integers(0, 2)))]
            content = Content.Categories([Entry.Category(title) for title in titles])
        else:
            content = _positions(draw, ids, items)
        return Category(
            id=id,
            content=content,
            totals=draw(TOTALS),
            alternative=draw(ALTERNATIVE),
            not_applicable=draw(YES),
        )

    lots = [category(1) for _ in range(draw(st.integers(1, 3)))]
    names = st.lists(st.sampled_from([lot.id for lot in lots]), min_size=1, max_size=2)
    groups = st.builds(LotGroup, id=st.just("group"), lots=names, totals=TOTALS)
    return BillOfQuantities(
        id="bill",
        breakdown=[Breakdown(kind="Lot"), Breakdown(kind="BoQLevel")],
        totals=draw(TOTALS),
        content=Content.Categories([Entry.Category(lot) for lot in lots]),
        lot_groups=draw(st.lists(groups, max_size=1)),
    )


def _document(edition: Edition, phase: str, bill: BillOfQuantities) -> Document:
    header = edition.header(phase)
    kind = "QtyDeterm" if phase == "31" else "Award"
    empty = (
        f'<GAEB xmlns="{edition.namespace(phase)}"><GAEBInfo>'
        f"<Version>{header['Version']}</Version>"
        f"<VersDate>{header['VersDate']}</VersDate></GAEBInfo>"
        f"<{kind}><DP>{phase}</DP></{kind}></GAEB>"
    )
    return read_str(empty).__replace__(bill_of_quantities=bill)


@each_version_and_phase
@given(bill=bills())
def test_all_amounts_are_right_to_the_cent(
    edition: Edition, phase: str, bill: BillOfQuantities
):
    document = _document(edition, phase, bill)
    written = write_string(document)
    note(written)
    assert written == canonical(calculated(etree.fromstring(written)))

    # The amounts in the document are the same as in the file.
    (shown,) = [it.totals for it in find(document, BillOfQuantities)]
    for path, amount in {"Total": shown.total, "TotalGross": shown.total_gross}.items():
        sent = etree.fromstring(written).findtext(
            f".//{{*}}BoQInfo/{{*}}Totals/{{*}}{path}"
        )
        assert sent is None or Decimal(sent) == amount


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
    document = _document(edition, phase, bill)
    written = write_string(document)
    note("\n".join(row for rows in items for row in rows))
    assert written == canonical(calculated(etree.fromstring(written)))

    # The quantities in the document are the same as in the file.
    shown = [it.total for it in find(document, QuantityDetermination)]
    sent = [
        node.findtext("{*}Qty") if total is not None else None
        for node, total in zip(
            etree.fromstring(written).iterfind(".//{*}Item/{*}QtyDeterm"),
            shown,
            strict=True,
        )
    ]
    assert [None if it is None else str(it) for it in shown] == sent
