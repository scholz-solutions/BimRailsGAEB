"""GAEB 3.2–3.4 §5.2, X83Z / X84Z and the 2014-03-24 published example."""

from collections import Counter
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml

HEADER = {"time": "14:09:38", "program_name": "nextbau", "bid_date": "2013-08-26"}
ADDRESS = ("Muster-Bauunternehmen GmbH", "Schillerplatz 1", "99423", "Weimar")
FIELDS = {"BidUpDownPct": "percentages", "UP": "prices", "Markup": "markups"}
TAGS = {
    "Item": ("BidUpDownPct", "-2.100001"),
    "BoQCtgy": ("BidUpDownPct", "0.000000"),
    "MaterialItem": ("BidUpDownPct", "12.123456"),
    "HourItem": ("UP", "0.000"),
    "MarkupItemCTR": ("Markup", "7.001234"),
}


def published(root, schema):
    version, release = schema.stem.split("_")[-2:]
    phase = schema.stem.split("_")[3]
    path = next((root / "files/28").glob(f"*.X{phase}"))
    if version == "3.2":
        return path
    raw = path.read_bytes().replace(b'/3.2"', f'/{version}"'.encode())
    raw = raw.replace(b"<Version>3.2", f"<Version>{version}".encode())
    path = root / f"time-bid/{version}.X{phase}"
    path.write_bytes(raw.replace(b"2014-03", release.encode()))
    return path


def trade(root, source, version):
    tree = xml(source.read_bytes())
    for node in tree.iter("{*}BidUpDownReq"):
        parent = node.getparent()
        if name(parent) == "Item" or parent.get("RNoPart") >= "40":
            node.text = "No"
    changed = root / f"time-bid/{version}-trade.X83Z"
    changed.write_bytes(ET.tostring(tree, encoding="utf-8"))
    return changed


def sources(root, corpus):
    for xsd, path, v, phase, _, _, good in corpus:
        if phase != "83Z" or not good:
            continue
        target = xsd.with_name(xsd.name.replace("_83Z_", "_84Z_"))
        if path.name.endswith("-valid.xml"):
            source = published(root, xsd)
            if v != "3.2":
                yield xsd, target, source, "example"
            yield xsd, target, trade(root, source, v), "trade"
        yield xsd, target, path, "example" if path.suffix == ".X83Z" else "schema"


def rates(tree):
    return {
        node.getparent().get("ID"): (name(node), node.text)
        for node in tree.iter("*")
        if name(node) in FIELDS
    }


def terms(source, kind, example):
    result = {}
    for node in source.iter("*"):
        if name(node) not in TAGS or node.findtext("{*}BidUpDownReq") == "No":
            continue
        key = node.get("ID")
        value = TAGS[name(node)] if kind == "schema" else example[key]
        if kind == "trade" and name(node) == "BoQCtgy":
            value = ("BidUpDownPct", "-3.123456")
        result[key] = value
    return result


def structure(tree):
    for node in tree.iter("*"):
        if name(node) not in {
            *TAGS,
            "BoQ",
            "BoQBkdn",
            "BoQBody",
            "Itemlist",
            "MastAgrItems",
        }:
            continue
        if name(node) == "MastAgrItems" and all(
            name(c) == "MarkupItemOWN" for c in node
        ):
            continue
        if name(node) == "Item" and node.findtext("{*}BidUpDownReq") == "No":
            continue
        scope = tuple(p.get("ID") for p in node.iterancestors() if p.get("ID"))
        row = tuple((name(c), c.text) for c in node) if name(node) == "BoQBkdn" else ()
        yield scope, name(node), dict(node.attrib), row


def verify(source, result, values):
    tree = xml(result.to_bytes())
    assert result.phase == "84Z"
    assert list(structure(tree)) == list(structure(source))
    assert rates(tree) == values
    info = tree.find("{*}GAEBInfo")
    assert [
        info.findtext("{*}" + field)
        for field in ("Date", "Time", "ProgSystem", "ProgName")
    ] == [DATE, HEADER["time"], PROGRAM, HEADER["program_name"]]
    for field in ("Version", "VersDate"):
        assert info.findtext("{*}" + field) == source.findtext(
            "{*}GAEBInfo/{*}" + field
        )
    assert tree.findtext(".//{*}AwardNo") == source.findtext(".//{*}AwardNo")
    assert tree.findtext(".//{*}BidDate") == HEADER["bid_date"]
    assert tuple(c.text for c in tree.find(".//{*}CTR/{*}Address")) == ADDRESS


