"""GAEB 3.1 §4.3, 3.2 §4.6.15, 3.3/3.4 §4.6.16 and X83/X84 PerfDescr/Description/@ID."""

from copy import deepcopy
from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from preparation import reference
from tender import DATE, PROGRAM, xml

REMARK, PERF = "DBDGJNLA", "DBDGFLOA"
FIRST, SECOND = (c * 8 + ("-" + c * 4) * 3 + "-" + c * 12 for c in "ab")


def complement(node):
    return node.find(".//{*}TextComplement[@Kind='Bidder']")


def sample(root, phase, base, version, double):
    tree = xml(base.read_bytes())
    original = root / f"files/42/Musterdatei_3.1_2008-001.X{phase}"
    doc = xml(original.read_bytes())
    for tag, scope in (("Remark", "BoQBody"), ("PerfDescr", "Itemlist")):
        carrier = next(n for n in doc.iter("{*}" + tag) if complement(n) is not None)
        for node in carrier.iter():
            node.tag = f"{{{ET.QName(tree).namespace}}}{ET.QName(node).localname}"
        tree.find(".//{*}" + scope).insert(0, carrier)
    if version != "3.1":
        desc = next(complement(carrier).iterancestors("{*}Description"))
        desc.set("ID", FIRST)
        if double:
            other = deepcopy(desc)
            other.set("ID", SECOND)
            carrier.append(other)
    return ET.tostring(tree, encoding="utf-8")


def marks(raw, tree, *pairs):
    points = locations(raw, tree)
    return ",".join(sorted(f"{code}@{points[node]}" for code, node in pairs)) or "-"


def control(name, tree, *issues):
    raw = ET.tostring(tree, encoding="utf-8")
    return name, raw, marks(raw, tree, *issues)


def missing(tree, tag, version):
    info = tree.find(".//{*}BoQInfo")
    # GAEB 3.1 Regeln DA84, BoQBody / Itemlist: Remark entfällt.
    if tag == "Remark" and version == "3.1":
        return
    yield "bid.complement-missing", info
    if tag == "PerfDescr" and version != "3.1":
        yield "bid.description-id", info


def controls(raw, version):
    yield "reference", raw, "-"
    for carrier in ("Remark", "PerfDescr"):
        tree = xml(raw)
        node = tree.find(".//{*}" + carrier)
        label = complement(node)
        label.set("MarkLbl", "62")
        yield control(
            carrier + "-label",
            tree,
            ("bid.complement", label),
            ("bid.complement-missing", node),
        )
        node.getparent().remove(node)
        yield control(carrier + "-absent", tree, *missing(tree, carrier, version))
    tree = xml(raw)
    node = tree.find(".//{*}PerfDescr")
    node.find("{*}PerfNo").text = "1004"
    yield control(
        "number",
        tree,
        *missing(tree, "PerfDescr", version),
        ("bid.complement", complement(node)),
    )
    if version != "3.1":
        tree = xml(raw)
        desc = tree.find(".//{*}PerfDescr/{*}Description")
        desc.set("ID", SECOND)
        yield control("changed", tree, ("bid.description-id", desc))
        del desc.attrib["ID"]
        yield control("deleted", tree, ("bid.description-id", desc))


def inputs(kind):
    if kind == "double":
        return {REMARK: "Dr. Müller & Sohn", FIRST: "Fabrikat A", SECOND: "Typ <B>"}
    data = {REMARK: "Dr. Müller & Sohn", PERF: "Fabrikat A"}
    data.pop(kind, None)
    return data


def prepare(request, args, kind):
    address, lines = args
    return request.prepare_bid(
        DATE,
        PROGRAM,
        bidder=gaeb.Bidder(*address),
        prices={k: Decimal(up) for k, (up, _) in lines.items()},
        complements={(key, "61"): value for key, value in inputs(kind).items()},
    )


