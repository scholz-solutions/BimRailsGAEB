"""GAEB 3.1 §§2.7.2–2.7.5, 3.2–3.4 §§4.2–4.5 and BVBS AVA 3.3 §§1.8, 1.15–1.25."""

from itertools import groupby
from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
import renumber
from lxml import etree as ET


def fragments(raw):
    # Expat offsets preserve CRLF and the original markup, even for nested categories.
    parser = expat.ParserCreate()
    stack, found = [], {}

    def start(name, attrs):
        if name in {"BoQCtgy", "Item", "MarkupItem"}:
            stack.append((attrs["ID"].strip(" \t\r\n"), parser.CurrentByteIndex))

    def end(name):
        if name in {"BoQCtgy", "Item", "MarkupItem"}:
            key, pos = stack.pop()
            found[key] = raw[pos : raw.index(b">", parser.CurrentByteIndex) + 1]

    parser.StartElementHandler, parser.EndElementHandler = start, end
    parser.Parse(raw, True)
    return found


def published(parts, ids, version):
    for key in ("2.1.1.20.A", "1.20", "1.30.20.50"):
        yield "remove", key, "", "ok"
    for key in ("1.20.10", "1.10.30"):
        yield "remove", key, "", "xsd"
    # 3.1 §2.7.5.2 permits an unpaired base. From 3.2 §4.5.2 it requires a variant.
    yield "remove", "1.10.40", "", "ok" if version == "3.1" else "no-alternative"

    area = parts["1.20"].replace(b'RNoPart="20"', b'RNoPart="19"', 1)
    for i, oz in enumerate(("1.20", "1.20.10", "1.20.20", "1.20.40", "1.20.50")):
        area = area.replace(ids[oz].encode(), f"area{i}".encode())
    yield "insert_before", "1.20", area, "ok"
    indexed = parts["2.1.1.20.A"].replace(b'RNoIndex="A"', b'RNoIndex="0"')
    yield "insert_before", "2.1.1.20.A", indexed, "xsd"
    indexed = indexed.replace(ids["2.1.1.20.A"].encode(), b"indexed")
    yield "insert_before", "2.1.1.20.A", indexed, "ok"
    mark = parts["1.30.20.50"].replace(ids["1.30.20.50"].encode(), b"mark")
    yield "insert_before", "1.30.20.50", mark, "duplicate-oz"
    yield "insert_before", "1.30.20.50", mark.replace(b'"50"', b'"45"', 1), "ok"

    for key, before, after in (
        ("1.20.10", b"<Qty>20.000", b"<Qty>20.010"),
        ("2.1.1", b"Erdarbeiten", b"Erdbau"),
        ("1.30.20.50", b"schlechtem Wetter", b"Regen"),
    ):
        assert before in parts[key]
        yield "replace", key, parts[key].replace(before, after), "ok"

    # 3.1 §2.7.4.4 / 3.2–3.4 §4.4.4: RefRNo has an IDREF but no XSD target type.
    rep = parts["1.20.40"]
    for oz, status in (("1.20.20", "chain"), ("1.20", "wrong-kind")):
        changed = rep.replace(ids["1.20.10"].encode(), ids[oz].encode())
        yield "replace", "1.20.40", changed, status
    yield "replace", "1.20.40", rep.replace(b"<QU>m3", b"<QU>m2"), "unit"
    extra = (
        b'<BoQCtgy ID="inner" RNoPart="1"><LblTx><p><span>X</span></p></LblTx><BoQBody>'
    )
    nested = parts["2.1.1"].replace(b"<Itemlist>", extra + b"<Itemlist>")
    nested = nested.replace(b"</Itemlist>", b"</Itemlist></BoQBody></BoQCtgy>")
    yield "replace", "2.1.1", nested, "depth"

    for key, anchor, status in (
        ("1.20.20", "2.1.3.40", "ok"),
        ("2.1.3", "1.10", "ok"),
        ("1.30.30.40", "2.1.1.9999.Z", "ok"),
        ("1.20.10", "2.1.3.40", "forward-ref"),
        ("1.10.20.34", "2.1.3.40", "split-alternative"),
        ("2.1.1.20.A", "2.1.1.20", "order"),
        ("2.1.4.20", "2.1.1.20.A", "duplicate-oz"),
        ("2.1.1", "3.10", "xsd"),
    ):
        yield "move_before", key, anchor, status


def flat(item, key):
    yield "replace", "1", item.replace(b"<Qty>1", b"<Qty>1.200"), "ok"
    added = item.replace(b'RNoPart="1"', b'RNoPart="0A"')
    attr = f' ID="{key}"'.encode()
    yield "insert_before", "1", added.replace(attr, b' ID="added"'), "ok"
    yield "insert_before", "1", added.replace(attr, b""), "xsd"


def proposals(source, mode, version):
    raw = source.read_bytes()
    ids = {
        renumber.oz(n): n.get("ID") for n in renumber.xml(raw).xpath("//*[@RNoPart]")
    }
    found = fragments(raw)
    parts = {oz: found[i] for oz, i in ids.items()}
    steps = (
        flat(parts["1"], ids["1"])
        if mode == renumber.FLAT
        else published(parts, ids, version)
    )
    for op, key, arg, status in steps:
        part = parts[key]
        if op == "move_before":
            anchor = parts[arg]
            data = raw.replace(part, b"").replace(anchor, part + anchor)
            arg = ids[arg]
        elif op == "remove":
            data = raw.replace(part, b"")
        else:
            data = raw.replace(part, arg + part if op == "insert_before" else arg)
        assert data != raw
        yield op, ids[key], arg, status, data


