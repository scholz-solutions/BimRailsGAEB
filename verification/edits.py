"""Hypothesis edit sequences over numbered elements in the input XML."""

from collections import Counter
from collections.abc import Callable, Iterator
from copy import deepcopy
from decimal import Decimal
from typing import NamedTuple

import bimrails_gaeb as gaeb
import pytest
import xmlschema
from branches import Component
from canonical import XML_SPACE, same, subtree
from generate import Draw, Options, values
from hypothesis import event
from hypothesis import strategies as st
from lxml import etree as ET

actions = [
    "remove",
    "append",
    "insert_before",
    "replace",
    "move_to",
    "move_before",
    "renumber",
    "apply_edits",
]

Validate = Callable[[bytes], bool]


class Renumbering(NamedTuple):
    id: str
    number: str
    rno_index: str | None


class Edit(NamedTuple):
    """An editor call: the addressed ID and a target ID, number or fragment."""

    key: str
    value: str | bytes | None = None
    renumbering: tuple[Renumbering, ...] = ()

    @property
    def fragment(self) -> ET._Element:
        assert isinstance(self.value, bytes)
        return ET.fromstring(self.value)

    @property
    def target(self) -> str:
        assert isinstance(self.value, str)
        return self.value


def xpath(node: ET._Element, query: str, id: str | None = None) -> list[ET._Element]:
    result = node.xpath(query) if id is None else node.xpath(query, id=id)
    assert isinstance(result, list)
    return [n for n in result if isinstance(n, ET._Element)]


def numbered(root: ET._Element) -> list[ET._Element]:
    return xpath(root, "//*[@ID and @RNoPart]")


def draw_edit(root: ET._Element, node: ET._Element, action: str, draw: Draw) -> Edit:
    key = str(node.get("ID"))
    if action == "apply_edits":
        parent = node.getparent()
        assert parent is not None
        peers = xpath(parent, "./*[@ID and @RNoPart]")
        subset = draw(
            st.lists(st.sampled_from(peers), min_size=1, max_size=8, unique=True)
        )
        numbers = [(str(n.get("RNoPart")), n.get("RNoIndex")) for n in subset]
        pairs = zip(subset, draw(st.permutations(numbers)), strict=True)
        return Edit(
            key, renumbering=tuple(Renumbering(str(n.get("ID")), *v) for n, v in pairs)
        )
    if action == "remove":
        return Edit(key)
    if action in ("append", "move_to"):
        parents = [
            str(n.get("ID"))
            for n in xpath(root, "//*[local-name()='BoQ' or local-name()='BoQCtgy']")
            if n.get("ID")
        ]
        parent_id = draw(st.sampled_from(parents or [key]))
        if action == "move_to":
            return Edit(key, parent_id)
        key = parent_id
    if action == "move_before":
        anchors = [
            str(n.get("ID"))
            for n in root.iter(str(node.tag))
            if n is not node and n.get("ID")
        ]
        return Edit(key, draw(st.sampled_from(anchors or [key])))
    width = len(str(node.get("RNoPart")))
    number = str(draw(st.integers(1, 10**width)))
    if action == "renumber":
        return Edit(key, number)
    fragment = deepcopy(node)
    fragment.set("RNoPart", number)
    if action != "replace":
        fragment.set("ID", "i" + draw(st.uuids()).hex)
    return Edit(key, ET.tostring(fragment, with_tail=False))


def clashes(root: ET._Element) -> Counter[tuple[str | None, ...]]:
    """Count repeated sibling numbers, keyed by the enclosing ID and container."""
    numbers: Counter[tuple[str | None, ...]] = Counter()
    for n in numbered(root):
        parent = n.getparent()
        assert parent is not None
        bill = next(n.iterancestors("{*}BoQ"), None)
        if bill is None or "Item" not in [level.kind for level in breakdown(bill)]:
            # Without an item level the breakdown defines no OZ to compare.
            continue
        if ET.QName(parent).localname == "Itemlist" and oz(n) is None:
            # Nor for a position whose number or index the breakdown rejects.
            continue
        owner = next((a.get("ID") for a in n.iterancestors() if a.get("ID")), None)
        key = owner, ET.QName(parent).localname, n.get("RNoPart"), n.get("RNoIndex")
        numbers[key] += 1
    return Counter({k: c - 1 for k, c in numbers.items() if c > 1})


