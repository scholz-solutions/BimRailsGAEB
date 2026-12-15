"""GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1. X96 delivery from a call order."""

from copy import deepcopy
from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from confirmation import normalized
from lxml import etree as ET
from purchase import canonical
from tender import DATE, PROGRAM

QUANTITIES = {"position_1_1": Decimal("68.13"), "position_1_0": Decimal("23.40")}
NUMBER = "B&125"
OPEN = {"draft": ["phase.number", "phase.items"], "unkeyed": ["phase.reference"]}


def field(parent, name, text):
    node = ET.Element(f"{{{ET.QName(parent).namespace}}}{name}")
    node.text = text
    return node


def source(raw, mode):
    order = normalized(raw)
    info = order.find(".//{*}OrderInfo")
    call = mode if mode != "unkeyed" else "CO"
    info.insert(
        int(info.find("{*}Inquiry") is not None), field(info, "CallOrder", call)
    )
    number = info.find("{*}PartNo")
    number.addprevious(field(info, "OfferNo", "F-213"))
    number.addnext(field(info, "OrderConfNo", "C-119"))
    if mode == "unkeyed":
        info.remove(number)
    price = order.find(".//{*}NetPrice")
    price.addprevious(field(price, "OfferPrice", "84.90"))
    return ET.tostring(order, encoding="utf-8")


def reference(raw, mode):
    doc = normalized(raw)
    header = doc.find("{*}GAEBInfo")
    header[:] = [
        *header[:2],
        field(header, "Date", DATE),
        field(header, "ProgSystem", PROGRAM),
    ]
    order = doc.find("{*}Order")
    info = order.find("{*}OrderInfo")
    info.remove(info.find("{*}OrderConfNo"))
    call = info.find("{*}CallOrder")
    call.text = "COfromCO"
    # tgOrderInfo/RepOrder names the order. tgOrderItem/RepOrder names the source ID.
    old = info.find("{*}PartNo")
    if old is not None:
        call.addnext(field(info, "RepOrder", old.text))
        info.remove(old)
    if mode != "draft":
        info.find("{*}OfferNo").addnext(field(info, "PartNo", NUMBER))
    for item in order.findall("{*}OrderItem"):
        key = item.get("ID")
        if mode == "draft" or key not in QUANTITIES:
            order.remove(item)
            continue
        item.insert(0, field(item, "RepOrder", key))
        item.find("{*}Qty").text = str(QUANTITIES[key])
    return doc


def mutations(template, version):
    customer = "Costumer" if version == "3.1" else "Customer"
    changes = [
        ("call", "OrderInfo/CallOrder", "CO"),
        ("reference", "OrderInfo/RepOrder", "A-129"),
        ("reference", "OrderInfo/RepOrder", None),
        ("item", "OrderItem/RepOrder", "missing"),
        ("item", "OrderItem/RepOrder", None),
        ("item", "OrderItem[2]/RepOrder", "position_1_0"),
        ("customer", "OrderItem/RefItems/" + customer, "1.100"),
        ("customer", "OrderItem[2]/RefItems", None),
        ("quantity", "OrderItem/Qty", "180.68"),
        ("quantity", "OrderItem/Qty", "0"),
        ("quantity", "OrderItem/Qty", None),
        ("terms", "OrderInfo/Cur", "USD"),
        ("terms", "OrderItem/ArtNo", "MAT-0099"),
        ("terms", "OrderItem/QU", "kg"),
        ("terms", "OrderItem/NetPrice", "72.73"),
        ("terms", "OrderItem/PriceBasis", "2.00"),
        ("terms", "OrderItem/OfferPrice", "84.89"),
        ("", "OrderItem/NetPrice", "+072.720"),
    ]
    for code, path, value in changes:
        doc = deepcopy(template)
        node = doc.find("{*}Order/{*}" + path.replace("/", "/{*}"))
        if value is None:
            parent = node.getparent()
            parent.remove(node)
            node = parent
        elif path == "OrderInfo/Cur" and version == "3.1":
            node.set("ISO", value)
        else:
            node.text = value
        if not code:
            node.getparent().set("ID", "local_1")
        ET.indent(doc)
        raw = ET.tostring(doc, encoding="utf-8")
        # Only the 3.1 tgOrderItem requires Qty in the schema.
        invalid = version == "3.1" and path == "OrderItem/Qty" and value is None
        issue = f"order.{code}@{locations(raw, doc)[node]}" if code else "-"
        yield "invalid" if invalid else "pair", raw, issue