def inspect(raw, kind, v):
    tree = xml(raw)
    assert tree.findtext(".//{*}PerfDescr/{*}PerfNo") == "1003"
    found = []
    for tag in ("Remark", "PerfDescr"):
        (node,) = tree.iter("{*}" + tag)
        for text in node.iter("{*}TextComplement"):
            desc = next(text.iterancestors("{*}Description"))
            assert (text.get("MarkLbl"), text.get("Kind")) == ("61", "Bidder")
            found.append(
                (tag, desc.get("ID"), "".join(text.find("{*}ComplBody").itertext()))
            )
        assert not list(node.iter("{*}Text", "{*}PerfLbl"))
    desc = None if v == "3.1" else FIRST
    labels = {
        REMARK: ("Remark", None),
        PERF: ("PerfDescr", desc),
        FIRST: ("PerfDescr", FIRST),
        SECOND: ("PerfDescr", SECOND),
    }
    expect = [(*labels[key], text) for key, text in inputs(kind).items()]
    assert found == expect, (found, expect)


def responses(root, source, key, v, args):
    request = gaeb.Document(source.read_bytes())
    if not key.endswith("-double"):
        base = root / "preparation" / f"{key}-1.X84"
        for label, raw, expected in controls(sample(root, 84, base, v, False), v):
            yield label, raw, "-", "-", expected
    for kind in ["double"] if key.endswith("-double") else ["complete", REMARK, PERF]:
        raw = prepare(request, args, kind).document.to_bytes()
        inspect(raw, kind, v)
        pending = expected = "-"
        if kind in (REMARK, PERF):
            before, after = xml(source.read_bytes()), xml(raw)
            field = complement(before.find(f".//*[@ID='{kind}']"))
            carrier = after.find(
                ".//{*}" + ("Remark" if kind == REMARK else "PerfDescr")
            )
            pending = marks(source.read_bytes(), before, ("phase.complement", field))
            expected = marks(raw, after, ("bid.complement-missing", carrier))
        yield kind, raw, kind, pending, expected


def run(root, verdicts):
    out = root / "remark_answers"
    out.mkdir(exist_ok=True)
    args = reference(root)
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probes,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, y, path, v, *_ in rows(root / "preparation/cases.tsv"):
            base = Path(path)
            if base.stem == "sortsys":
                continue
            for double in [False] if v == "3.1" else [False, True]:
                key = base.stem + ("-double" if double else "")
                source = out / f"{key}.X83"
                source.write_bytes(sample(root, 83, base, v, double))
                print(x, source, v, "83", "Award", "bid", file=probes, sep="\t")
                for name, raw, kind, pending, expected in responses(
                    root, source, key, v, args
                ):
                    right = out / f"{key}-{name}.X84"
                    right.write_bytes(raw)
                    print(y, right, v, "84", "Award", "bid", file=probes, sep="\t")
                    print(source, right, kind, pending, expected, file=cases, sep="\t")
    for row, status in zip(rows(manifest), verdicts(root, manifest), strict=True):
        assert status == "valid", (row, status)


def diagnostics(errors):
    return ",".join(sorted(f"{e.code}@{e.line}:{e.column}" for e in errors)) or "-"


def check(root):
    out = root / "remark_answers"
    args = reference(root)
    schemas = cache(gaeb.Schema)
    for x, path, *_ in rows(out / "probe.tsv"):
        document = gaeb.Document(Path(path).read_bytes())
        assert not schemas(Path(x)).validate(document), path
    cases = list(rows(out / "cases.tsv"))
    assert len(cases) == 54
    for source, right, kind, pending, expected in cases:
        original = Path(source).read_bytes()
        request = gaeb.Document(original)
        raw = Path(right).read_bytes()
        if kind != "-":
            bid = prepare(request, args, kind)
            assert diagnostics(bid.open) == pending, (right, bid.open)
            assert bid.document.to_bytes() == raw
            if kind == "double":
                try:
                    prepare(request, args, "complete")
                except ValueError as exc:
                    assert "phase.complement" in str(exc)
                else:
                    raise AssertionError("ambiguous PerfDescr label")
        errors = request.check_bid(gaeb.Document(raw))
        assert diagnostics(errors) == expected, (right, errors, expected)
        assert request.to_bytes() == original
