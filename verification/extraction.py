"""GAEB 3.2–3.4 §§7.1–7.3. X31 extraction and matching with BVBS and Sortsys."""

from collections import Counter
from copy import deepcopy
from pathlib import Path

import bimrails_gaeb as gaeb
import measurements
from award_pairs import locations
from awards import rows
from invoices import adapt
from lxml import etree as ET
from profiles import entries
from tender import DATE, PROGRAM, xml
from time_contract import snapshot

METHOD = "REB23003-2009"
OPEN = {"empty": ["phase.measurements", "phase.method"], "method": ["phase.method"]}


def embed(lv, takeoff):
    tree = xml(lv.read_bytes())
    original = xml(takeoff.read_bytes().replace(b"/DA31/", b"/DA86/"))
    tree.find(".//{*}BoQInfo").append(deepcopy(original.find(".//{*}QtyDetermInfo")))
    # The BVBS X31 and X86 XML IDs differ. The complete OZ includes the index.
    items = {measurements.key(item): item for item in tree.iter("{*}Item")}
    for item in original.iter("{*}Item"):
        items[measurements.key(item)].append(deepcopy(item.find("{*}QtyDeterm")))
    return ET.tostring(tree, encoding="utf-8")


def compare(data, result):
    source, target = map(xml, (data, result))
    assert target.findtext("{*}GAEBInfo/{*}Date") == DATE
    assert target.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    assert target.findtext("{*}QtyDeterm/{*}DP") == "31"
    transfer = ("OWN", "CTR", "QtyDetermInfo", "BoQBkdn")
    for key in transfer:
        assert [snapshot(n) for n in target.iter("{*}" + key)] == [
            snapshot(n) for n in source.iter("{*}" + key)
        ]
    original = {
        measurements.key(i): (i.get("ID"), snapshot(d))
        for i in source.iter("{*}Item")
        if (d := i.find("{*}QtyDeterm")) is not None
    }
    assert original == {
        measurements.key(i): (i.get("ID"), snapshot(i.find("{*}QtyDeterm")))
        for i in target.iter("{*}Item")
    }
    assert not target.xpath(
        "//*[local-name()='UP' or local-name()='IT' or local-name()='Totals' or local-name()='Description']"
    )


def assignment(line, kind=None, value=None):
    ns = f"{{{ET.QName(line).namespace}}}"
    node = ET.SubElement(line, ns + "CtlgAssign")
    ET.SubElement(node, ns + "CtlgID").text = "site"
    ET.SubElement(node, ns + "CtlgCode").text = "south"
    if kind is not None:
        ET.SubElement(node, ns + "Quantity", Type=kind).text = value
    return node


def changes(raw):
    for code, tag, replacement in (
        ("reference", "RefBoQName", "Different bill"),
        ("breakdown", "Length", "3"),
        ("position", "Item", "99"),
        ("method", "MethodDescription", "REB23003-1979"),
        ("quantity", "Qty", "28.966"),
        ("row", "QTakeoff", ""),
        ("missing", "Item", ""),
        ("assignment", "QDetermItem", ""),
        ("-", "Qty", "+028.965"),
    ):
        tree = xml(raw)
        node = tree.find(".//{*}" + tag)
        if code == "position":
            node.set("RNoPart", replacement)
        elif code == "missing":
            node.getparent().remove(node)
            node = tree.find(".//{*}BoQ")
        elif code == "row":
            value = node.get("Row")
            node.set("Row", value[:13] + "Changed  " + value[22:])
        elif code == "assignment":
            node = assignment(node)
        else:
            assert node.text != replacement
            node.text = replacement
        data = ET.tostring(tree, encoding="utf-8")
        yield data, code, locations(data, tree)[node]


def assigned(raw, kind, value):
    tree = xml(raw)
    node = assignment(tree.find(".//{*}QDetermItem"), kind, value)
    data = ET.tostring(tree, encoding="utf-8")
    return data, locations(data, tree)[node]


# GAEB 3.3/2021 §7.4.3, 3.3/2023 and 3.4 §7.5.3, tgCtlgAssignQuantity.
def catalogues(root, schemas):
    original = (root / "files/sortsys/sortsys.x31").read_bytes()
    for xsd, path, v, h, _, mode in rows(root / "embedded/cases.tsv"):
        if h != "86" or mode != "ok" or v == "3.2":
            continue
        source = root / f"extraction/{v}-assigned.X86"
        data, _ = assigned(Path(path).read_bytes(), "Pct", "25")
        source.write_bytes(data)
        yield source, Path(xsd), "source", data, "-", "-"
        target = schemas[v, "31", Path(xsd).stem.split("_")[-1]]
        yield source, target, "extract", None, "-", "-"
        for (version, phase, release), schema in schemas.items():
            if (version, phase) != (v, "31"):
                continue
            reply = adapt(original.replace(b"2023-01", release.encode()), schema, v)
            for kind, value, code in (
                ("Pct", "+025.000", "-"),
                ("Absolut", "25", "assignment"),
                ("Pct", "25.000001", "assignment"),
            ):
                body, point = assigned(reply, kind, value)
                yield source, schema, "compare", body, code, point