def derive(doc, mode):
    if mode == "draft":
        return doc.derive("96", DATE, PROGRAM)
    return doc.prepare_purchase(
        DATE,
        PROGRAM,
        number=NUMBER,
        call_order="COfromCO" if mode == "CO" else None,
        quantities=QUANTITIES,
    )


def outputs(raw, version, kind):
    for mode in (kind, "draft") if kind == "CO" else (kind,):
        expected = reference(raw, mode)
        result = derive(gaeb.Document(raw), mode).document.to_bytes()
        assert canonical(normalized(result)) == canonical(expected), (version, mode)
        yield mode, result, "-"
        if mode == "CO":
            yield from mutations(expected, version)


def run(root, rows, verdicts):
    out = root / "purchase-calls"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    expected = []
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, path, v, h, _, kind, good in rows:
            if (h, kind, good) != ("96", "order-keyed", True):
                continue
            for role in ("CO", "CreateCOfromOffer", "unkeyed"):
                raw = source(path.read_bytes(), role)
                base = out / f"{v}-{role}.X96"
                base.write_bytes(raw)
                print(x, base, v, "96", "Order", "call", sep="\t", file=probe)
                expected.append("valid")
                for mode, data, issue in outputs(raw, v, role):
                    target = out / f"{len(expected)}.X96"
                    target.write_bytes(data)
                    print(x, target, v, "96", "Order", "delivery", sep="\t", file=probe)
                    print(x, base, target, v, mode, issue, path, sep="\t", file=cases)
                    expected.append("invalid" if mode == "invalid" else "valid")
    assert len(expected) == 100 and expected.count("invalid") == 1
    answers = verdicts(root, manifest)
    assert [a.split("\t")[0] for a in answers] == expected, answers


def rejected(doc, ordinary):
    for case, number, call, key, qty, code in (
        (ordinary, NUMBER, "COfromCO", "position_1_0", "1", "phase.transition"),
        (doc, NUMBER, "COfromOffer", "position_1_0", "1", "phase.input"),
        (doc, "A" * 16, None, "position_1_0", "1", "phase.number"),
        (doc, NUMBER, None, "unknown", "1", "phase.id"),
        (doc, NUMBER, None, "position_1_0", "180.68", "phase.quantity"),
        (doc, NUMBER, None, "position_1_0", "0", "phase.quantity"),
        (doc, NUMBER, None, "position_1_0", "-1", "phase.quantity"),
        (doc, NUMBER, None, "position_1_0", "0.001", "phase.quantity"),
    ):
        try:
            case.prepare_purchase(
                DATE,
                PROGRAM,
                number=number,
                call_order=call,
                quantities={key: Decimal(qty)},
            )
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def check(root):
    cases = (root / "purchase-calls/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 88
    schema = cache(gaeb.Schema)
    for row in cases:
        x, base, path, v, mode, expected, ordinary = row.split("\t")
        raw = Path(base).read_bytes()
        doc = gaeb.Document(raw)
        answer = gaeb.Document(Path(path).read_bytes())
        assert (answer.version, answer.phase) == (v, "96")
        assert bool(schema(Path(x)).validate(answer)) == (mode == "invalid")
        if mode == "CO":
            rejected(doc, gaeb.Document(Path(ordinary).read_bytes()))
        if mode not in {"pair", "invalid"}:
            assert not schema(Path(x)).validate(doc)
            result = derive(doc, mode)
            assert result.document.to_bytes() == answer.to_bytes()
            assert [d.code for d in result.open] == OPEN.get(mode, [])
            assert not answer.check_rules()
        if mode not in OPEN:
            issues = doc.check_order(answer)
            sites = [f"{d.code}@{d.line}:{d.column}" for d in issues]
            assert (",".join(sites) or "-") == expected, (path, sites, expected)
            assert all("§" in d.message for d in issues)
        assert doc.to_bytes() == raw
    print(len(cases), "call-order deliveries and comparisons checked")
