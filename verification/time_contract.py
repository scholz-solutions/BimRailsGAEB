"""GAEB 3.2–3.4 §§5.1–5.3, X86, X86ZR and X86ZE, Beispiel 01 of 2014-03-24."""

from collections import Counter
from copy import deepcopy
from decimal import Decimal
from itertools import chain
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from bids import category
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml
from time_bid import ADDRESS, published

FRAME = {"time": "14:16:40", "program_name": "nextbau", "agreement_date": "2013-09-01"}
ORDER = {
    "time": "14:22:39",
    "program_name": "nextbau",
    "contract_number": "2013-02-Z",
    "contract_date": "2013-08-31",
    "bill_date": "2013-08-30",
    "start": "2013-09-01",
    "end": "2014-09-01",
}
FRAME_OPEN = ("time", "program-name", "agreement-date")
ORDER_OPEN = (
    "time",
    "program-name",
    "contract",
    "contract",
    "bill-date",
    "site",
    "selection",
)
TYPES = {"Item", "MaterialItem", "HourItem", "MarkupItemCTR", "MarkupItemOWN"}


def result(issued, missing):
    assert Counter(d.code for d in issued.open) == Counter(
        f"phase.{key}" for key in missing
    ), issued.open
    assert all(d.line and d.column for d in issued.open)
    return issued.document.to_bytes()


def snapshot(node):
    return (
        name(node),
        dict(node.attrib),
        (node.text or "").strip(),
        [(snapshot(c), (c.tail or "").strip()) for c in node if isinstance(c.tag, str)],
    )


def supplied(raw):
    award = xml(raw).find("{*}Award")
    fields = {}
    for node in list(award.iter("*"))[1:]:
        key = name(node)
        parent = node.getparent()
        if (
            key in {"BidUpDownPct", "BidDate", "CTR"}
            or (key == "Markup" and name(parent) == "MarkupItemCTR")
            or (key == "UP" and name(parent) == "HourItem")
        ):
            fields[key, parent.get("ID")] = snapshot(node)
            parent.remove(node)
        elif key in {"DP", "BidUpDownReq", "MastAgrDate"} or (
            name(parent) == "AwardInfo"
            and key in {"OpenDate", "OpenTime", "EvalEnd", "SubmLoc", "CtlgAssign"}
        ):
            parent.remove(node)
    return snapshot(award), fields


def header(raw, options):
    info = xml(raw).find("{*}GAEBInfo")
    assert info.findtext("{*}Date") == DATE
    assert info.findtext("{*}ProgSystem") == PROGRAM
    assert info.findtext("{*}Time") == options.get("time")
    assert info.findtext("{*}ProgName") == options.get("program_name")


def frame(request, offer, draft):
    options = {} if draft else FRAME
    raw = result(
        request.award_time_bid(offer, DATE, PROGRAM, **options),
        FRAME_OPEN if draft else (),
    )
    header(raw, options)
    owner, bid = supplied(raw)
    assert owner == supplied(request.to_bytes())[0]
    assert bid == supplied(offer.to_bytes())[1]
    tree = xml(raw)
    assert tree.findtext(".//{*}MastAgrDate") == options.get("agreement_date")
    return raw


def unassigned(request):
    # X86ZR requires CTR, BidDate and one bid value per hour, material or CTR markup.
    source = xml(request.to_bytes())
    count = 2 + sum(
        name(n) in {"HourItem", "MaterialItem", "MarkupItemCTR"} for n in items(source)
    )
    raw = result(
        request.derive("86ZR", DATE, PROGRAM),
        (*FRAME_OPEN, "bid", *(["required"] * count)),
    )
    assert supplied(raw) == (supplied(request.to_bytes())[0], {})
    return raw


def items(tree):
    return [n for n in tree.iter("*") if name(n) in TYPES]


