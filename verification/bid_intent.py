"""GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4 and X84 tgItem/NotOffered."""

from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from preparation import reference
from tender import DATE, PROGRAM, xml

ITEM = "position_1_0"
# SQLite SUM in integer cents over the ten other gaebboss-core amounts.
TOTAL = "35488.51"


def variants(template, version, lines):
    modes = ["missing", "zero"]
    if version != "3.1":
        modes.extend(["declined", "conflict"])
    for mode in modes:
        tree = xml(template)
        item = tree.find(f".//{{*}}Item[@ID='{ITEM}']")
        assert (item.findtext("{*}UP"), item.findtext("{*}IT")) == lines[ITEM]
        if mode in {"zero", "conflict"}:
            item.find("{*}UP").text = "0.000"
            item.find("{*}IT").text = "0.00"
        else:
            item[:] = []
        if mode in {"declined", "conflict"}:
            flag = ET.Element(f"{{{ET.QName(tree).namespace}}}NotOffered")
            flag.text = "Yes"
            item.insert(0, flag)
        for field in tree.findall(".//{*}Totals/{*}Total"):
            field.text = TOTAL
        raw = ET.tostring(tree, encoding="utf-8")
        code = {"missing": "offer-missing", "conflict": "not-offered"}.get(mode)
        expected = "-"
        if code and version != "3.1":
            expected = f"{code}@{locations(raw, tree)[item]}"
        yield mode, raw, expected


def run(root, verdicts):
    out = root / "bid_intent"
    out.mkdir(exist_ok=True)
    _, lines = reference(root)
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probes,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for _, xsd, path, version, *_ in rows(root / "preparation/cases.tsv"):
            key = Path(path).stem
            template = (root / f"preparation/{key}-1.X84").read_bytes()
            for mode, raw, site in variants(template, version, lines):
                reply = out / f"{key}-{mode}.X84"
                reply.write_bytes(raw)
                print(xsd, reply, version, "84", "Award", mode, sep="\t", file=probes)
                print(xsd, path, reply, mode, site, sep="\t", file=cases)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 20, answers


def rejected(request, item, code, **values):
    try:
        request.prepare_bid(DATE, PROGRAM, not_offered=[item], **values)
    except ValueError as exc:
        assert code in str(exc), exc
    else:
        raise AssertionError((item, code, values))


def conflicts(request, root, key):
    if request.version == "3.1":
        rejected(request, ITEM, "phase.input")
        return
    rejected(request, "unknown", "phase.id")
    for field in ("prices", "components", "quantities", "discounts", "markups"):
        zero = Decimal("0.000")
        value = [zero] if field == "components" else zero
        rejected(request, ITEM, "phase.input", **{field: {ITEM: value}})
    marked = (root / "markup" / f"{key}-marked.X83").read_bytes()
    item = xml(marked).find(".//{*}MarkupItem").get("ID")
    rejected(gaeb.Document(marked), item, "phase.input")


def compare(request, bid, declined):
    table = request.compare_bids([bid])
    assert len(table) == 11 and table[0].item == "1"
    first = table[0].offers[0]
    assert first.not_offered is declined
    assert first.unit_price == (None if declined else Decimal("0.000"))
    assert first.contribution == (None if declined else Decimal("0.00"))
    for categories in ([], table[0].categories):
        assert gaeb.bid_subtotal(table, 0, categories) == Decimal(TOTAL)


def diagnostics(request, bid, site, reply):
    for prefix, issues in (
        ("item", bid.check_rules()),
        ("bid", request.check_bid(bid)),
    ):
        expected = [] if site == "-" else [f"{prefix}.{site}"]
        assert [f"{d.code}@{d.line}:{d.column}" for d in issues] == expected, (
            reply,
            issues,
        )


def check(root):
    address, lines = reference(root)
    schemas = cache(gaeb.Schema)
    cases = list(rows(root / "bid_intent/cases.tsv"))
    assert len(cases) == 20
    for xsd, path, reply, mode, site in cases:
        original = Path(path).read_bytes()
        request = gaeb.Document(original)
        raw = Path(reply).read_bytes()
        bid = gaeb.Document(raw)
        assert not schemas(Path(xsd)).validate(bid), reply
        diagnostics(request, bid, site, reply)
        if mode == "missing":
            conflicts(request, root, Path(xsd).parent.name)
        elif mode in {"zero", "declined"}:
            compare(request, bid, mode == "declined")
            prices = {k: Decimal(up) for k, (up, _) in lines.items() if k != ITEM}
            if mode == "zero":
                prices[ITEM] = Decimal("0.000")
            result = request.prepare_bid(
                DATE,
                PROGRAM,
                bidder=gaeb.Bidder(*address),
                prices=prices,
                not_offered=[ITEM] if mode == "declined" else None,
            )
            assert not result.open and result.document.to_bytes() == raw, reply
        assert request.to_bytes() == original
