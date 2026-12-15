"""BVBS Texterstellung 3.3, 11.06.2021, §§1.1–1.11, 2.1–2.11, 2.13."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from renumber import oz
from tender import DATE, KEY, name, xml
from tree_edits import fragments


def content(node):
    # The parallel BVBS X82 uses different IDs. Compare all text, markup and OZ.
    omit = {"GAEBInfo", "DP", "BoQID", "UP", "IT", "Totals"}
    return (
        name(node),
        {k: v for k, v in node.attrib.items() if k != "ID"},
        node.text,
        node.tail,
        [content(c) for c in node if name(c) not in omit],
    )


def text(node, tag):
    return " ".join(node.find(".//{*}" + tag).itertext()).strip()


def positions(doc):
    return {oz(n): n for n in doc.iter("{*}Item")}


def examples(doc):
    assert text(doc, "DetailAddText").startswith("Vorbemerkung")
    notes = [" ".join(n.itertext()) for n in doc.iter("{*}Remark")]
    assert len(notes) == 6 and "Nachfolgende Putzarbeiten" in notes[3]
    assert notes[-1].endswith("Textersteller beendet.")
    assert len(doc.findall(".//{*}BoQCtgy")) == 10
    assert [tuple(n.itertext()) for n in doc.iter("{*}BoQBkdn")] == [
        ("BoQLevel", "2", "Yes"),
        ("BoQLevel", "2", "Yes"),
        ("Item", "4", "Yes"),
    ]
    items = positions(doc)
    assert text(items["01.02.0030"], "OutlineText").startswith("Oberboden abtragen")
    assert items["01.02.0030"].findtext("{*}Qty") == "12345678.012"
    assert text(items["01.04.0010"], "OutlineText").startswith("Schalung Deckenplatte")
    # Both BVBS files use 0030 instead of the PDF's 0040. Section 1 allows this.
    plaster = items["02.01.0030"]
    assert text(plaster, "OutlineText") == "Hohlliegenden Putz abschlagen,"
    assert text(plaster, "DetailTxt").startswith("mit Putz MG PI c beiarbeiten.")
    assert max(items) == "99.99.9999"
    assert text(items["99.99.9999"], "OutlineText") == "Helferstunden"
    complements(items["02.02.0010"])
    special(items)


def complements(item):
    assert text(item, "ComplTSB") == "Yes"
    assert [
        (
            c.get("MarkLbl"),
            c.get("Kind"),
            text(c, "ComplCaption"),
            text(c, "ComplBody"),
            text(c, "ComplTail"),
        )
        for c in item.findall(".//{*}DetailTxt/{*}TextComplement")
    ] == [
        ("60", "Bidder", "Breite von", "...........", "cm."),
        ("61", "Bidder", "Höhe von", "...........", "cm."),
    ]


def special(items):
    lines = items["01.03.0010"].findall(".//{*}DetailTxt/{*}Text/{*}span")
    # The published list repeats >=, while the single-line variant uses <= and >=.
    assert (
        " ".join(n.text.split()[0] for n in lines[-13:])
        == ": = ( ) ; + - * % < > >= >="
    )
    assert ": = ( ) ; + - * % < > <= >=" in text(items["01.03.0020"], "DetailTxt")


def prices(doc):
    return {oz(n): Decimal(n.findtext("{*}UP")) for n in doc.iter("{*}Item")}


def inputs(source, reference):
    original, parallel = xml(source.read_bytes()), xml(reference.read_bytes())
    assert content(original) == content(parallel)
    amounts = prices(parallel)
    rates = {n.attrib["ID"]: amounts[key] for key, n in positions(original).items()}
    assert len(rates) == len(amounts) == 18
    return rates


def reissued(raw, doc, program):
    expected = xml(raw)
    info = expected.find("{*}GAEBInfo")
    info.find("{*}Date").text = DATE
    info.find("{*}ProgSystem").text = program
    for field in list(info):
        if name(field) not in {"Version", "VersDate", "Date", "ProgSystem"}:
            info.remove(field)
    actual = xml(doc.to_bytes())
    assert ET.tostring(actual.getroottree(), method="c14n") == ET.tostring(
        expected.getroottree(), method="c14n"
    )


def exports(source, rates, schema):
    raw = source.read_bytes()
    doc = gaeb.Document(raw)
    editor = doc.editor()
    parts = fragments(raw)
    assert len(parts) == 28
    for key, part in parts.items():
        assert editor.element(key).to_bytes() == part
    program = f"bimrails-gaeb {gaeb.version()}"
    issued = doc.reissue(schema, DATE, program)
    reissued(raw, issued, program)
    estimate = issued.prepare_estimate(DATE, program, prices=rates)
    invitation = estimate.document.derive("83", DATE, program, boq_id=KEY)
    assert not estimate.open and not invitation.open
    assert doc.to_bytes() == raw
    return issued, estimate.document, invitation.document


def issuer_cases(root, source, schema, verdicts):
    # X81 tgGAEBInfo allows optional converter metadata, including a certificate.
    out = root / "bvbs-text"
    raw = source.read_bytes()
    start, end = raw.index(b"<ProgSystem>"), raw.index(b"</GAEBInfo>")
    extra = b"<Certific>Available</Certific>"
    variants = [
        raw[:end] + extra + raw[end:],
        raw[:start] + raw[end:],
        raw[:start] + b"<ProgSystem><![CDATA[old]]></ProgSystem>" + raw[end:],
    ]
    table = out / "issuer.tsv"
    with table.open("w", encoding="utf-8") as file:
        for i, data in enumerate(variants):
            path = out / f"issuer-{i}.X81"
            path.write_bytes(data)
            print(schema, path, "3.3", "81", "Award", "valid", sep="\t", file=file)
    assert verdicts(root, table) == ["valid"] * len(variants)


def check_issuers(root, schema, expected):
    for i in range(3):
        data = (root / f"bvbs-text/issuer-{i}.X81").read_bytes()
        doc = gaeb.Document(data)
        assert not schema.validate(doc)
        result = doc.reissue(schema, DATE, f"bimrails-gaeb {gaeb.version()}")
        assert not schema.validate(result)
        assert ET.tostring(xml(result.to_bytes()), method="c14n") == ET.tostring(
            xml(expected.to_bytes()), method="c14n"
        )
        assert doc.to_bytes() == data


def run(root, rows, verdicts):
    out = root / "bvbs-text"
    out.mkdir(exist_ok=True)
    files = {p.parent.name: p for _, p, *_, kind, _ in rows if kind == "foreign"}
    source, reference = files["62"], files["63"]
    schemas = {
        h: x for x, _, v, h, _, kind, _ in rows if v == "3.3" and kind == "valid"
    }
    issuer_cases(root, source, schemas["81"], verdicts)
    rates = inputs(source, reference)
    raw = source.read_bytes()
    with (out / "inputs.tsv").open("w", encoding="utf-8") as stream:
        for key, part in fragments(raw).items():
            start = raw.index(part)
            row = key, start, start + len(part), rates.get(key, "-")
            print(*row, sep="\t", file=stream)
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as probe:
        docs = exports(source, rates, gaeb.Schema(schemas["81"]))
        for phase, doc in zip(("81", "82", "83"), docs, strict=True):
            path = out / f"BVBS.X{phase}"
            path.write_bytes(doc.to_bytes())
            row = schemas[phase], path, "3.3", phase, source, reference
            print(*row, sep="\t", file=probe)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 3, answers


def check(root):
    lines = (root / "bvbs-text/probe.tsv").read_text(encoding="utf-8").splitlines()
    rows = [line.split("\t") for line in lines]
    source, reference = map(Path, rows[0][4:])
    original = xml(source.read_bytes())
    schema = gaeb.Schema(Path(rows[0][0]))
    docs = exports(source, inputs(source, reference), schema)
    check_issuers(root, schema, docs[0])
    for (xsd, path, version, phase, *_), doc in zip(rows, docs, strict=True):
        assert (doc.version, doc.phase) == (version, phase)
        assert not doc.diagnostics and not doc.check_rules()
        assert not gaeb.Schema(Path(xsd)).validate(doc)
        assert doc.to_bytes() == Path(path).read_bytes()
        result = xml(doc.to_bytes())
        examples(result)
        assert content(result) == content(original)
        if phase == "82":
            assert prices(result) == prices(xml(reference.read_bytes()))
        info = result.find("{*}GAEBInfo")
        assert info.findtext("{*}Version") == "3.3"
        assert info.findtext("{*}VersDate") == "2021-05"
        assert info.findtext("{*}Date") == DATE
        assert info.findtext("{*}ProgSystem") == f"bimrails-gaeb {gaeb.version()}"
    print(source.name, "via Document and Document::read, X81/X82/X83 checked")