def selection(agreement, example):
    # WICNo is the framework OZ. The published 0130 and 0140 both use 70.0010.
    by_code = {".".join([*category(n), n.get("RNoPart")]): n for n in items(agreement)}
    selected = []
    for node in items(example):
        wic = node.findtext("{*}Description/{*}WICNo")
        original = by_code[wic]
        assert name(node) == name(original)
        source = original.get("ID")
        target = node.get("ID")
        refs = " ".join(n.attrib["IDRef"] for n in node.findall("{*}RefItem"))
        selected.append(
            (
                source,
                target if target != source else "",
                node.findtext("{*}Qty", ""),
                node.findtext("{*}PredIT", ""),
                refs,
                wic,
                name(node),
            )
        )
    assert len(selected) == 15 and len({row[0] for row in selected}) == 14
    return selected


def orders(lines):
    yield "empty", []
    yield "order", lines
    a, b, markup = lines[3], lines[0], lines[12]
    yield (
        "subset",
        [
            (a[0], "newA", "0.000", "", "", *a[5:]),
            (b[0], "newB", "12.501", "", "", *b[5:]),
            (markup[0], "", "", "", "newA newB", *markup[5:]),
        ],
    )
    yield "partial", [(n[0], "", "", "", "", *n[5:]) for n in (b, lines[6], markup)]


def line(row):
    source, identifier, qty, material, refs, *_ = row
    return gaeb.CallOffLine(
        source,
        id=identifier or None,
        quantity=Decimal(qty) if qty else None,
        material=Decimal(material) if material else None,
        references=refs.split(),
    )


def call_off(agreement, mode, lines):
    if mode == "empty":
        raw = result(agreement.prepare_call_off(DATE, PROGRAM), ORDER_OPEN)
        header(raw, {})
        assert result(agreement.derive("86ZE", DATE, PROGRAM), ORDER_OPEN) == raw
        return raw
    issued = agreement.prepare_call_off(
        DATE,
        PROGRAM,
        **ORDER,
        award_number="BVBS-4711" if mode == "assigned" else None,
        sites=[gaeb.Bidder(*ADDRESS)],
        lines=[line(n) for n in lines],
    )
    missing = {
        "partial": ("quantity", "material", "reference"),
        "no-award": ("required",),
    }.get(mode, ())
    raw = result(issued, missing)
    header(raw, ORDER)
    tree = xml(raw)
    base = xml(agreement.to_bytes())
    number = (
        "BVBS-4711"
        if mode == "assigned"
        else base.findtext("{*}Award/{*}OWN/{*}AwardNo")
    )
    assert tree.findtext("{*}Award/{*}OWN/{*}AwardNo") == number
    for key in ("BoQInfo/{*}Name", "BoQInfo/{*}LblBoQ"):
        assert tree.findtext(".//{*}" + key) == base.findtext(".//{*}" + key)
    assert tree.find(".//{*}BoQ").get("ID") == base.find(".//{*}BoQ").get("ID")
    assert tuple(c.text for c in tree.find(".//{*}CnstSite/{*}Address")) == ADDRESS
    for field, key in (
        ("ContrNo", "contract_number"),
        ("ContrDate", "contract_date"),
        ("CnstStart", "start"),
        ("CnstEnd", "end"),
        ("BoQInfo/{*}Date", "bill_date"),
    ):
        assert tree.findtext(".//{*}" + field) == ORDER[key]
    for index, (row, node) in enumerate(zip(lines, items(tree), strict=True), 1):
        src, uid, qty, material, refs, wic, kind = row
        assert (name(node), node.get("ID"), node.get("RNoPart")) == (
            kind,
            uid or src,
            f"{10 * index:04}",
        )
        assert node.findtext("{*}Description/{*}WICNo") == wic
        assert node.findtext("{*}Qty", "") == qty
        assert node.findtext("{*}PredIT", "") == material
        assert [ref.get("IDRef") for ref in node.findall("{*}RefItem")] == refs.split()
    return raw


