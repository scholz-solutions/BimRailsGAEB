"""The amounts of a bill of quantities. README.md explains each test."""

from collections.abc import Callable
from decimal import Decimal
from itertools import count
from typing import Any

from bimrails_gaeb import (
    Alternative,
    BillOfQuantities,
    Breakdown,
    Category,
    ChangeOrderMark,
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
    Price,
    Property,
    QuantityDetermination,
    QuantityDeterminationLine,
    Reference,
    ReferenceGroup,
    Totals,
    convert,
    edit,
    find_all,
    from_xml,
    notices,
    remove_entry,
    take_over_bid,
    to_xml,
)
from gaeb_amounts import check_amounts, costs_by_type, name
from gaeb_schemas import (
    Edition,
    each_with_amounts,
    each_with_takeoffs,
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
HUGE = "9999999999.99"
PRICES = st.sampled_from([*USUAL, HUGE])
COMPONENTS = st.sampled_from([*USUAL, HUGE, "not a number"])
AMOUNTS = st.sampled_from(["0.01", "150", "333.33", "-20.5"])
PERCENT = st.sampled_from(["1.5", "10", "33.333333", "50", "-5", "0"])
RATES = st.sampled_from([None, None, "19", "19.00", "7", "0"])
# The identifiers of items and categories, see `_with_ids`. Some do not exist.
ITEM_IDS = st.integers(0, 9).map("item{}".format)
CATEGORY_IDS = st.integers(0, 3).map("category{}".format)

# The results in a file, by the element that contains them.
SUMS = {"Total", "TotAfterDisc", "TotalNet", "VATAmount", "TotalGross"}
WITH_RESULTS = {
    "Item": {"IT"},
    "MarkupItem": {"ITMarkup", "IT"},
    "Totals": SUMS,
    "VATPart": {"TotalNetPart", "VATAmount"},
}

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
# Mostly a base and an alternative that is awarded, which then replaces the base.
AWARDS = [("0", None), ("1", "AltAccept")] * 3
AWARDS += [("0", "AltAccept"), ("0", "BasReject"), ("1", None), ("1", "BasReject")]
ALTERNATIVE = st.none() | st.builds(
    lambda group, award: Alternative(group=group, number=award[0], awarded=award[1]),
    st.sampled_from(["1", "1", "2"]),
    st.sampled_from(AWARDS),
)
CHANGE_ORDER = mostly(
    st.none(),
    st.builds(
        ChangeOrderMark,
        number=st.just("1"),
        status=st.sampled_from(
            ["Approved", "FormAckn", "Offered", "Rejected", "ObjToRecj", "Withdrawn"]
        ),
    ),
)
# The markup of a time contract. The item, its title or its lot can have it.
MARKUP_PERCENT = st.none() | PERCENT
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
    change_order=CHANGE_ORDER,
    markup=MARKUP_PERCENT,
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
    change_order=CHANGE_ORDER,
)
HOURLY = st.builds(
    Item,
    quantity=QUANTITIES,
    price=st.none() | UNIT_PRICE,
    flags=st.builds(ItemFlags, marked=st.just("Yes")),
)
MARKUP_ON_LIST = st.builds(
    MarkupItem,
    marked_quantities=st.lists(st.builds(MarkedQuantity, item=ITEM_IDS), max_size=3),
    markup=mostly(PERCENT, st.none()),
)
AGREEMENT = st.one_of(
    HOURLY.map(Entry.Hourly),
    st.builds(Item, predicted_total=AMOUNTS).map(Entry.Material),
    MARKUP_ON_LIST.map(Entry.ClientMarkup),
    MARKUP_ON_LIST.map(Entry.ContractorMarkup),
)
POSITION = ITEM.map(Entry.Item) | MARKUP.map(Entry.MarkupItem)