def effect(
    root: ET._Element,
    action: str,
    key: str,
    edit: Edit,
    existing: Counter[tuple[str | None, ...]],
) -> None:
    nodes = numbered(root)
    ids = [n.get("ID") for n in nodes]
    assert len(set(ids)) == len(ids)
    # GAEB 3.1 §2.7.2.3 and 3.2–3.4 §4.2.3 require unique sibling numbers.
    # The editor keeps violations of its input but must not add any.
    added = clashes(root) - existing
    assert not added, added
    assert (key not in ids) == (action == "remove")
    for change in edit.renumbering:
        row = nodes[ids.index(change.id)]
        assert (row.get("RNoPart"), row.get("RNoIndex")) == change[1:]
    if action == "renumber":
        assert nodes[ids.index(key)].get("RNoPart") == edit.target
    if action in ("replace", "append", "insert_before"):
        fragment = edit.fragment
        assert nodes[ids.index(fragment.get("ID"))].attrib == fragment.attrib
    if action == "move_before":
        assert ids.index(key) < ids.index(edit.target)
    if action == "move_to":
        ancestors = xpath(nodes[ids.index(key)], "ancestor::*")
        assert edit.target in [n.get("ID") for n in ancestors]


def untouched(before: ET._Element, after: ET._Element, edit: Edit) -> None:
    """Positions and categories the edit does not involve keep their canonical form."""
    involved = {edit.key, *(r.id for r in edit.renumbering)}
    if isinstance(edit.value, str):
        involved.add(edit.value)
    elif isinstance(edit.value, bytes):
        involved.add(edit.fragment.get("ID"))
    later = {n.get("ID"): n for n in numbered(after)}
    for node in numbered(before):
        related = (*node.iter("*"), *node.iterancestors())
        if {n.get("ID") for n in related} & involved:
            continue
        match = later.get(node.get("ID"))
        assert match is not None, node.get("ID")
        assert subtree(node) == subtree(match), node.get("ID")


def apply(
    editor: gaeb.Editor, handle: gaeb.Element, action: str, edit: Edit, draw: Draw
) -> None:
    if action == "apply_edits":
        editor.apply_edits(
            [
                gaeb.BillEdit.renumber(r.id, number=r.number, index=r.rno_index)
                for r in edit.renumbering
            ]
        )
        return
    inputs: tuple[str | gaeb.BillEntry, ...] = (edit.key,)
    named: dict[str, str] = {}
    if action in ("replace", "insert_before", "append"):
        assert isinstance(edit.value, bytes)
        fragment = edit.fragment
        entry = (
            handle.entry(
                str(fragment.get("ID")),
                number=str(fragment.get("RNoPart")),
                index=fragment.get("RNoIndex"),
            )
            if draw(st.booleans())
            else gaeb.BillEntry.read(edit.value)
        )
        inputs = edit.key, entry
    elif edit.value is not None:
        name = {
            "move_to": "parent_id",
            "move_before": "anchor_id",
            "renumber": "number",
        }
        named = {name[action]: edit.target}
    if draw(st.booleans()):
        editor.apply_edits([getattr(gaeb.BillEdit, action)(*inputs, **named)])
    else:
        getattr(editor, action)(*inputs, **named)


def positions(root: ET._Element) -> list[ET._Element]:
    return [
        n
        for n in root.iter("{*}Item", "{*}MarkupItem")
        if (parent := n.getparent()) is not None
        and ET.QName(parent).localname == "Itemlist"
    ]