def rejections(agreement, lines):
    source = lines[0][0]
    first = line(lines[0])
    for code, invalid in (
        ("id", [gaeb.CallOffLine("unknown", quantity=Decimal(1))]),
        ("id", [first, first]),
        ("id", [gaeb.CallOffLine(source, id="1bad", quantity=Decimal(1))]),
        ("input", [gaeb.CallOffLine(source, material=Decimal("3.00"))]),
        ("quantity", [gaeb.CallOffLine(source, quantity=Decimal("1.0001"))]),
        ("material", [gaeb.CallOffLine(lines[6][0], material=Decimal("1.001"))]),
        ("reference", [first, gaeb.CallOffLine(lines[12][0], references=["absent"])]),
    ):
        try:
            agreement.prepare_call_off(
                DATE, PROGRAM, **ORDER, sites=[gaeb.Bidder(*ADDRESS)], lines=invalid
            )
        except ValueError as exc:
            assert f"phase.{code}" in str(exc), exc
        else:
            raise AssertionError(code)


COMMON = (
    ("award", "AwardNo", "text", "another-award"),
    ("bill", "BoQ", "ID", "AnotherBill"),
)
CONTRACT = (
    ("breakdown", "Length", "text", "3"),
    ("position", "Item", "RNoPart", "0011"),
    ("percent", "Item/{*}BidUpDownPct", "text", "-5.01"),
    ("percent", "MaterialItem/{*}BidUpDownPct", "text", "10.01"),
    ("price", "Item/{*}UP", "text", "7.801"),
    ("price", "HourItem/{*}UP", "text", "34.901"),
    ("markup", "MarkupItemCTR/{*}Markup", "text", "20.01"),
    ("markup", "MarkupItemOWN/{*}Markup", "text", "15.01"),
    ("quantity", "PredIT", "text", "9999.99"),
    ("quantity", "PredQty", "text", "3.001"),
    ("date", "BidDate", "text", "2013-08-25"),
    ("date", "MastAgrEnd", "text", "2014-08-31"),
    ("bill", "Cur", "text", "USD"),
    ("quantity", "Item/{*}QU", "text", "kg"),
    ("contractor", "CTR/{*}Address/{*}Name1", "text", "Andere GmbH"),
    ("description", "Item/{*}Description", "span", "Zusatzleistung"),
    ("description", "Item/{*}Description", "line-break", "br"),
    ("bill", "BoQInfo/{*}Ctlg[2]", "child", "CtlgName"),
    ("bill", "Item/{*}CtlgAssign", "child", "CtlgCode"),
    ("contractor", "CTR/{*}Address/{*}Bank", "duplicate", "AcctNo"),
    ("contractor", "CTR/{*}Address/{*}Name1", "extra", "Name4"),
    ("award", "CTR", "extra", "CnstSite"),
)
CALL_OFF = (
    ("reference", "WICNo", "text", "99.0090"),
    ("reference", "WICNo", "text", "10.0020"),
    ("reference", "RefItem", "IDRef", "absent"),
    ("reference", "RefItem", "IDRef", "self"),
    ("position", "Item[2]", "RNoPart", "0010"),
    ("quantity", "Item/{*}Qty", "precision", "1.0001"),
    ("quantity", "MaterialItem/{*}PredIT", "precision", "1.001"),
    ("quantity", "HourItem/{*}Qty", "delete", ""),
    ("quantity", "MaterialItem/{*}PredIT", "delete", ""),
)


def details(node, operation, value):
    if operation in {"extra", "line-break"}:
        other = ET.Element(f"{{{ET.QName(node).namespace}}}{value}")
        if operation == "line-break":
            node.find(".//{*}span").addnext(other)
            return node
        node.addnext(other)
        if value == "CnstSite":
            other.append(deepcopy(node.find("{*}Address")))
        else:
            other.text = "Zweigniederlassung"
        return other
    if operation == "duplicate":
        other = deepcopy(node)
        node.addnext(other)
        node = other
    node.find("{*}" + value).text = "9876"
    return node


