"""Hypothesis edit sequences over numbered elements in the input XML."""

from copy import deepcopy

import bimrails_gaeb as gaeb
import pytest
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


def draw_args(root, node, action, draw):
    key = node.get("ID")
    if action == "apply_edits":
        peers = node.getparent().xpath("./*[@ID and @RNoPart]")
        subset = draw(
            st.lists(st.sampled_from(peers), min_size=1, max_size=8, unique=True)
        )
        numbers = [(n.get("RNoPart"), n.get("RNoIndex")) for n in subset]
        return [
            (n.get("ID"), *value)
            for n, value in zip(subset, draw(st.permutations(numbers)), strict=True)
        ]
    if action == "remove":
        return (key,)
    if action in ("append", "move_to"):
        parents = root.xpath("//*[local-name()='BoQ' or local-name()='BoQCtgy']/@ID")
        parent = draw(st.sampled_from(parents or [key]))
        if action == "move_to":
            return key, parent
        key = parent
    if action == "move_before":
        peers = [
            n.get("ID") for n in root.iter(node.tag) if n is not node and n.get("ID")
        ]
        return key, draw(st.sampled_from(peers or [key]))
    width = len(node.get("RNoPart"))
    number = str(draw(st.integers(1, 10**width)))
    if action == "renumber":
        return key, number
    fragment = deepcopy(node)
    fragment.set("RNoPart", number)
    if action != "replace":
        fragment.set("ID", "i" + draw(st.uuids()).hex)
    return key, ET.tostring(fragment, with_tail=False)


def effect(root, action, key, args):
    nodes = root.xpath("//*[@ID and @RNoPart]")
    ids = [n.get("ID") for n in nodes]
    assert len(set(ids)) == len(ids)
    # GAEB 3.1 §2.7.2.3 and 3.2–3.4 §4.2.3 require unique sibling numbers.
    numbers = {(n.getparent(), n.get("RNoPart"), n.get("RNoIndex")) for n in nodes}
    assert len(numbers) == len(nodes)
    assert (key not in ids) == (action == "remove")
    if action == "apply_edits":
        for identifier, part, index in args:
            row = nodes[ids.index(identifier)]
            assert (row.get("RNoPart"), row.get("RNoIndex")) == (part, index)
    if action == "renumber":
        assert nodes[ids.index(key)].get("RNoPart") == args[1]
    if action in ("replace", "append", "insert_before"):
        fragment = ET.fromstring(args[1])
        assert nodes[ids.index(fragment.get("ID"))].attrib == fragment.attrib
    if action == "move_before":
        assert ids.index(key) < ids.index(args[1])
    if action == "move_to":
        assert args[1] in nodes[ids.index(key)].xpath("ancestor::*/@ID")


def apply(editor, handle, action, args, draw):
    inputs = args
    if action in ("replace", "insert_before", "append"):
        fragment = ET.fromstring(args[1])
        entry = (
            handle.entry(*(fragment.get(k) for k in ("ID", "RNoPart", "RNoIndex")))
            if draw(st.booleans())
            else gaeb.BillEntry.read(args[1])
        )
        inputs = args[0], entry
    if action == "apply_edits":
        editor.apply_edits([gaeb.BillEdit.renumber(*a) for a in args])
    elif draw(st.booleans()):
        editor.apply_edits([getattr(gaeb.BillEdit, action)(*inputs)])
    else:
        getattr(editor, action)(*inputs)


def sequence(doc, draw, schema, validate):
    original = doc.to_bytes()
    root = ET.fromstring(original)
    model = doc.model()
    if not isinstance(model, gaeb.Award):
        assert not hasattr(model, "editor")
        return
    editor = model.editor(schema)
    handles = []
    for action in draw(st.lists(st.sampled_from(actions), min_size=1, max_size=8)):
        nodes = root.xpath("//*[@ID and @RNoPart]")
        if not nodes:
            break
        node = draw(st.sampled_from(nodes))
        key = node.get("ID")
        handles.append((key, editor.element(key)))
        args = draw_args(root, node, action, draw)
        before = editor.document().to_bytes()
        try:
            apply(editor, handles[-1][1], action, args, draw)
        except gaeb.GaebError as exc:
            assert exc.code and exc.message and exc.line > 0 and exc.column > 0
            assert editor.document().to_bytes() == before
            event(f"rejected {action}")
            yield "rejected"
            continue
        # GAEB 3.1 §4.3 D84, 3.2 §4.6.18, 3.3–3.4 §4.6.19.
        assert doc.phase != "84"
        raw = editor.document().to_bytes()
        assert validate(raw)
        root = ET.fromstring(raw)
        effect(root, action, key, args)
        event(f"accepted {action}")
        yield action
    assert doc.to_bytes() == original
    del editor
    remaining = {e.get("ID"): e for e in root.xpath("//*[@ID and @RNoPart]")}
    for key, handle in handles:
        if key in remaining:
            assert ET.fromstring(handle.to_bytes()).attrib == remaining[key].attrib
        else:
            with pytest.raises(ReferenceError):
                handle.to_bytes()
