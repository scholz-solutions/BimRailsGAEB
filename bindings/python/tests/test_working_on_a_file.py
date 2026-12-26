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
    TextSource,
    Totals,
    Usage,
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
from lxml import etree

# How the test calls new entries whose identifiers the library chooses. No identifier
# contains a space.
COPY = "copy of "
NEW = "new entry"
# The references of a text to its source.
SOURCES = {"RefRNo", "RefPerfNo"}


class Row(NamedTuple):
    """An entry of the bill, with the identifiers of the categories it is in."""

    above: tuple[str, ...]
    id: str
    kind: str
    number: str

    def renamed(self, names: dict[str, str]) -> "Row":
        """The entry with other identifiers."""
        above = tuple(names.get(id, id) for id in self.above)
        return self._replace(above=above, id=names.get(self.id, self.id))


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
    """The entries of the bill by identifier, without place, number and references."""
    document = edit(document, TextSource, lambda it: TextSource(kind=it.kind))
    document = edit(document, Usage, lambda it: it.__replace__(base_items=()))
    document = edit(
        document,
        MarkupItem,
        lambda it: it.__replace__(items=(), marked_quantities=()),
    )
    parts: dict[str | None, Any] = {}
    entries: tuple[Any, ...] = find_all(document, Entry)
    for entry in entries:
        id = entry.value.id
        value = entry.value.__replace__(id=None)
        if isinstance(value, Category):
            value = value.__replace__(content=None, number=None)
        elif isinstance(value, Item | MarkupItem | MaterialItem):
            value = value.__replace__(number=None, index=None)
        parts[id] = type(entry)(value)
    return parts


class Link(NamedTuple):
    """A reference in the file, and the entry or lot group that contains it."""

    owner: str
    element: str
    target: str
    quantity: str

    def renamed(self, names: dict[str, str]) -> "Link":
        """The reference with other identifiers."""
        owner = names.get(self.owner, self.owner)
        return self._replace(owner=owner, target=names.get(self.target, self.target))


def _links(document: Document) -> list[Link]:
    links: list[Link] = []
    for node in etree.fromstring(to_xml(document)).iterfind(".//{*}*[@IDRef]"):
        above = [*node.iterancestors()]
        owner = next((it.get("ID", "") for it in above if it.get("ID")), "")
        quantity = above[0].findtext("{*}SubQty", "")
        element = etree.QName(node).localname
        links.append(Link(owner, element, node.get("IDRef", ""), quantity))
    return sorted(links)


def _changed_links(links: list[Link], old: set[str], new: set[str]) -> list[Link]:
    """The references after the bill with the entries `old` got the entries `new`."""
    names = {id: COPY + id for id in old if COPY + id in new}
    links = [*links, *(it.renamed(names) for it in links if it.owner in names)]
    gone = old - new
    # A lot group disappears with its last lot.
    lots: dict[str, set[str]] = {}
    for link in links:
        if link.element == "RefLotNo" and link.owner:
            lots.setdefault(link.owner, set()).add(link.target)
    while more := {id for id, own in lots.items() if own <= gone} - gone:
        gone |= more
    return sorted(
        it
        for it in links
        if it.owner not in gone and (it.target not in gone or it.element in SOURCES)
    )


def _new_entry(id: str | None, kind: str) -> Entry:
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
    kind = data.draw(st.sampled_from(["insert", "copy", "move", "remove"]))
    if kind == "insert":
        kinds = ["Category", "Item"]
        if document.phase == "52":
            kinds.append("Hourly")
        kind = data.draw(st.sampled_from(kinds))
        given = data.draw(st.sampled_from([new_id, None]))
        row = Row((), given or NEW, kind.replace("Hourly", "Item"), "1")
        note(f"insert {row} {place}")
        new = _new_entry(given, kind)
        apply = partial(insert_entry, document, new, **place)
        return Change(apply, _moved(rows, [row], place))
    id = data.draw(ids)
    note(f"{kind} {id} {place}")
    entry = [row for row in rows if id in (*row.above, row.id)]
    if kind == "copy" and entry:
        names = {row.id: COPY + row.id for row in entry}
        copy = [row.renamed(names) for row in entry]
        entries: tuple[Any, ...] = find_all(document, Entry)
        new = next(it for it in entries if it.value.id == id)
        apply = partial(insert_entry, document, new, **place)
        return Change(apply, _moved(rows, copy, place))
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
    bill = document.bill_of_quantities
    assume(bill is not None)
    if bill and data.draw(st.booleans()):
        # The user starts a new bill, to which the old wage change does not refer.
        bill = BillOfQuantities(
            id=bill.id,
            name=bill.name,
            title=bill.title,
            date=bill.date,
            text_completeness=bill.text_completeness,
            breakdown=bill.breakdown,
        )
        document = document.__replace__(bill_of_quantities=bill, wage_change=None)

    for count in range(data.draw(st.integers(3, 12))):
        change = _any_change(document, f"new{count}", data)
        if change.wanted is None:
            with pytest.raises(Error, match="^bill_of_quantities: "):
                change.apply()
            continue
        old, parts, links = _bill(document), _parts(document), _links(document)
        document = change.apply()
        rows = _bill(document)
        # Entries keep their identifiers. Those without one and copies get a new one.
        names = {it.id: new.id for it, new in zip(rows, change.wanted, strict=True)}
        assert all(name == id or " " in name for id, name in names.items())
        assert [row.renamed(names) for row in rows] == change.wanted
        for id, part in _parts(document).items():
            original = names[id or ""].removeprefix(COPY)
            assert part == parts.get(original, part)
        # References never lead to a removed entry, except for the source of a text.
        wanted = _changed_links(links, {row.id for row in old}, set(names.values()))
        assert sorted(it.renamed(names) for it in _links(document)) == wanted

    # The new numbers are unique and ascend from top to bottom.
    depth = max((len(row.above) for row in _bill(document)), default=0)
    assume(depth <= 5)
    parts, links = _parts(document), _links(document)
    document = renumber(
        _with_levels(document, depth + 1), step=data.draw(st.integers(1, 100))
    )
    assert _parts(document) == parts
    assert _links(document) == links
    numbers = _numbers(document)
    assert numbers == sorted(set(numbers))

    # The file is valid, except for texts whose source was removed, and for totals that
    # are missing because they would have too many digits.
    file = etree.fromstring(to_xml(document))
    known = {node.get("ID") for node in file.iter()}
    for node in file.findall(".//{*}*[@IDRef]"):
        if etree.QName(node).localname in SOURCES and node.get("IDRef") not in known:
            next(node.iterancestors()).remove(node)
    problem = schema.problem(canonical(file))
    is_too_large = any(it.total is None for it in find_all(document, Totals))
    assert problem is None or is_too_large, problem
