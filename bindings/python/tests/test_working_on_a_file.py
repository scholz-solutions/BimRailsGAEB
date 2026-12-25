"""A file is worked on until it is ready. README.md explains each test."""

from collections.abc import Callable
from functools import partial
from typing import Any, NamedTuple

import pytest
from bimrails_gaeb import (
    BillOfQuantities,
    Breakdown,
    Category,
    Description,
    Document,
    Entry,
    Error,
    Item,
    MarkupItem,
    MaterialItem,
    Price,
    Span,
    Text,
    TextNode,
    Totals,
    edit,
    find_all,
    from_xml,
    insert_entry,
    move_entry,
    remove_entry,
    renumber,
    to_xml,
)
from gaeb_documents import documents
from gaeb_schemas import Edition, Schemas, each_bill
from gaeb_xml import canonical
from hypothesis import assume, given, note
from hypothesis import strategies as st


class Row(NamedTuple):
    """An entry of the bill, with the identifiers of the categories it is in."""

    above: tuple[str, ...]
    id: str
    kind: str
    number: str


def _rows(content: Any, above: tuple[str, ...] = ()) -> list[Row]:
    """The entries of the bill from top to bottom."""
    entries: Any = content.value if content else ()
    rows: list[Row] = []
    for entry in entries:
        value = entry.value
        kind = type(value).__name__
        kind = "Item" if kind.endswith("Item") else kind
        rows.append(Row(above, value.id, kind, getattr(value, "number", None) or ""))
        if isinstance(value, Category):
            rows += _rows(value.content, (*above, value.id))
    return rows


def _bill(document: Document) -> list[Row]:
    bill = document.bill_of_quantities
    return _rows(bill.content if bill else None)


def _parts(document: Document) -> dict[str | None, Any]:
    """The entries of the bill by identifier, without their place and number."""
    parts: dict[str | None, Any] = {}
    entries: tuple[Any, ...] = find_all(document, Entry)
    for entry in entries:
        value = entry.value
        if isinstance(value, Category):
            value = value.__replace__(content=None, number=None)
        elif isinstance(value, Item | MarkupItem | MaterialItem):
            value = value.__replace__(number=None, index=None)
        parts[value.id] = type(entry)(value)
    return parts


def _new_entry(id: str, kind: str) -> Entry:
    span = TextNode.Span(Span(text="Mauerwerk"))
    title = Text(content=[TextNode.Paragraph(Text(content=[span]))])
    if kind == "Category":
        return Entry.Category(Category(id=id, number="1", title=title))
    text = Text(content=[TextNode.Text(title)])
    description = Description(outline=text, detail=text)
    item = Item(id=id, number="1", quantity="1", unit="h", description=description)
    if kind == "Hourly":
        return Entry.Hourly(item.__replace__(price=Price(unit="50")))
    return Entry.Item(item)


def _moved(
    rows: list[Row], entry: list[Row], place: dict[str, str]
) -> list[Row] | None:
    """The bill with the entry at a place, or `None` if it cannot go there."""
    before, into = place.get("before"), place.get("into")
    target = next((row for row in rows if row.id == (before or into)), None)
    if place and (target is None or (into and target.kind != "Category")):
        return None
    if target is None:
        above, at = (), len(rows)
    elif before:
        above, at = target.above, rows.index(target)
    else:
        above = (*target.above, target.id)
        at = 1 + max(
            i for i, row in enumerate(rows) if target.id in (*row.above, row.id)
        )
    # A category contains either categories or items.
    kinds = {row.kind for row in rows if row.above == above} | {entry[0].kind}
    if {"Category", "Item"} <= kinds:
        return None
    old = len(entry[0].above)
    entry = [row._replace(above=above + row.above[old:]) for row in entry]
    return [*rows[:at], *entry, *rows[at:]]


def _with_levels(document: Document, count: int) -> Document:
    level = Breakdown(kind="BoQLevel", length="2", numeric="Yes")
    item = Breakdown(kind="Item", length="4", numeric="Yes")
    levels = [*[level] * count, item]
    return edit(
        document, BillOfQuantities, lambda bill: bill.__replace__(breakdown=levels)
    )


def _numbers(document: Document) -> list[str]:
    """The full ordinal number of each category and item, from top to bottom."""
    rows = _bill(document)
    lengths = {"Category": 2, "Item": 4}
    numbered = [row for row in rows if row.kind in lengths]
    assert all(len(row.number) == lengths[row.kind] for row in numbered)
    own = {row.id: row.number for row in rows}
    return ["".join(own[id] for id in (*row.above, row.id)) for row in numbered]


class Change(NamedTuple):
    """A change made with the library, and the result the test expects."""

    apply: Callable[[], Document]
    wanted: list[Row] | None


def _any_change(document: Document, new_id: str, data: st.DataObject) -> Change:
    rows = _bill(document)
    ids = st.sampled_from([row.id for row in rows] or ["none"])
    where = data.draw(st.sampled_from(["before", "into", "into", "end"]))
    place = {} if where == "end" else {where: data.draw(ids)}
    kind = data.draw(st.sampled_from(["insert", "insert", "move", "move", "remove"]))
    if kind == "insert":
        kinds = ["Category", "Item"]
        if document.phase == "52":
            kinds.append("Hourly")
        kind = data.draw(st.sampled_from(kinds))
        row = Row((), new_id, kind.replace("Hourly", "Item"), "1")
        note(f"insert {row} {place}")
        new = _new_entry(new_id, kind)
        apply = partial(insert_entry, document, new, **place)
        return Change(apply, _moved(rows, [row], place))
    id = data.draw(ids)
    note(f"{kind} {id} {place}")
    entry = [row for row in rows if id in (*row.above, row.id)]
    rest = [row for row in rows if row not in entry]
    if kind == "move":
        apply = partial(move_entry, document, id, **place)
        return Change(apply, _moved(rest, entry, place) if entry else None)
    return Change(partial(remove_entry, document, id), rest if entry else None)


@each_bill
@given(data=st.data())
def test_a_new_structure_keeps_all_the_work(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    document = from_xml(canonical(source))
    assume(document.bill_of_quantities is not None)

    for count in range(data.draw(st.integers(3, 12))):
        change = _any_change(document, f"new{count}", data)
        if change.wanted is None:
            with pytest.raises(Error, match="^bill_of_quantities: "):
                change.apply()
            continue
        before = _parts(document)
        document = change.apply()
        assert _bill(document) == change.wanted
        after = _parts(document)
        assert all(after[id] == before[id] for id in after.keys() & before.keys())

    # The new numbers are unique and ascend from top to bottom.
    depth = max((len(row.above) for row in _bill(document)), default=0)
    assume(depth <= 5)
    parts = _parts(document)
    document = renumber(
        _with_levels(document, depth + 1), step=data.draw(st.integers(1, 100))
    )
    assert _parts(document) == parts
    numbers = _numbers(document)
    assert numbers == sorted(set(numbers))

    # The file is valid, except for references to removed entries, and for totals that
    # are missing because they would have too many digits.
    problem = schema.problem(to_xml(document))
    is_too_large = any(it.total is None for it in find_all(document, Totals))
    assert problem is None or problem.endswith("to no ID") or is_too_large, problem
