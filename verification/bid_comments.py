"""GAEB 3.1 §2.8.2.10, 3.2 §4.6.12, 3.3/3.4 §4.6.13 and tgItem/BidComm."""

from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from awards import rows
from lxml import etree as ET
from preparation import reference
from tender import DATE, PROGRAM, name, xml

COMMENTS = {
    "position_1_0": ["Entwässerung < 5 % & größer", "Öffnung\nMaß prüfen"],
    "position_1_10": ["Tür > 2 m, \"Süd\" & 'West'\r\nStückpreis"],
}


def invitation(source, flag):
    tree = xml(source.read_bytes())
    ns = ET.QName(tree).namespace
    project = ET.Element(f"{{{ns}}}PrjInfo")
    values = [
        ("NamePrj", "Sortsys"),
        ("Cur", "EUR"),
        ("BidCommPerm", flag),
        ("AlterBidPerm", "Yes"),
    ]
    for key, value in values:
        if value is not None:
            ET.SubElement(project, f"{{{ns}}}{key}").text = value
    tree.insert(1, project)
    return ET.tostring(tree, encoding="utf-8")


def offer(doc, phase, args, comments):
    data = {}
    if args:
        address, lines = args
        data = {
            "bidder": gaeb.Bidder(*address),
            "prices": {key: Decimal(up) for key, (up, _) in lines.items()},
        }
    if phase == "84":
        return doc.prepare_bid(DATE, PROGRAM, comments=comments, **data)
    return doc.prepare_alternative(
        DATE,
        PROGRAM,
        comments=comments,
        permitted=True,
        statuses=dict.fromkeys(data.get("prices", {}), "Modified"),
        **data,
    )


def content(raw, template):
    tree = xml(raw)
    found = {}
    for entry in tree.findall(".//{*}BidComm"):
        item = entry.getparent()
        assert name(item) == "Item" and len(entry) == 1
        span = entry[0]
        assert name(span) == "span" and not len(span)
        found.setdefault(item.get("ID"), []).append(span.text)
        item.remove(entry)
    assert found == COMMENTS, found
    project = tree.find("{*}PrjInfo")
    assert project.findtext("{*}NamePrj") == "Sortsys"
    tree.remove(project)
    assert ET.tostring(tree, method="c14n2") == ET.tostring(
        xml(template.read_bytes()), method="c14n2"
    ), template


def cases(root, out):
    args = reference(root)
    alternatives = {
        source: (schema, Path(path))
        for schema, path, _, source, _, mode, _ in rows(root / "alternatives/cases.tsv")
        if mode == "full"
    }
    for x, y, source, version, *_ in rows(root / "preparation/cases.tsv"):
        key = Path(source).stem
        if key == "sortsys":
            continue
        for flag in (None, "No", "Yes"):
            left = out / f"{key}-{flag}.X83"
            left.write_bytes(invitation(Path(source), flag))
            yield x, left, version, "83", flag or "absent", "-", "-"
        left = out / f"{key}-Yes.X83"
        z, alternative = alternatives[source]
        for phase, schema, template in (
            ("84", y, root / "preparation" / f"{key}-1.X84"),
            ("85", z, alternative),
        ):
            doc = gaeb.Document(left.read_bytes())
            result = offer(doc, phase, args, COMMENTS)
            assert not result.open and doc.to_bytes() == left.read_bytes()
            raw = result.document.to_bytes()
            content(raw, template)
            target = out / f"{key}.X{phase}"
            target.write_bytes(raw)
            yield schema, target, version, phase, "reply", left, template
    for key, version, schema, *_ in rows(root / "markup/cases.tsv"):
        if key == "12-listed":
            file = root / "markup/12-listed.X83"
            tree = xml(file.read_bytes())
            assert tree.findtext("{*}PrjInfo/{*}BidCommPerm") == "Yes"
            yield (
                schema,
                file,
                version,
                "83",
                "markup",
                "-",
                tree.find(".//{*}MarkupItem").attrib["ID"],
            )


def run(root, verdicts):
    out = root / "bid_comments"
    out.mkdir(exist_ok=True)
    records = list(cases(root, out))
    assert len(records) == 26
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probes,
        (out / "cases.tsv").open("w", encoding="utf-8") as stream,
    ):
        for record in records:
            print(*record[:4], "Award", "comments", sep="\t", file=probes)
            print(*record, sep="\t", file=stream)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * len(records), [a for a in answers if a != "valid"][:3]


def reject(doc, args, mode, key):
    denied = [("phase.comment",)]
    tests = [COMMENTS]
    if mode == "Yes":
        tests = [{"unknown": ["Text"]}, {"position_1_0": ["A\x01B"]}]
        denied.append(("xml.syntax", "xml.encoding", "phase.comment"))
    elif mode == "markup":
        args, tests = None, [{key: ["Text"]}]
    for phase in ("84", "85"):
        for values, expected in zip(tests, denied, strict=True):
            try:
                offer(doc, phase, args, values)
            except ValueError as exc:
                assert any(code in str(exc) for code in expected), exc
            else:
                raise AssertionError((phase, mode, values))


def check(root):
    args = reference(root)
    schemas = cache(gaeb.Schema)
    records = list(rows(root / "bid_comments/cases.tsv"))
    assert len(records) == 26
    for schema, file, version, phase, mode, source, template in records:
        raw = Path(file).read_bytes()
        doc = gaeb.Document(raw)
        assert not schemas(Path(schema)).validate(doc), file
        assert (doc.version, doc.phase) == (version, phase)
        if mode == "reply":
            base = Path(source).read_bytes()
            request = gaeb.Document(base)
            result = offer(request, phase, args, COMMENTS)
            assert not result.open and result.document.to_bytes() == raw, file
            assert request.to_bytes() == base
            pair = request.check_bid if phase == "84" else request.check_alternative
            assert not pair(result.document), file
            content(raw, Path(template))
        else:
            reject(doc, args, mode, template)
        assert doc.to_bytes() == raw