def mutate(raw, path, operation, value):
    tree = xml(raw)
    node = tree.find(".//{*}" + path)
    if operation == "delete":
        parent = node.getparent()
        parent.remove(node)
        node = parent
    elif operation in {"extra", "duplicate", "line-break", "child"}:
        node = details(node, operation, value)
    elif operation == "span":
        node.find(".//{*}span").text = value
    elif operation in {"precision", "text"}:
        assert node.text != value
        node.text = value
    else:
        if value == "self":
            value = node.getparent().get("ID")
        node.set(operation, value)
    data = ET.tostring(tree, encoding="utf-8")
    return data, locations(data, tree)[node]


def position_control(raw, faults):
    tree = xml(raw)
    first, second, *_ = tree.findall(".//{*}Item")
    if faults == CONTRACT:
        second.addnext(first)
    else:
        # In example 01, 50.0010 is an hourly service, not an ordinary Item.
        first.find("{*}Description/{*}WICNo").text = "50.0010"
    data = ET.tostring(tree, encoding="utf-8")
    return "position", data, "time.position", locations(data, tree)[first], True


def controls(raw, faults):
    yield "example", raw, "-", "-", True
    yield position_control(raw, faults)
    if faults == CONTRACT:
        same, _ = mutate(raw, "Item/{*}UP", "text", "07.80")
        yield "same-price", same, "-", "-", True
    for i, (code, path, operation, value) in enumerate(COMMON + faults):
        data, site = mutate(raw, path, operation, value)
        # X86ZR tgCur restricts the library's four-character field to EUR.
        valid = operation not in {"precision", "delete"} and value not in {
            "absent",
            "USD",
        }
        yield f"fault-{i}", data, "time." + code, site, valid


def invitations(root):
    for _, xsd, source, bid, _, mode, *_ in rows(root / "time-bid/cases.tsv"):
        if mode not in {"full", "original"}:
            continue
        target = Path(xsd.replace("_84Z_", "_86ZR_"))
        request, offer = [gaeb.Document(Path(p).read_bytes()) for p in (source, bid)]
        for kind in ("draft", "frame"):
            yield (
                target,
                source,
                bid,
                kind,
                frame(request, offer, kind == "draft"),
                "-",
                "-",
                kind == "frame",
            )
        if mode != "original":
            continue
        yield target, source, bid, "unassigned", unassigned(request), "-", "-", False
        agreement = published(root, target)
        raw = agreement.read_bytes()
        assert supplied(raw) == (
            supplied(request.to_bytes())[0],
            supplied(offer.to_bytes())[1],
        )
        for control in controls(raw, CONTRACT):
            yield target, source, bid, *control
        yield from calls(root, target, agreement)


def calls(root, target, agreement):
    raw = agreement.read_bytes()
    individual = target.with_name(target.name.replace("_86ZR_", "_86ZE_"))
    example = published(root, individual).read_bytes()
    for control in controls(example, CALL_OFF):
        yield individual, agreement, "-", *control
    for kind, lines in orders(selection(xml(raw), xml(example))):
        table = root / f"time-contract/{individual.stem}-{kind}.tsv"
        with table.open("w", encoding="utf-8") as stream:
            for line_data in lines:
                print(*line_data, sep="\t", file=stream)
        data = call_off(gaeb.Document(raw), kind, lines)
        yield (
            individual,
            agreement,
            table,
            kind,
            data,
            "-",
            "-",
            kind in {"order", "subset"},
        )


