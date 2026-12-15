"""GAEB 3.1 §4.3, Regeln für DA84 pp. 1–4 and 3.2–3.4 §§3.3, 4.6.1."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from foreign import entry
from lxml import etree as ET
from profiles import entries
from tender import DATE, KEY, PROGRAM, xml

ADDRESS = ("Name1", "Street", "PCode", "City")
TOTALS = (".//{*}BoQCtgy", ".//{*}BoQInfo")


def reference(root):
    ref = xml((root / "files/sortsys/sortsys.x84").read_bytes())
    amounts = (root / "ava/reconcile-00.tsv").read_text(encoding="utf-8").splitlines()
    lines = {}
    for item, row in zip(ref.findall(".//{*}Item"), amounts, strict=True):
        cat, part, index, left, right, _ = row.split("\t")
        assert (cat, part, index) == ("01", item.get("RNoPart"), "")
        assert left == right == item.findtext("{*}IT")
        lines[item.get("ID")] = (item.findtext("{*}UP"), left)
    assert len(lines) == 11
    for scope in TOTALS:
        assert ref.findtext(scope + "/{*}Totals/{*}Total") == "48626.73"
    address = tuple(ref.findtext(".//{*}CTR/{*}Address/{*}" + k) for k in ADDRESS)
    return address, lines


def adapt(original, header, v):
    doc = xml(original.read_bytes())
    sample = xml(header.read_bytes())
    ns = ET.QName(sample).namespace
    for k in ("Version", "VersDate"):
        path = "{*}GAEBInfo/{*}" + k
        doc.find(path).text = sample.findtext(path)
    if v != "3.1":
        info = doc.find("{*}Award/{*}AwardInfo")
        key = ET.Element("BoQID")
        key.text = KEY
        info.insert(0, key)
    if v == "3.2":
        doc.find(".//{*}BoQCtgy").set("RNoPart", "1")
    old_ns = ET.QName(doc).namespace.encode()
    return ET.tostring(doc).replace(old_ns, ns.encode(), 1)


def requests(root, rows, out):
    catalog = list(entries(root / "files"))
    original = root / "files/sortsys/sortsys.x83"
    for x, p, v, phase, _, kind, good in rows:
        if phase != "83" or (kind != "valid" and p != original):
            continue
        assert good
        old = "42" if x.parent.name == "39" else None
        target, _ = entry(catalog, old, v, "84")
        if p != original:
            source = out / f"{x.parent.name}.X83"
            source.write_bytes(adapt(original, p, v))
            p = source
        yield x, target, p, v


def prepare(path, version, address, lines):
    raw = path.read_bytes()
    doc = gaeb.Document(raw)
    src = xml(raw)
    assert not doc.diagnostics and (doc.version, doc.phase) == (version, "83")
    bidder = gaeb.Bidder(*address)
    prices = {key: Decimal(up) for key, (up, _) in lines.items()}
    missing = min(prices)
    partial = {key: value for key, value in prices.items() if key != missing}
    answers = []
    for person, rates, code in (
        (bidder, prices, None),
        (None, prices, "phase.bidder"),
        (bidder, partial, "phase.price"),
    ):
        bid = doc.prepare_bid(DATE, PROGRAM, bidder=person, prices=rates)
        assert [d.code for d in bid.open] == ([code] if code else []), (path, bid.open)
        answers.append(bid.document)
    result, no_bidder, no_price = answers
    assert not result.diagnostics and (result.version, result.phase) == (version, "84")
    assert not doc.check_bid(result), path
    again = doc.prepare_bid(DATE, PROGRAM, bidder=bidder, prices=prices)
    assert not again.open and again.document.to_bytes() == result.to_bytes()
    assert doc.to_bytes() == raw
    assert not xml(no_bidder.to_bytes()).findtext(".//{*}CTR/{*}Address/{*}Name1")
    assert not xml(no_price.to_bytes()).findtext(
        f".//{{*}}Item[@ID='{missing}']/{{*}}UP"
    )
    target = xml(result.to_bytes())
    assert target.findtext("{*}GAEBInfo/{*}Date") == DATE
    assert target.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    for field in ("GAEBInfo/{*}VersDate", "Award/{*}AwardInfo/{*}BoQID"):
        assert target.findtext("{*}" + field) == src.findtext("{*}" + field)
    for k, value in zip(ADDRESS, address, strict=True):
        assert target.findtext(".//{*}CTR/{*}Address/{*}" + k) == value
    assert target.find(".//{*}Item/{*}Qty") is None
    assert len(target.findall(".//{*}Item")) == len(lines)
    for key, (up, it) in lines.items():
        item = target.find(f".//{{*}}Item[@ID='{key}']")
        assert item.findtext("{*}UP") == up
        assert Decimal(item.findtext("{*}IT")) == Decimal(it)
    for scope in TOTALS:
        assert Decimal(target.findtext(scope + "/{*}Totals/{*}Total")) == Decimal(
            "48626.73"
        )
    return doc, *answers


def run(root, rows, verdicts):
    out = root / "preparation"
    out.mkdir(exist_ok=True)
    address, lines = reference(root)
    with (out / "data.tsv").open("w", encoding="utf-8") as stream:
        print(*address, sep="\t", file=stream)
        for key, (up, it) in lines.items():
            print(key, up, it, sep="\t", file=stream)
    cases = list(requests(root, rows, out))
    assert len(cases) == 6
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for x, y, p, v in cases:
            for i, doc in enumerate(prepare(p, v, address, lines)):
                dst = p if not i else out / f"{p.stem}-{i}.X84"
                if i:
                    dst.write_bytes(doc.to_bytes())
                record = (y if i else x, dst, v, doc.phase, "Award", "bid")
                print(*record, sep="\t", file=stream)
    answers = verdicts(root, manifest)
    assert len(answers) == 4 * len(cases)
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for i, case in enumerate(cases):
            valid = [v == "valid" for v in answers[4 * i : 4 * i + 4]]
            assert all(valid[:2]), (case, answers[4 * i : 4 * i + 2])
            print(*case, *valid[2:], sep="\t", file=stream)
    print(
        len(cases), "Sortsys X83 to X84 pairs checked with System.Xml and gaebboss-core"
    )


def check(root):
    out = root / "preparation"
    address, lines = reference(root)
    cases = (out / "cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 6
    for row in cases:
        x, y, path, v, bidder, price = row.split("\t")
        p = Path(path)
        original, *answers = prepare(p, v, address, lines)
        assert not gaeb.Schema(Path(x)).validate(original), p
        schema = gaeb.Schema(Path(y))
        for i, (doc, expected) in enumerate(
            zip(answers, ("True", bidder, price), strict=True), 1
        ):
            assert doc.to_bytes() == (out / f"{p.stem}-{i}.X84").read_bytes()
            assert (not schema.validate(doc)) == (expected == "True"), p