def inputs(values):
    data = {field: {} for field in FIELDS.values()}
    for key, (tag, amount) in values.items():
        data[FIELDS[tag]][key] = Decimal(amount)
    return dict(data, bidder=gaeb.Bidder(*ADDRESS), **HEADER)


def invalid(params):
    yield {"time": "24:00:01"}, "time"
    yield {"program_name": "a" * 61}, "program-name"
    yield {"bid_date": "2026-02-29"}, "bid-date"
    yield {"bidder": gaeb.Bidder("x" * 41, *ADDRESS[1:])}, "bidder"
    key = next(iter(params["percentages"]))
    for field, identifier, amount, code in (
        ("percentages", "unknown", "0", "id"),
        ("percentages", key, "0.0000001", "percent"),
        ("percentages", key, "1000.000001", "percent"),
        ("prices", next(iter(params["prices"])), "0.0001", "price"),
        ("markups", next(iter(params["markups"])), "0.0000001", "markup"),
        ("percentages", key, "1.00", "level"),
    ):
        yield {field: {**params[field], identifier: Decimal(amount)}}, code


def rejections(doc, values):
    params = inputs(values)
    for change, code in invalid(params):
        try:
            doc.prepare_time_bid(DATE, PROGRAM, **(params | change))
        except ValueError as exc:
            assert f"phase.{code}" in str(exc), exc
        else:
            raise AssertionError(code)


def prepare(doc, values, mode):
    if mode == "draft":
        result = doc.prepare_time_bid(DATE, PROGRAM)
        generic = doc.derive("84Z", DATE, PROGRAM)
        assert result.document.to_bytes() == generic.document.to_bytes()
        expected = Counter(
            ["phase.time", "phase.program-name", "phase.bidder", "phase.bid-date"]
        )
        tags = {
            "BidUpDownPct": "phase.percent",
            "UP": "phase.price",
            "Markup": "phase.markup",
        }
        expected.update(tags[tag] for tag, _ in values.values())
        draft = xml(result.document.to_bytes())
        assert not rates(draft)
        assert [name(n) for n in draft.find("{*}GAEBInfo")] == [
            "Version",
            "VersDate",
            "Date",
            "ProgSystem",
        ]
        assert draft.find(".//{*}BidDate") is None
        assert draft.find(".//{*}Address") is None
    else:
        supplied = values.copy()
        expected = Counter()
        if mode == "partial":
            del supplied[next(iter(values))]
            expected["phase.percent"] = 1
        result = doc.prepare_time_bid(DATE, PROGRAM, **inputs(supplied))
        verify(xml(doc.to_bytes()), result.document, supplied)
    assert Counter(d.code for d in result.open) == expected, result.open
    assert all(d.line and d.column for d in result.open)
    return result.document.to_bytes()


FAULTS = (
    ("award", "AwardNo", "text", "changed"),
    ("bill", "BoQ", "ID", "Other"),
    ("breakdown", "Length", "text", "3"),
    ("position", "BoQCtgy", "RNoPart", "11"),
    ("position", "Item", "RNoPart", "0001"),
    ("position", "HourItem", "ID", "Other"),
    ("position", "MaterialItem", "extra", "Other"),
    ("position", "Item", "delete", "BoQ"),
    ("percent", "BoQCtgy/{*}BidUpDownPct", "delete", "BoQCtgy"),
    ("level", "BoQCtgy/{*}BidUpDownPct", "text", "2.00"),
    ("price", "HourItem/{*}UP", "delete", "HourItem"),
    ("markup", "MarkupItemCTR/{*}Markup", "delete", "MarkupItemCTR"),
    ("percent", "MaterialItem/{*}BidUpDownPct", "delete", "MaterialItem"),
    ("price", "HourItem/{*}UP", "precision", "0.0001"),
    ("markup", "MarkupItemCTR/{*}Markup", "precision", "0.0000001"),
    ("percent", "MaterialItem/{*}BidUpDownPct", "precision", "0.0000001"),
)


def errors(raw, tree, code, nodes):
    points = locations(raw, tree)
    return [f"time.{code}@{points[node]}" for node in nodes]