def _categories(content: st.SearchStrategy[Content]) -> st.SearchStrategy[Entry]:
    return st.builds(
        Category,
        content=content,
        totals=TOTALS,
        alternative=ALTERNATIVE,
        change_order=CHANGE_ORDER,
        not_applicable=YES,
        markup=MARKUP_PERCENT,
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
CALCULATIONS = _bills(POSITION | AGREEMENT)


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


def _with_ids(document: Document) -> Document:
    """Gives the items and categories numbers, and identifiers for the references."""
    for kind, label in [(Item, "item"), (Category, "category"), (MarkupItem, "markup")]:
        numbers = map(str, count())

        def identify(it: Any, label: str = label, numbers: Any = numbers) -> Any:
            number = next(numbers)
            return it.__replace__(id=f"{label}{number}", number=number)

        document = edit(document, kind, identify)
    return document


def _figures(document: Document) -> list[Any]:
    """The amounts of the bill, the categories and the lot groups."""
    # Whether something without a price has VAT does not matter.
    totals = find_all(document, Totals)
    return [(it.total, it.total_net, it.vat_amount or 0) for it in totals]


def _each(kind: Any, **new: Any) -> Callable[[Document], Document]:
    """Changes the fields of every value of a class."""

    def change(document: Document) -> Document:
        document = edit(document, kind, lambda it: it.__replace__(**new))
        values = [getattr(it, name) for it in find_all(document, kind) for name in new]
        assert set(values) <= set(new.values())
        return document

    return change


CHANGES = [
    _each(Price, unit="1.23"),
    _each(Price, components=("1.23", *[None] * 5)),
    _each(Item, quantity="2"),
    _each(Item, vat_percent="5"),
    _each(MarkupItem, markup="3"),
    _each(Totals, vat_percent="5"),
    _each(Totals, lump_sum="3"),
    _each(Category, content=None),
    lambda document: edit(document, Content, lambda it: type(it)(it.value[1:])),
    lambda document: remove_entry(document, "category0"),
    lambda document: document.__replace__(
        bill_of_quantities=document.bill_of_quantities.__replace__(lot_groups=())
    ),
]


def _check_bid(document: Document, data: st.DataObject) -> None:
    """Checks a bid (84), which has no marks for the entries that do not count."""
    # Only the bid on a time contract has markups.
    document = _each(Category, markup=None)(_each(Item, markup=None)(document))
    # If it is unknown what a markup applies to, only the sum in the file of a bid counts.
    known = lambda it: it.__replace__(kind=it.kind or "AllInCat")
    document = edit(document, MarkupItem, known)
    figures = _figures(document)
    # The document still has the marks for them, but its file does not.
    bid, _ = convert(document, phase="84")
    assert _figures(bid) == figures
    change = data.draw(st.sampled_from(CHANGES))
    assert _figures(change(bid)) == _figures(change(document))

    # The file only shows what counts if every total has a valid number of digits.
    usual = lambda it: it.__replace__(unit="150" if it.unit == HUGE else it.unit)
    document = edit(document, Price, usual)
    # Nor does it show that a category with an agreed amount of its own does not count.
    levels = [it.totals for it in find_all(document, Category)]
    if any(it.lump_sum or it.discount_amount for it in levels):
        marks = {"alternative": None, "change_order": None, "not_applicable": None}
        document = _each(Category, **marks)(document)
    written = to_xml(convert(document, phase="84")[0])
    note(written)
    sent = from_xml(written)
    # No quantity follows from a price of zero, so the total of such an item may be missing.
    totals = [it.total or 0 for it in find_all(document, Item)]
    assert [it.total or 0 for it in find_all(sent, Item)] == totals
    tender = document.__replace__(phase="83")
    assert _figures(take_over_bid(tender, sent)) == _figures(document)
    # It does not show the items of a markup and the lots of a group, whose VAT matters.
    if find_all(document, MarkupItem) or find_all(document, LotGroup):
        shown = [it[:2] for it in _figures(document)]
        assert [it[:2] for it in _figures(sent)] == shown
    else:
        assert _figures(sent) == _figures(document)
        if all(it.quantity for it in find_all(document, Item)):
            change = _each(Price, unit="1.23")
            assert _figures(change(sent)) == _figures(change(document))


def _cost_per_unit(it: CostApproach) -> str | None:
    """The value times the output, divided by the quantity (chapter 10.3.2)."""
    if it.value is None or it.quantity is None:
        return None
    value, output, quantity = map(mpf, [it.value, it.output or "1", it.quantity])
    return rounded(lambda: value * output / quantity, 13)


def _check_percent(percent: str | None, share: Decimal) -> None:
    """Checks a percentage, which has six decimals and three digits before the point."""
    if abs(share) < 9:
        assert abs(Decimal(percent or 0) / 100 - share) <= Decimal("5e-9")


def _check_as_percentages(order: Document, markup: str) -> None:
    """Checks what was agreed where another file can only express it as a percentage."""
    # An invoice for a part of the work gets only a part of a discount.
    invoice, _ = convert(order, phase="89", version="3.4")
    invoiced = {it.id: it.totals for it in find_all(invoice, Category)}
    for it in find_all(order, Category):
        total, discount = it.totals.total, it.totals.discount_amount
        if it.id in invoiced and total and discount:
            _check_percent(invoiced[it.id].discount_percent, Decimal(discount) / total)

    # A markup applies only to the billed part of the quantity that it names.
    ordered = {it.id: it for it in find_all(order, Item)}
    gone = ordered.keys() - {it.id for it in find_all(invoice, Item)}
    marked = {it.id: it.marked_quantities for it in find_all(order, MarkupItem)}
    for it in find_all(invoice, MarkupItem):
        # Items that the client has dropped are not in the invoice.
        kept = [part for part in marked[it.id] if part.item not in gone]
        for old, new in zip(kept, it.marked_quantities, strict=True):
            item = ordered.get(old.item)
            if old.quantity and item and item.quantity and item.billed_quantity:
                share = Decimal(item.billed_quantity) / Decimal(item.quantity)
                billed = Decimal(new.quantity or item.billed_quantity)
                assert abs(billed - Decimal(old.quantity) * share) <= Decimal("5e-4")

    # Without a field for the markup of a time contract, it becomes a discount.
    # A zero is the same as none.
    marked = edit(order, Item, lambda it: it.__replace__(markup=it.markup and "0"))
    marked = edit(marked, Category, lambda it: it.__replace__(markup=markup))
    converted, _ = convert(marked, phase=order.phase)
    items = zip(find_all(order, Item), find_all(converted, Item), strict=True)
    for old, new in items:
        if old.price and new.price:
            share = 1 - Decimal(old.price.discount_percent or 0) / 100
            share *= 1 + Decimal(markup) / 100
            _check_percent(new.price.discount_percent, 1 - share)


def _deviating(file: etree._Element) -> int:
    """How many results in the file are not those of the library."""
    document = from_xml(etree.tostring(file))
    return sum(it.kind == "deviating" for it in notices(document))


@each_with_amounts
@given(data=st.data())
def test_all_amounts_are_right_to_the_cent(
    edition: Edition, phase: str, data: st.DataObject
):
    content: dict[str, Any]
    if has_costs(phase):
        # Elements cannot contain others in 50.1.
        costs = COSTS if phase == "50.1" else NESTED_COSTS
        content = {"cost_determination": data.draw(costs)}
    else:
        bills = CALCULATIONS if phase == "52" else BILLS
        content = {"bill_of_quantities": data.draw(bills)}
    # The file of a bid does not say what counts, so it is checked as an estimate first.
    shown = "82" if phase == "84" else phase
    document = Document(version=edition.name, phase=shown).__replace__(**content)
    document = _with_ids(document)
    written = to_xml(document)
    note(written)
    file = etree.fromstring(written)
    check_amounts(file)
    # The user learns about a result in the file that is wrong.
    assert _deviating(file) == 0
    results = [
        result
        for it in file.iter("{*}*")
        for result in it
        if name(result) in WITH_RESULTS.get(name(it), ())
    ]
    if results:
        data.draw(st.sampled_from(results)).text = "1234567.89"
        assert _deviating(file) == 1
    if phase == "86":
        _check_as_percentages(document, data.draw(PERCENT))
    if phase == "84":
        _check_bid(document, data)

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
    document = Document(version=edition.name, phase=phase, bill_of_quantities=bill)

    quantities = [quantity for _, quantity in items]
    takeoffs = find_all(document, QuantityDetermination)
    assert [it.quantity for it in takeoffs] == quantities
    file = etree.fromstring(to_xml(document))
    nodes = [*file.iterfind(".//{*}Item/{*}QtyDeterm/{*}Qty")]
    written = [quantity for quantity in quantities if quantity]
    assert [node.text for node in nodes] == written
    assert _deviating(file) == 0
    for node in nodes:
        node.text = "1234567.891"
    assert _deviating(file) == len(written) - written.count(GIVEN)