def probes(root, schemas):
    for xsd, path, v, h, _, mode in rows(root / "embedded/cases.tsv"):
        if mode != "ok":
            continue
        target = schemas[v, "31", Path(xsd).stem.split("_")[-1]]
        yield path, target, "extract", None, "-", "-"
        if (v, h) == ("3.3", "86"):
            original = (root / "files/sortsys/sortsys.x31").read_bytes()
            for data, code, point in changes(original):
                yield path, schemas[v, "31", "2023-01"], "compare", data, code, point
            tree = xml(Path(path).read_bytes())
            method = tree.find(".//{*}QtyDetermInfo")
            method.getparent().remove(method)
            source = root / "extraction/missing.X86"
            source.write_bytes(ET.tostring(tree, encoding="utf-8"))
            yield source, Path(xsd), "source", source.read_bytes(), "-", "-"
            for kind in ("method", "supplied"):
                yield source, target, kind, None, "-", "-"


def published(root, schemas):
    for source, answer, version, edition, release in (
        ("58", "57", "3.3", "2021-05", "2021-05"),
        ("77", "76", "3.2", "2013-10", "2013-10"),
        ("sortsys", "sortsys", "3.3", "2021-05", "2023-01"),
    ):
        base = next((root / "files" / source).glob("*.x86"))
        target = next((root / "files" / answer).glob("*.x31"))
        schema = schemas[version, "31", edition]
        yield (
            base,
            schemas[version, "31", release],
            "native",
            target.read_bytes(),
            "-",
            "-",
        )
        yield base, schema, "empty", None, "-", "-"
        if answer != "sortsys":
            lv = root / f"extraction/{source}.X86"
            body = embed(base, target)
            lv.write_bytes(body)
            yield lv, schemas[version, "86", edition], "source", body, "-", "-"
            yield lv, schema, "extract", None, "-", "-"
            yield lv, schema, "native", target.read_bytes(), "-", "-"


def issue(doc, kind):
    if kind == "supplied":
        return doc.prepare_measurements(DATE, PROGRAM, method=METHOD)
    return doc.derive("31", DATE, PROGRAM)


def reference(path, data):
    listed = measurements.listed(data)
    expected = {
        measurements.key(i): listed[measurements.key(i)]
        for i in xml(data).iter("{*}Item")
        if i.find("{*}QtyDeterm") is not None
    }
    assert len(expected) in {6, 20}
    oracle = measurements.references()["sortsys" if len(expected) == 6 else "55"]
    measurements.expectations(path.with_suffix(".expected"), expected, oracle)


def run(root, verdicts):
    out = root / "extraction"
    out.mkdir(exist_ok=True)
    schemas = {
        (v, h, x.stem.split("_")[-1]): x
        for x, v, h, _, _ in entries(root / "files")
        if h in {"31", "86"} and v != "3.1"
    }
    matrix = [
        *probes(root, schemas),
        *published(root, schemas),
        *catalogues(root, schemas),
    ]
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (source, xsd, kind, data, code, point) in enumerate(matrix):
            if data is None:
                doc = gaeb.Document(Path(source).read_bytes())
                data = issue(doc, kind).document.to_bytes()
            path = out / f"{i}.xml"
            path.write_bytes(data)
            if kind in {"extract", "supplied", "native"}:
                reference(path, data if kind == "native" else Path(source).read_bytes())
            print(xsd, source, path, kind, code, point, sep="\t", file=cases)
    probe = out / "oracle.tsv"
    with probe.open("w", encoding="utf-8") as stream:
        for xsd, _, path, kind, _, _ in rows(out / "cases.tsv"):
            phase = Path(xsd).stem.split("_")[3]
            family = "QtyDeterm" if phase == "31" else "Award"
            print(
                xsd,
                path,
                Path(xsd).stem.split("_")[-2],
                phase,
                family,
                kind,
                sep="\t",
                file=stream,
            )
    for result, case in zip(verdicts(root, probe), matrix, strict=True):
        assert (result == "valid") == (case[2] not in OPEN), (case[:3], result)


def check_derivation(doc, reply, kind):
    result = issue(doc, kind)
    assert sorted(d.code for d in result.open) == OPEN.get(kind, [])
    assert all(d.line and d.column for d in result.open)
    assert result.document.to_bytes() == reply.to_bytes()
    if kind == "extract":
        compare(doc.to_bytes(), reply.to_bytes())
        try:
            doc.prepare_measurements(DATE, PROGRAM, method="REB23003-1979")
        except ValueError as exc:
            assert "phase.method" in str(exc)
        else:
            raise AssertionError("method changed")


def values(doc, path):
    table = Path(path).with_suffix(".expected")
    expected = iter(table.read_text(encoding="utf-8").splitlines())
    for item in doc.measurements():
        measurements.verify(expected, item)
    assert next(expected, None) is None


def check_pair(doc, reply, code, point, path):
    issues = doc.check_measurements(reply)
    if code == "assignment":
        assert len(issues) == 1, (path, issues)
    if code == "-":
        assert not issues, (path, issues)
    else:
        assert any(
            d.code == "measurement." + code and f"{d.line}:{d.column}" == point
            for d in issues
        ), (path, code, point, issues)


def check(root):
    schemas = {}
    counts = Counter()
    for xsd, source, path, kind, code, point in rows(root / "extraction/cases.tsv"):
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        data = Path(source).read_bytes()
        raw = Path(path).read_bytes()
        doc, reply = gaeb.Document(data), gaeb.Document(raw)
        assert not reply.diagnostics
        assert bool(schemas[xsd].validate(reply)) == (kind in OPEN), path
        if kind in {"empty", "extract", "method", "supplied"}:
            check_derivation(doc, reply, kind)
        if kind in {"extract", "supplied", "native"}:
            values(reply, path)
        if kind not in {*OPEN, "source"}:
            check_pair(doc, reply, code, point, path)
        assert doc.to_bytes() == data and reply.to_bytes() == raw
        counts[kind] += 1
    assert counts["extract"] == 33 and counts["native"] == 5 and counts["compare"] == 18