def mutation(raw, code, path, what, value):
    tree = xml(raw)
    node = tree.find(".//{*}" + path)
    if what == "delete":
        node.getparent().remove(node)
        node = tree.find(".//{*}" + value)
    elif what == "extra":
        clone = ET.fromstring(ET.tostring(node))
        clone.set("RNoPart", "0030")
        clone.set("ID", value)
        node.getparent().append(clone)
        node = clone
    elif what in {"text", "precision"}:
        assert node.text != value
        node.text = value
    else:
        assert node.get(what) != value
        node.set(what, value)
    data = ET.tostring(tree, encoding="utf-8")
    nodes = [node]
    if path == "BoQCtgy":
        nodes.extend(node.iter("{*}Item"))
    elif path == "HourItem":
        nodes.append(tree.find(".//{*}BoQ"))
    elif code == "level":
        nodes = list(node.getparent().iter("{*}BidUpDownPct"))
    return data, errors(data, tree, code, nodes)


def probes(source, kind, values, original):
    doc = gaeb.Document(source.read_bytes())
    yield "draft", prepare(doc, values, "draft"), [], False
    yield "full", prepare(doc, values, "full"), [], True
    if kind == "trade":
        tree = xml(original)
        extra = tree.findall(".//{*}BoQCtgy/{*}BidUpDownPct")[3:]
        sites = errors(original, tree, "position", tree.iter("{*}Item"))
        sites.extend(errors(original, tree, "percent", extra))
        yield "unsolicited", original, sites, True
    if kind != "example":
        return
    raw = prepare(doc, values, "partial")
    tree = xml(raw)
    yield (
        "partial",
        raw,
        errors(raw, tree, "percent", [tree.find(".//{*}BoQCtgy")]),
        True,
    )
    yield "original", original, [], True
    for i, (code, path, what, value) in enumerate(FAULTS):
        data, sites = mutation(original, code, path, what, value)
        valid = what not in {"precision", "delete"} or value in {"BoQ", "BoQCtgy"}
        yield f"fault-{i}", data, sites, valid


def run(root, corpus, verdicts):
    out = root / "time-bid"
    out.mkdir(exist_ok=True)
    tests = []
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (schema, target, source, kind) in enumerate(sources(root, corpus)):
            version = schema.stem.split("_")[-2]
            tests.append((schema, source, version, "83Z", True))
            original = published(root, target).read_bytes()
            values = terms(xml(source.read_bytes()), kind, rates(xml(original)))
            table = out / f"{i}.tsv"
            with table.open("w", encoding="utf-8") as data:
                for key, (tag, amount) in values.items():
                    print(key, tag, amount, sep="\t", file=data)
            for mode, raw, sites, valid in probes(source, kind, values, original):
                path = out / f"{i}-{mode}.X84Z"
                path.write_bytes(raw)
                tests.append((target, path, version, "84Z", valid))
                print(
                    schema,
                    target,
                    source,
                    path,
                    table,
                    mode,
                    " ".join(sites),
                    valid,
                    sep="\t",
                    file=cases,
                )
    manifest = out / "probe.tsv"
    tests.sort()
    with manifest.open("w", encoding="utf-8") as stream:
        for xsd, path, version, phase, _ in tests:
            print(xsd, path, version, phase, "Award", "time-bid", sep="\t", file=stream)
    for probe, verdict in zip(tests, verdicts(root, manifest), strict=True):
        assert (verdict == "valid") == probe[-1], (probe, verdict)


def pair(doc, reply, sites, path):
    issues = doc.check_time_bid(reply)
    found = sorted(f"{d.code}@{d.line}:{d.column}" for d in issues)
    assert found == sorted(sites.split()), (path, sites, found)


def check(root):
    schemas = {}
    counts = Counter()
    for xsd, target, source, path, table, mode, sites, valid in rows(
        root / "time-bid/cases.tsv"
    ):
        for key in (xsd, target):
            if key not in schemas:
                schemas[key] = gaeb.Schema(Path(key))
        original, raw = Path(source).read_bytes(), Path(path).read_bytes()
        doc, reply = gaeb.Document(original), gaeb.Document(raw)
        assert not schemas[xsd].validate(doc)
        assert (not schemas[target].validate(reply)) == (valid == "True"), path
        if mode in {"draft", "partial", "full"}:
            values = {key: (tag, value) for key, tag, value in rows(Path(table))}
            assert prepare(doc, values, mode) == raw, path
            if mode == "partial":
                rejections(doc, values)
        if mode != "draft":
            pair(doc, reply, sites, path)
        assert doc.to_bytes() == original and reply.to_bytes() == raw
        counts[mode] += 1
    assert counts["original"] == counts["partial"] == 3
    assert counts["full"] == counts["draft"] >= 50