def repeated(root: ET._Element) -> list[ET._Element]:
    """Return positions whose number string repeats an earlier one."""
    seen = set()
    result = []
    for node in positions(root):
        categories = [c.get("RNoPart") for c in node.iterancestors("{*}BoQCtgy")]
        key = (*categories[::-1], node.get("RNoPart"), node.get("RNoIndex"))
        if key in seen:
            result.append(node)
        seen.add(key)
    return result


class Level(NamedTuple):
    """One BoQBkdn entry: tgBoQBkdn Type, Length, Num and Alignment."""

    kind: str
    width: int
    numeric: bool
    right: bool

    def part(self, text: str | None) -> str | None:
        """Spell a number part at its fixed width, or None if it does not fit."""
        if not text or len(text) > self.width:
            return None
        if self.numeric:
            return text.zfill(self.width) if text.isascii() and text.isdigit() else None
        # GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: letters, digits, blank and underscore.
        if not all(c.isascii() and (c.isalnum() or c in " _") for c in text):
            return None
        return text.rjust(self.width) if self.right else text.ljust(self.width)


def breakdown(bill: ET._Element) -> list[Level]:
    return [
        Level(
            str(level.findtext("{*}Type")),
            int(str(level.findtext("{*}Length") or 0)),
            level.findtext("{*}Num") == "Yes",
            level.findtext("{*}Alignment") == "right",
        )
        for level in bill.iterfind("{*}BoQInfo/{*}BoQBkdn")
    ]


def oz(node: ET._Element) -> tuple[str | None, ...] | None:
    """The fixed-width OZ of a position, or None where the breakdown leaves it undefined."""
    bill = next(node.iterancestors("{*}BoQ"), None)
    levels = [] if bill is None else breakdown(bill)
    kinds = [level.kind for level in levels]
    if "Item" not in kinds:
        return None
    # GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: up to five levels, the item, an index.
    hierarchy = levels[: kinds.index("Item")]
    item, *suffix = levels[kinds.index("Item") :]
    if len(hierarchy) > 5 or any(level.kind != "Index" for level in suffix):
        return None
    path = [c.get("RNoPart") for c in node.iterancestors("{*}BoQCtgy")][::-1]
    if len(path) > len(hierarchy):
        return None
    parts = [level.part(text) for level, text in zip(hierarchy, path, strict=False)]
    parts += [None] * (len(hierarchy) - len(path))
    parts.append(item.part(node.get("RNoPart")))
    if parts[-1] is None or any(p is None for p in parts[: len(path)]):
        return None
    index = node.get("RNoIndex")
    if index is not None and (not suffix or suffix[0].part(index) != index):
        return None
    return (
        bill.getroottree().getpath(bill) if bill is not None else None,
        *parts,
        index,
    )


def duplicates(root: ET._Element) -> list[ET._Element]:
    """Return positions with a defined OZ that repeats an earlier one."""
    seen = set()
    result = []
    for node in positions(root):
        key = oz(node)
        if key is None:
            continue
        if key in seen:
            result.append(node)
        seen.add(key)
    return result


def ambiguous_request(doc: gaeb.Document, root: ET._Element) -> bool:
    """Check that a request whose OZ repeats takes no bid, as bids refer to it."""
    if doc.family != "Award" or doc.phase != "83" or not repeated(root):
        return False
    # GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1. The OZ must identify each item. The
    # request itself is read, so that it can be checked and renumbered.
    assert isinstance(doc.model(), gaeb.Award)
    with pytest.raises(gaeb.GaebError) as raised:
        doc.derive("84", "2026-01-01", "verification")
    # Editions without a bid phase refuse for that reason first.
    assert raised.value.code in {"gaeb.duplicate", "phase.edition"}, raised.value
    return True


