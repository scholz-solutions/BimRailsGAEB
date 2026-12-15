"""Check the lifetime of live references against the System.Xml-checked tree edits."""

from itertools import groupby
from pathlib import Path
from unittest import TestCase

import bimrails_gaeb as gaeb
import tree_edits

raises = TestCase().assertRaises


def reinsert(editor, schema, anchor, fragment, raw):
    area = editor.element("area0")
    item = editor.element("area1")
    expected = tree_edits.fragments(fragment)["area1"]
    raises(ValueError, editor.renumber, schema, "area0", "20", None)
    assert area.to_bytes() == fragment and item.to_bytes() == expected
    editor.remove(schema, "area0")
    assert editor.document().to_bytes() == raw
    for ref in (area, item):
        raises(ReferenceError, ref.to_bytes)
    editor.insert_before(schema, anchor, fragment)
    for ref in (area, item):
        raises(ReferenceError, ref.to_bytes)
    assert editor.element("area1").to_bytes() == expected


def verify(row, schema, raw, original):
    _, _, op, key, arg, status, target = row
    count = 0
    editor = gaeb.Document(raw).editor()
    ref = editor.element(key)
    alias = editor.element(f" {key}\t")
    assert ref.to_bytes() == original[key]
    if status != "ok":
        raises(ValueError, tree_edits.apply, editor, schema, op, key, arg)
        assert editor.document().to_bytes() == raw
        del editor
        assert ref.to_bytes() == original[key]
        return 0
    tree_edits.apply(editor, schema, op, key, arg)
    if op == "insert_before":
        fragment = Path(arg).read_bytes()
        if fragment.startswith(b'<BoQCtgy ID="area0"'):
            reinsert(editor, schema, key, fragment, raw)
            count = 1
    assert editor.document().to_bytes() == Path(target).read_bytes()
    del editor
    if op == "remove":
        raises(ReferenceError, ref.to_bytes)
        raises(ReferenceError, alias.to_bytes)
    else:
        expected = Path(arg).read_bytes() if op == "replace" else original[key]
        assert ref.to_bytes() == alias.to_bytes() == expected, target
    return count


def prefixed(out, schema):
    raw = (out / "prefix.X83").read_bytes()
    restored = (out / "restored.X83").read_bytes()
    key = "position_1_0"
    editor = gaeb.Document(raw).editor()
    item = editor.element(key)
    part = item.to_bytes()
    assert part == (out / "item.xml").read_bytes()
    editor.replace(schema, key, part)
    assert editor.document().to_bytes() == restored and item.to_bytes() == part
    editor.remove(schema, key)
    assert editor.document().to_bytes() == (out / "removed.X83").read_bytes()
    editor.insert_before(schema, "position_1_1", part)
    assert editor.document().to_bytes() == restored
    raises(ReferenceError, item.to_bytes)
    assert editor.element(key).to_bytes() == part


def check(root):
    rows = (root / "tree_edits/cases.tsv").read_text(encoding="utf-8").splitlines()
    subtrees = 0
    for (xsd, src), cases in groupby(
        (line.split("\t") for line in rows), lambda r: tuple(r[:2])
    ):
        schema = gaeb.Schema(Path(xsd))
        if Path(src).name == "sortsys.x83":
            prefixed(root / "tree_edits", schema)
        raw = Path(src).read_bytes()
        original = tree_edits.fragments(raw)
        subtrees += sum(verify(row, schema, raw, original) for row in cases)
    assert subtrees == 4
    print(len(rows), "element handles and", subtrees, "subtree reinsertions checked")