# §5.1: turn the BVBS 58/77 bill into a unit-price framework. The X86ZE
# restriction projects §5.3 services to Qty and the original OZ in WICNo.
def unit_sources(root, version):
    folder = "77" if version == "3.2" else "58"
    raw = next((root / "files" / folder).glob("*.x86")).read_bytes()
    if version == "3.4":
        raw = (
            raw.replace(b"/DA86/3.3", b"/DA86/3.4")
            .replace(b"<Version>3.3", b"<Version>3.4")
            .replace(b"2021-05", b"2026-09")
        )
    yield "ordinary", raw
    tree = xml(raw)
    ns = f"{{{ET.QName(tree).namespace}}}"
    framework = ET.SubElement(tree.find("{*}Award/{*}AwardInfo"), ns + "MastAgrInfo")
    ET.SubElement(framework, ns + "MastAgrBeg").text = "2013-09-01"
    cancelled = tree.find('.//{*}Item[@ID="ID057DB168"]')
    cancelled.insert(0, ET.Element(ns + "NotAppl"))
    cancelled[0].text = "Yes"
    yield "unit-source", ET.tostring(tree, encoding="utf-8")
    number = tree.find("{*}Award/{*}OWN/{*}AwardNo")
    number.getparent().remove(number)
    yield "unassigned-source", ET.tostring(tree, encoding="utf-8")


def unit_orders(root, corpus):
    targets = {v: xsd for xsd, _, v, phase, *_ in corpus if phase == "86ZE"}
    lines = [
        ("ID057DB540", "", "0.000", "", "", "001.002.0030", "Item"),
        ("ID057DB020", "", "12.501", "", "", "001.002.0010", "Item"),
        ("ID057DB020", "more", "45.125", "", "", "001.002.0010", "Item"),
    ]
    table = root / "time-contract/unit.tsv"
    with table.open("w", encoding="utf-8") as stream:
        for record in lines:
            print(*record, sep="\t", file=stream)
    for xsd, _, version, phase, _, kind, _ in corpus:
        if phase != "86" or kind != "valid" or version == "3.1":
            continue
        for label, raw in unit_sources(root, version):
            source = root / f"time-contract/{version}-{label}.X86"
            source.write_bytes(raw)
            yield xsd, source, "-", label, raw, "-", "-", True
            if label != "ordinary":
                yield from individual_orders(
                    targets[version], source, table, lines, label
                )


def individual_orders(target, source, table, lines, label):
    doc = gaeb.Document(source.read_bytes())
    if label == "unassigned-source":
        for mode in ("no-award", "assigned"):
            raw = call_off(doc, mode, lines)
            yield target, source, table, mode, raw, "-", "-", mode == "assigned"
        return
    yield target, source, "-", "empty", call_off(doc, "empty", []), "-", "-", False
    raw = call_off(doc, "unit", lines)
    assert xml(raw).findtext("{*}GAEBInfo/{*}VersDate") == target.stem.split("_")[-1]
    yield target, source, table, "unit", raw, "-", "-", True
    for code, path, operation, value in COMMON + (
        CALL_OFF[0],
        CALL_OFF[4],
        CALL_OFF[5],
    ):
        data, point = mutate(raw, path, operation, value)
        yield (
            target,
            source,
            "-",
            "wrong",
            data,
            "time." + code,
            point,
            operation != "precision",
        )


def unit_rejections(doc):
    for changes, code in (
        ({"award_number": "other"}, "phase.award"),
        ({"lines": [gaeb.CallOffLine("ID057DA870")]}, "phase.reference"),
        ({"lines": [gaeb.CallOffLine("ID057DB168")]}, "phase.id"),
    ):
        try:
            doc.prepare_call_off(DATE, PROGRAM, **changes)
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def drafts(corpus):
    for xsd, path, _, phase, _, kind, valid in corpus:
        if valid and phase == "86ZR" and kind != "foreign":
            target = xsd.with_name(xsd.name.replace("_86ZR_", "_86ZE_"))
            raw = call_off(gaeb.Document(path.read_bytes()), "empty", [])
            yield target, path, "-", "empty", raw, "-", "-", False