def sequence(
    doc: gaeb.Document, draw: Draw, schema: gaeb.Schema, validate: Validate
) -> Iterator[str]:
    original = doc.to_bytes()
    root = ET.fromstring(original)
    if ambiguous_request(doc, root):
        yield "rejected ambiguous request"
        return
    model = doc.model()
    if not isinstance(model, gaeb.Award):
        assert not hasattr(model, "editor")
        return
    yield "sequence"
    editor = model.editor(schema)
    handles = []
    for action in draw(st.lists(st.sampled_from(actions), min_size=1, max_size=8)):
        nodes = numbered(root)
        if not nodes:
            break
        node = draw(st.sampled_from(nodes))
        key = str(node.get("ID"))
        handles.append((key, editor.element(key)))
        edit = draw_edit(root, node, action, draw)
        before = editor.document().to_bytes()
        try:
            apply(editor, handles[-1][1], action, edit, draw)
        except gaeb.GaebError as exc:
            assert exc.code, exc
            assert exc.message, exc
            # Known positions are one-based; a column needs a line.
            assert exc.line is None or exc.line > 0, exc
            assert exc.column is None or (exc.line is not None and exc.column > 0)
            assert same(editor.document().to_bytes(), before)
            event(f"rejected {action}")
            yield f"rejected {action}"
            continue
        # GAEB 3.1 §4.3 D84, 3.2 §4.6.18, 3.3–3.4 §4.6.19.
        assert doc.phase != "84"
        raw = editor.document().to_bytes()
        assert validate(raw)
        existing = clashes(root)
        prior, root = root, ET.fromstring(raw)
        effect(root, action, key, edit, existing)
        untouched(prior, root, edit)
        event(f"accepted {action}")
        yield f"accepted {action}"
    del editor
    remaining = {e.get("ID"): e for e in numbered(root)}
    for key, handle in handles:
        if key in remaining:
            assert ET.fromstring(handle.to_bytes()).attrib == remaining[key].attrib
        else:
            with pytest.raises(ReferenceError):
                handle.to_bytes()


def entries(
    model: gaeb.Award,
    tree: ET._Element,
    draw: Draw,
    schema: gaeb.Schema,
    validate: Callable[[bytes], ET._Element],
) -> Iterator[str]:
    for name, field in (("BoQCtgy", "LblTx"), ("Item", "Description")):
        options = [
            node
            for node in tree.iter("{*}" + name)
            if node.get("ID")
            and node.get("RNoPart")
            and node.find("{*}" + field) is not None
            and (name != "Item" or (node.findtext("{*}Qty") and node.findtext("{*}QU")))
        ]
        if not options:
            continue
        node = draw(st.sampled_from(options))
        label = node.find("{*}" + field)
        assert label is not None
        text = draw(
            st.sampled_from(
                [v for v in label.itertext() if v.strip()] or [str(node.get("ID"))]
            )
        )
        key, number = str(node.get("ID")), str(node.get("RNoPart"))
        qty = unit = None
        if name == "Item":
            qty = Decimal(str(node.findtext("{*}Qty")))
            unit = str(node.findtext("{*}QU"))
            entry = model.item(key, number, qty, unit, text, node.get("RNoIndex"))
        else:
            entry = model.category(key, number=number, label=text)
        editor = model.editor(schema)
        try:
            editor.replace(key, entry)
        except gaeb.GaebError as exc:
            # A shorter subtree may remove referenced IDs or required OZ levels.
            allowed: tuple[str, ...] = ("oz.", "ref.", "total.category-tax")
            if referenced(tree, node):
                allowed += ("xsd.validation",)
            assert exc.code.startswith(allowed), exc
            event(f"blocked {name} by {exc.code}")
            yield f"blocked {name}"
            continue
        result = validate(editor.document().to_bytes())
        inspect_entry(result, key, number, field, text, qty, unit)
        yield f"replaced {name}"


