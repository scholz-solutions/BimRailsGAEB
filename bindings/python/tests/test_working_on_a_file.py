"""A file is worked on until it is ready. README.md explains each test."""

import re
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
    Item,
    ItemFlags,
    MarkupItem,
    PerformanceDescription,
    Remark,
    Span,
    Text,
    TextNode,
    Totals,
    Version,
    convert,
    edit,
    find,
    insert_entry,
    move_entry,
    read_str,
    remove_entry,
    renumber,
    write_string,
)
from gaeb_documents import documents
from gaeb_schemas import (
    CASES,
    Edition,
    Schemas,
    each_edition,
    each_version_and_phase,
    is_trade,
)
from gaeb_steps import steps_to_a_valid_file, with_missing_numbers, with_references
from gaeb_xml import canonical
from hypothesis import assume, given, note
from hypothesis import strategies as st


@each_version_and_phase
@given(data=st.data())
def test_each_phase_can_be_reached_step_by_step(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    own_edition, own_phase = data.draw(st.sampled_from(CASES))
    own = schemas.load(own_edition, own_phase)
    source = read_str(
        canonical(data.draw(documents(own.root, own_edition.header(own_phase))))
    )
    # The full number of an element contains those of its sections.
    source = with_missing_numbers(source)
    # The references of an order come from the bill as it was before the first step.
    source = with_references(source, phase)
    version = getattr(Version, edition.name)
    note(f"from {own_edition.version} {own_phase}")

    # Change the phase first. Then save and reopen the file after some step, although
    # it is still incomplete and contains more than the phase allows.
    work = source.__replace__(phase=phase)
    steps = data.draw(st.permutations(steps_to_a_valid_file(phase)))
    saved = data.draw(st.sampled_from(range(len(steps))))
    for i, step in enumerate(steps):
        work = step(work)
        if i == saved:
            work = read_str(write_string(work))
    document, _ = convert(work, version=version, phase=phase)
    problem = schemas.load(edition, phase).problem(write_string(document))
    # References to entries that the phase does not allow stay, as documented.
    target = re.fullmatch(r"reference '(.*)' to no ID", problem or "")
    if target and f' ID="{target[1]}"' in write_string(work):
        problem = None
    # Two problems are accepted: another schema may allow only shorter texts or
    # other values, and a price in the billions may give a total too many digits.
    is_limit = re.search(r"\[facet|is not a valid value", problem or "")
    is_too_large = any(it.total is None for it in find(document, Totals))
    is_other = (edition, is_trade(phase)) != (own_edition, is_trade(own_phase))
    assert problem is None or is_too_large or (is_limit and is_other), problem

    # It does not matter whether the phase is changed first or last.
    other, _ = convert(source, version=version, phase=phase)
    for step in steps:
        other = step(other)
    assert convert(other, phase=phase)[0] == document


class Row(NamedTuple):
    """An entry of the bill, with the identifiers of the categories it is in."""

    above: tuple[str, ...]
    id: str
    kind: str
    number: str


def _rows(content: Any, above: tuple[str, ...] = ()) -> list[Row]:
    """The entries of the bill from top to bottom."""
    # The value of a variant is its only element.
    entries: Any = content[0] if content else ()
    rows: list[Row] = []
    for entry in entries:
        value = entry[0]
        kind = type(value).__name__.replace("MarkupItem", "Item")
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
    for kind in (Category, Item, MarkupItem, Remark, PerformanceDescription):
        for value in find(document, kind):
            if isinstance(value, Category):
                value = value.__replace__(content=None, number=None)
            elif isinstance(value, Item | MarkupItem):
                value = value.__replace__(number=None, index=None)
            parts[value.id] = value
    return parts


def _new_entry(id: str, is_category: bool) -> Entry:
    span = TextNode.Span(Span(text="Mauerwerk"))
    label = Text(content=[TextNode.Paragraph(Text(content=[span]))])
    if is_category:
        return Entry.Category(Category(id=id, number="1", label=label))
    text = Text(content=[TextNode.Text(label)])
    description = Description(outline=text, detail=text)
    return Entry.Item(
        Item(
            id=id,
            number="1",
            quantity="1",
            unit="m2",
            flags=ItemFlags(),
            description=description,
        )
    )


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
        is_category = data.draw(st.booleans())
        row = Row((), new_id, "Category" if is_category else "Item", "1")
        note(f"insert {row} {place}")
        new = _new_entry(new_id, is_category)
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


@each_edition
@given(data=st.data())
def test_a_new_structure_keeps_all_the_work(
    schemas: Schemas, edition: Edition, data: st.DataObject
):
    schema = schemas.load(edition, "83")
    source = data.draw(documents(schema.root, edition.header("83")))
    document = read_str(canonical(source))
    assume(document.bill_of_quantities is not None)

    for count in range(data.draw(st.integers(3, 12))):
        change = _any_change(document, f"new{count}", data)
        if change.wanted is None:
            with pytest.raises(ValueError, match="^bill_of_quantities: "):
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
    problem = schema.problem(write_string(document))
    is_too_large = any(it.total is None for it in find(document, Totals))
    assert problem is None or problem.endswith("to no ID") or is_too_large, problem
