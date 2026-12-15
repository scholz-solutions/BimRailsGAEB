"""XSD 1.0 Part 2 §§3.3.13, 3.3.25, GAEB MarkLbl/tgInteger and SubDNo/tgPositiveInteger.
GAEB 3.1 §§2.7.4.2, 4.3 and 3.2–3.4 §§3.3, 4.4.2, 4.6.15/16.
"""

from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import decisions, rows
from bvbs_offer import positions
from lxml import etree as ET
from renumber import upgrade
from tender import DATE, PROGRAM, xml

PRICES = ("1250.000", "1000.000")
TEXTS = ("55", "56")


def fields(tree):
    items = positions(tree)
    gaps = items["002", "002", "0020", None].findall(
        ".//{*}TextComplement[@Kind='Bidder']"
    )
    return gaps, items["002", "003", "0010", None]


def prepare(source, reply, order):
    requests, lead = fields(source)
    bids, item = fields(reply)
    confirmed, awarded = fields(order)
    for ask, bid, got, key, text in zip(
        requests, bids, confirmed, ("+060", "061"), TEXTS, strict=True
    ):
        assert (
            ask.get("MarkLbl")
            == bid.get("MarkLbl")
            == got.get("MarkLbl")
            == str(int(key))
        )
        ask.set("Empty", "Yes")
        bid.set("MarkLbl", key)
        for node in (bid, got):
            node.find("{*}ComplBody/{*}span").text = text
    ns = f"{{{ET.QName(reply).namespace}}}"
    assert item.find("{*}SubDescr") is None
    for ask, got, price in zip(
        lead.findall("{*}SubDescr"), awarded.findall("{*}SubDescr"), PRICES, strict=True
    ):
        for part in (ask, got):
            ET.SubElement(part, f"{{{ET.QName(part).namespace}}}UPSpec").text = "Yes"
        number = ask.findtext("{*}SubDNo")
        bid = ET.SubElement(item, ns + "SubDescr")
        ET.SubElement(bid, ns + "SubDNo").text = (
            number.zfill(2) if len(number) == 1 else str(int(number))
        )
        for part in (bid, got):
            ET.SubElement(part, f"{{{ET.QName(part).namespace}}}UP").text = price


def templates(root):
    awards = {
        k: (Path(p), Path(b), z, owner)
        for k, p, b, z, owner, _ in rows(root / "awards/cases.tsv")
    }
    for x, y, path, v, *_ in rows(root / "preparation/cases.tsv"):
        key = Path(path).stem
        if key == "sortsys":
            continue
        name = "bvbs" + {"3.1": "91", "3.2": "71"}.get(v, "52") + "-0"
        p, b, _, owner = awards[name]
        h, k, z, _ = awards[key]
        source = xml(upgrade(p, h))
        bid = xml(upgrade(b, k))
        base = root / "awards"
        order = xml(upgrade(base / f"{name}-1.X86", base / f"{key}-1.X86"))
        prepare(source, bid, order)
        yield key, v, name, owner, ((x, source), (y, bid), (z, order))


def variants(order):
    gaps, lead = fields(order)
    for n, key in zip(gaps, ("+060", "061"), strict=True):
        n.set("MarkLbl", key)
    for number in lead.findall("{*}SubDescr/{*}SubDNo"):
        number.text = (
            number.text.zfill(2) if len(number.text) == 1 else str(int(number.text))
        )
    yield "equivalent", None, None
    tested = gaps[0].find("{*}ComplBody/{*}span")
    tested.text = "54"
    yield "text", "award.complement", gaps[0]
    tested.text = TEXTS[0]
    price = lead.find("{*}SubDescr/{*}UP")
    price.text = "1250.010"
    yield "price", "award.price", price


def derive(request, bid, name):
    assert not request.check_bid(bid)
    args = decisions(xml(request.to_bytes()), name)
    done = request.award_bid(bid, DATE, PROGRAM, **args)
    assert not done.open, done.open
    return done.document.to_bytes()


def identifiers(raw):
    gaps, lead = fields(xml(raw))
    return (
        [n.get("MarkLbl") for n in gaps],
        [n.text for n in lead.findall("{*}SubDescr/{*}SubDNo")],
    )


def carried(raw):
    gaps, lead = fields(xml(raw))
    assert [
        (int(n.get("MarkLbl")), n.get("Empty"), n.findtext("{*}ComplBody/{*}span"))
        for n in gaps
    ] == [(60, None, "55"), (61, None, "56")]
    assert [
        (int(n.findtext("{*}SubDNo")), n.findtext("{*}UP"))
        for n in lead.findall("{*}SubDescr")
    ] == [(1, "1250.000"), (2, "1000.000")]


def write(out, probe, edition, docs):
    key, v, name = edition
    for (schema, tree), phase in zip(docs, (83, 84, 86), strict=True):
        path = out / f"{key}.X{phase}"
        path.write_bytes(ET.tostring(tree, encoding="utf-8"))
        print(schema, path, v, phase, "Award", "contract", sep="\t", file=probe)
    request, bid = [
        gaeb.Document((out / f"{key}.X{phase}").read_bytes()) for phase in (83, 84)
    ]
    raw = derive(request, bid, name)
    path = out / f"{key}-derived.X86"
    path.write_bytes(raw)
    schema, order = docs[-1]
    print(schema, path, v, 86, "Award", "contract", sep="\t", file=probe)
    points = []
    for mode, code, field in variants(order):
        path = out / f"{key}-{mode}.X86"
        raw = ET.tostring(order, encoding="utf-8")
        path.write_bytes(raw)
        print(schema, path, v, 86, "Award", "contract", sep="\t", file=probe)
        if code:
            points.append(f"{code}@{locations(raw, order)[field]}")
    return points


def run(root, verdicts):
    out = root / "complement_keys"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for key, v, name, owner, docs in templates(root):
            points = write(out, probe, (key, v, name), docs)
            print(
                key, name, owner, *(x for x, _ in docs), *points, sep="\t", file=cases
            )
    for row, status in zip(rows(manifest), verdicts(root, manifest), strict=True):
        assert status == "valid", (row, status)


def check(root):
    out = root / "complement_keys"
    cases = list(rows(out / "cases.tsv"))
    assert len(cases) == 5
    for key, name, _, x, y, z, text, price in cases:
        raw = [(out / f"{key}.X{ph}").read_bytes() for ph in (83, 84)]
        request, bid = map(gaeb.Document, raw)
        assert not gaeb.Schema(Path(x)).validate(request)
        assert not gaeb.Schema(Path(y)).validate(bid)
        schema = gaeb.Schema(Path(z))
        result = derive(request, bid, name)
        assert identifiers(result) == identifiers(raw[0])
        assert result == (out / f"{key}-derived.X86").read_bytes()
        for suffix, expected in (
            ("", []),
            ("-equivalent", []),
            ("-derived", []),
            ("-text", [text]),
            ("-price", [price]),
        ):
            data = (out / f"{key}{suffix}.X86").read_bytes()
            order = gaeb.Document(data)
            assert not schema.validate(order)
            if not expected:
                carried(data)
            issues = request.check_award(bid, order)
            assert [f"{i.code}@{i.line}:{i.column}" for i in issues] == expected, (
                key,
                suffix,
                issues,
            )
        assert [request.to_bytes(), bid.to_bytes()] == raw