def referenced(tree: ET._Element, node: ET._Element) -> bool:
    """Whether an IDRef outside `node` names an ID strictly inside it.

    Replacing the subtree then leaves the reference dangling, which XSD 1.0
    Part 1 §3.3.4 (Validation Root Valid (ID/IDREF)) rejects.
    """
    inside = set(node.iter("*"))
    ids = {n.get("ID") for n in inside if n is not node}
    refs = {n.get("IDRef") for n in tree.iter("*") if n not in inside}
    return bool((ids & refs) - {None})


def inspect_entry(
    tree: ET._Element,
    key: str,
    number: str,
    field: str,
    text: str,
    qty: Decimal | None = None,
    unit: str | None = None,
) -> None:
    result = xpath(tree, "//*[@ID=$id]", id=key)
    assert len(result) == 1
    assert result[0].get("RNoPart") == number
    label = result[0].find("{*}" + field)
    assert label is not None
    # Canonical XML 2.0 trims the XML whitespace around the content (goals:
    # round trip), and only that: not U+00A0 as str.strip would.
    assert "".join(label.itertext()) == text.strip(XML_SPACE)
    if qty is not None:
        stated = Decimal(str(result[0].findtext("{*}Qty")))
        assert stated.as_tuple() == qty.as_tuple()
        assert result[0].findtext("{*}QU") == (unit or "").strip(XML_SPACE)
    event("constructed " + ET.QName(result[0]).localname)


def sample(options: Options) -> st.SearchStrategy[str]:
    if isinstance(options, st.SearchStrategy):
        return options
    return st.sampled_from(options)


def numbering(tree: ET._Element, draw: Draw) -> None:
    # GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1. An OZ ends with an item after its levels.
    item = tree.find(".//{*}BoQBkdn")
    assert item is not None
    kind = item.find("{*}Type")
    assert kind is not None
    kind.text = "Item"
    level = deepcopy(item)
    level_kind = level.find("{*}Type")
    assert level_kind is not None
    level_kind.text = "BoQLevel"
    item.addprevious(level)
    remaining = 14
    for part in (level, item):
        width = draw(st.integers(1, remaining - int(part is level)))
        length = part.find("{*}Length")
        assert length is not None
        length.text = str(width)
        remaining -= width


def append_entries(
    model: gaeb.Award,
    tree: ET._Element,
    draw: Draw,
    schema: gaeb.Schema,
    validate: Callable[[bytes], ET._Element],
    xsd: xmlschema.XMLSchema10,
) -> Iterator[str]:
    editor = model.editor(schema)
    bill = tree.find(".//{*}BoQ")
    assert bill is not None
    parent = str(bill.get("ID"))
    item_type = xsd.types["tgItem"]
    assert isinstance(item_type, xmlschema.validators.XsdComplexType)
    content: Component = item_type.content
    fields = {e.local_name: e.type for e in content.iter_elements()}
    for part in tree.iter("{*}BoQBkdn"):
        width = int(str(part.findtext("{*}Length")))
        number = str(draw(st.integers(1, 10**width - 1)))
        key = "i" + draw(st.uuids()).hex
        text = draw(
            st.text(
                st.characters(codec="utf-8", min_codepoint=32, max_codepoint=0xFFFD),
                min_size=1,
            )
        )
        if part.findtext("{*}Type") == "Item":
            qty = Decimal(draw(sample(values(fields["Qty"], "Qty"))))
            unit = draw(sample(values(fields["QU"], "QU")))
            entry = model.item(key, number, qty, unit, text)
            editor.append(parent, entry)
            result = validate(editor.document().to_bytes())
            inspect_entry(result, key, number, "Description", text, qty, unit)
        else:
            entry = model.category(key, number=number, label=text)
            editor.append(parent, entry)
            inspect_entry(
                validate(editor.document().to_bytes()), key, number, "LblTx", text
            )
        yield "appended"
        parent = key