def run(root, corpus, verdicts):
    out = root / "time-contract"
    out.mkdir(exist_ok=True)
    tests = []
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (xsd, source, bid, kind, raw, code, point, valid) in enumerate(
            chain(invitations(root), drafts(corpus), unit_orders(root, corpus))
        ):
            phase = xsd.stem.split("_")[3]
            path = out / f"{i}-{kind}.X{phase}"
            path.write_bytes(raw)
            tests.append((xsd, path, xsd.stem.split("_")[-2], phase, valid))
            print(
                xsd, source, bid, path, kind, code, point, valid, sep="\t", file=cases
            )
    manifest = out / "probe.tsv"
    tests.sort()
    with manifest.open("w", encoding="utf-8") as probe:
        for xsd, path, v, phase, _ in tests:
            print(xsd, path, v, phase, "Award", "time-contract", sep="\t", file=probe)
    for case, answer in zip(tests, verdicts(root, manifest), strict=True):
        assert (answer == "valid") == case[-1], (case, answer)


def check_source(doc, reply, mode):
    assert doc.to_bytes() == reply.to_bytes()
    if mode == "ordinary":
        try:
            doc.derive("86ZE", DATE, PROGRAM)
        except ValueError as exc:
            assert "phase.transition" in str(exc)
        else:
            raise AssertionError("ordinary X86 accepted")


def verify(doc, bid, reply, mode):
    if reply.phase == "86":
        check_source(doc, reply, mode)
        return []
    if mode == "unassigned":
        assert unassigned(doc) == reply.to_bytes()
        return []
    if mode in {"draft", "frame"}:
        assert frame(doc, bid, mode == "draft") == reply.to_bytes()
    if mode in {"empty", "order", "partial", "subset", "unit", "no-award", "assigned"}:
        lines = [] if mode == "empty" else list(rows(Path(bid)))
        assert call_off(doc, mode, lines) == reply.to_bytes()
        if mode == "order":
            rejections(doc, lines)
        if mode == "unit":
            unit_rejections(doc)
    if mode in {"draft", "empty", "partial", "no-award"}:
        return []
    if reply.phase == "86ZR":
        return doc.check_time_award(bid, reply)
    return doc.check_call_off(reply)


def rejected_awards(root):
    for _, _, source, bid, _, mode, *_ in rows(root / "time-bid/cases.tsv"):
        if mode not in {"original", "fault-0"}:
            continue
        doc, offer = [gaeb.Document(Path(p).read_bytes()) for p in (source, bid)]
        options = (
            FRAME if mode == "fault-0" else FRAME | {"agreement_date": "2026-02-29"}
        )
        code = "time.award" if mode == "fault-0" else "phase.agreement-date"
        try:
            doc.award_time_bid(offer, DATE, PROGRAM, **options)
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def check(root):
    rejected_awards(root)
    schemas = {}
    counts = Counter()
    for xsd, source, bid, path, kind, code, point, valid in rows(
        root / "time-contract/cases.tsv"
    ):
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        original, raw = Path(source).read_bytes(), Path(path).read_bytes()
        doc, reply = gaeb.Document(original), gaeb.Document(raw)
        assert (not schemas[xsd].validate(reply)) == (valid == "True"), path
        if reply.phase == "86ZR":
            quoted = Path(bid).read_bytes()
            bid = gaeb.Document(quoted)
        issues = verify(doc, bid, reply, kind)
        if reply.phase == "86ZR":
            assert bid.to_bytes() == quoted
        if code == "-":
            assert not issues, (path, issues)
        else:
            assert any(
                d.code == code and f"{d.line}:{d.column}" == point for d in issues
            ), (path, code, point, issues)
        assert doc.to_bytes() == original and reply.to_bytes() == raw
        counts[kind] += 1
    assert counts["draft"] == counts["frame"] >= 53
    assert counts["order"] == counts["subset"] == counts["partial"] == 3
    assert counts["empty"] >= 44
    assert (
        counts["ordinary"]
        == counts["unit"]
        == counts["no-award"]
        == counts["assigned"]
        == 3
    )