def id_edits(raw, source):
    # XSD 1.0 Part 2 §§3.3.8, 4.3.6: xs:ID collapses XML whitespace.
    key, anchor = "position_1_10", "position_1_9"
    original = fragments(raw)[key]
    part = original.replace(b'ID="position_1_10"', b'ID=" position_1_10&#x9;"')
    part = part.replace(b'RNoPart="11"', b'RNoPart="12"')
    rest = raw.replace(original, b"")
    raw = raw.replace(original, part)
    source.write_bytes(raw)
    yield "remove", key, "", "ok", rest
    yield "replace", key, original, "ok", raw.replace(part, original)
    for name, status in ((b"extra", "ok"), (key.encode(), "xsd")):
        added = original.replace(key.encode(), name)
        yield "insert_before", key, added, status, raw.replace(part, added + part)
    before = fragments(rest)[anchor]
    yield "move_before", key, anchor, "order", rest.replace(before, part + before)


def prefixed(raw, out):
    # Namespaces in XML §6.1. lxml redeclares the inherited prefix on extraction.
    doc = renumber.xml(raw)
    root = ET.Element(doc.tag, nsmap={"g": doc.nsmap[None]})
    root.extend(doc)
    item = root.find(".//{*}Item[@ID='position_1_0']")
    part = ET.tostring(item, with_tail=False)
    (out / "item.xml").write_bytes(part)
    source = ET.tostring(root)
    at = source.index(b'<g:Item ID="position_1_0"')
    item.getparent().remove(item)
    removed = ET.tostring(root)
    restored = removed[:at] + part + removed[at:]
    assert ET.tostring(renumber.xml(restored), method="c14n") == ET.tostring(
        renumber.xml(source), method="c14n"
    )
    for name, data in (
        ("prefix", source),
        ("removed", removed),
        ("restored", restored),
    ):
        path = out / f"{name}.X83"
        path.write_bytes(data)
        yield path


def inputs(rows, out):
    for xsd, source, version, mode in sorted(renumber.inputs(rows, out)):
        yield xsd, source, version, "81", "source", proposals(source, mode, version)
    for xsd, path, v, phase, _, kind, valid in rows:
        if (
            valid
            and kind == "foreign"
            and path.parent.name == "sortsys"
            and phase in {"81", "82", "83", "85", "86"}
        ):
            src = out / path.name
            yield xsd, src, v, phase, "id-source", id_edits(path.read_bytes(), src)
            if phase == "83":
                for case in prefixed(path.read_bytes(), out):
                    yield xsd, case, v, phase, "prefix", ()


def run(root, rows, verdicts):
    out = root / "tree_edits"
    out.mkdir(exist_ok=True)
    probe = out / "probe.tsv"
    cases, checks = [], []
    with probe.open("w", encoding="utf-8") as stream:
        for xsd, source, version, phase, kind, steps in inputs(rows, out):
            print(xsd, source, version, phase, "Award", kind, sep="\t", file=stream)
            checks.append((source, True))
            for op, key, arg, status, data in steps:
                target = out / f"{len(cases)}-{status}.X{phase}"
                target.write_bytes(data)
                if isinstance(arg, bytes):
                    fragment = target.with_suffix(".xml")
                    fragment.write_bytes(arg)
                    arg = fragment
                print(
                    xsd, target, version, phase, "Award", status, sep="\t", file=stream
                )
                checks.append((target, status != "xsd"))
                cases.append((xsd, source, op, key, arg, status, target))
    for (file, valid), answer in zip(checks, verdicts(root, probe), strict=True):
        assert (answer == "valid") == valid, (file, answer)
    assert len(cases) == 4 * 26 + 5 * 3 + 5 * 5
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)
    print(len(cases), "tree edits checked with System.Xml")


def apply(doc, schema, op, key, arg):
    if op == "remove":
        return doc.remove(schema, key)
    if op == "move_before":
        return doc.move_before(schema, key, arg)
    if op == "insert_before":
        return doc.insert_before(schema, key, Path(arg).read_bytes())
    assert op == "replace"
    return doc.replace(schema, key, Path(arg).read_bytes())


def check(root):
    lines = (root / "tree_edits/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert lines
    for (xsd, src), cases in groupby(
        (row.split("\t") for row in lines), lambda r: tuple(r[:2])
    ):
        schema = gaeb.Schema(Path(xsd))
        raw = Path(src).read_bytes()
        doc = gaeb.Document(raw)
        assert (
            not doc.diagnostics and not doc.check_rules() and not schema.validate(doc)
        )
        for _, _, op, key, arg, status, target in cases:
            try:
                changed = apply(doc, schema, op, key, arg)
            except ValueError as exc:
                assert status != "ok", target
                candidate = gaeb.Document(Path(target).read_bytes())
                assert bool(schema.validate(candidate)) == (status == "xsd"), target
                if status == "order":
                    assert str(exc).startswith("oz.order "), target
            else:
                assert status == "ok", target
                assert changed.to_bytes() == Path(target).read_bytes(), target
                assert not changed.diagnostics and not changed.check_rules()
                assert not schema.validate(changed)
            assert doc.to_bytes() == raw
