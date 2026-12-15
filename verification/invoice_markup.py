"""GAEB 3.2 §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9 and tgMarkupItem/ITMarkup."""

from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import xml
from valuation import amounts

PARTS = {
    "10": ("1.333", "10.000"),
    "20": ("7.002", "20.000"),
    "30": ("1.034", "30.000"),
    "60": ("4.005", "10.000"),
}


def reference():
    requested = [("Item", q, up, "0") for q, up in PARTS.values()]
    requested.append(("Item", "0.000", "20.000", "0"))
    values = amounts(requested)
    prices = {(q, up): str(it) for (_, q, up, _), it in values.items()}
    a, b, c, d = (prices[pair] for pair in PARTS.values())
    # BVBS AVA 1.30.20.40 and .50 share a base. The next group starts at .60.
    marked = ("Sum", a, c, "0")
    all_items = ("Sum", str(Decimal(a) + Decimal(c)), b, "0")
    sums = amounts([marked, all_items])
    assert str(sums[marked]) == all_items[1]
    bases = {"listed": b, "marked": str(sums[marked]), "all": str(sums[all_items])}
    fees = amounts(
        [("MarkupItem", base, "10.00", "0") for base in [*bases.values(), d]]
    )
    return prices, bases, fees


def template(source, details):
    doc = xml(details)
    ns = ET.QName(doc).namespace
    origin = ET.QName(xml(source)).namespace.encode()
    award = xml(source.replace(origin, ns.encode(), 1))
    invoice = doc.find("{*}Invoice")
    invoice.remove(invoice.find("{*}CnstSite"))
    for party, role in (("CTR", "InvoiceCreator"), ("OWN", "InvoiceRecipient")):
        target = invoice.find("{*}" + role)
        if target is not None:
            address = award.find(f"{{*}}Award/{{*}}{party}/{{*}}Address")
            target.replace(target.find("{*}Address"), address)
    invoice.insert(1, award.find("{*}Award/{*}BoQ"))
    return doc


def items(boq, mode, prices):
    for item in boq.findall(".//{*}Itemlist/{*}Item"):
        part = item.get("RNoPart")
        if part == "20" and mode == "empty":
            item.getparent().remove(item)
            continue
        qty, up = PARTS[part]
        if part == "20" and mode == "zero":
            qty = "0.000"
        assert item.findtext("{*}UP") == up
        node = item.find("{*}Qty")
        node.tag = f"{{{ET.QName(item).namespace}}}BillQty"
        node.text = qty
        item.find("{*}IT").text = prices[qty, up]


def control(source, details, kind, mode, reference):
    prices, bases, fees = reference
    doc = template(source, details)
    invoice = doc.find("{*}Invoice")
    boq = invoice.find("{*}BoQ")
    items(boq, mode, prices)
    issues = []
    for line in boq.findall(".//{*}MarkupItem"):
        part = line.get("RNoPart")
        if mode in {"zero", "empty", "uncertain"} or (
            mode == "missing" and part in {"30", "70"}
        ):
            line.getparent().remove(line)
            if mode == "missing":
                issues.append(("missing", invoice))
            continue
        field = line.find("{*}ITMarkup")
        if mode == "stale" and part in {"30", "50", "70"}:
            # Keep the original basis and its matching IT to isolate pair validation.
            issues.append(("base", field))
            continue
        base = prices[PARTS["60"]] if part == "70" else bases[kind]
        field.text = base
        rate = line.findtext("{*}Markup")
        line.find("{*}IT").text = str(fees["MarkupItem", base, rate, "0"])
    net = str(sum(Decimal(n.text) for n in boq.iter("{*}IT")))
    for total in doc.findall(".//{*}Total"):
        total.text = net
    if mode == "summary":
        invoice.remove(boq)
    return doc, net, issues


def modes(kind, phase):
    if kind == "partial":
        return ["uncertain"]
    result = ["valid", "stale", "missing"]
    if kind == "listed":
        result.extend(["zero", "empty"])
        if phase == "89":
            result.append("summary")
    return result


def controls(root):
    prices = reference()
    for x, y, version, phase, path, *_ in rows(root / "billing/cases.tsv"):
        if not path.endswith("-original"):
            continue
        details = (Path(path) / "details.xml").read_bytes()
        for kind in ("all", "marked", "listed", "partial"):
            source = root / "markup" / f"{Path(x).parent.name}-{kind}.X86"
            for mode in modes(kind, phase):
                key = f"{version}-{phase}-{kind}-{mode}"
                data = control(source.read_bytes(), details, kind, mode, prices)
                yield key, x, source, y, version, phase, *data


def zero_rate(source, target, values):
    tree = xml(source.read_bytes())
    markup = tree.find(".//{*}MarkupItem")
    markup.find("{*}Markup").text = "0.00"
    base = markup.findtext("{*}ITMarkup")
    markup.find("{*}IT").text = str(values["MarkupItem", base, "0.00", "0"])
    a, b = [item.findtext("{*}IT") for item in tree.iter("{*}Item")]
    for total in tree.findall(".//{*}Totals/{*}Total"):
        total.text = str(values["Sum", a, b, "0"])
    target.write_bytes(ET.tostring(tree, encoding="utf-8"))


def run(root, verdicts):
    out = root / "invoice_markup"
    out.mkdir(exist_ok=True)
    records = list(controls(root))
    inputs = {("MarkupItem", net, "119", "0") for *_, net, _ in records}
    inputs.update(
        [("MarkupItem", "400.00", "0.00", "0"), ("Sum", "100.00", "400.00", "0")]
    )
    values = amounts(sorted(inputs))
    generated = set()
    probe = out / "probe.tsv"
    with (
        probe.open("w", encoding="utf-8") as probes,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for key, x, source, y, v, h, doc, net, issues in records:
            if h == "89":
                doc.find(".//{*}InvoiceType").text = "deduction"
                gross = values["MarkupItem", net, "119", "0"]
                doc.find(".//{*}TotalGross").text = str(gross)
            target = out / f"{key}.xml"
            raw = ET.tostring(doc, encoding="utf-8")
            target.write_bytes(raw)
            sites = locations(raw, doc)
            expected = sorted(f"invoice.markup-{code}@{sites[n]}" for code, n in issues)
            print(y, target, v, h, "Invoice", "markup", sep="\t", file=probes)
            print(x, source, y, target, ",".join(expected) or "-", sep="\t", file=cases)
            if key.endswith("listed-missing"):
                free = out / f"{v}-zero-rate.X86"
                if free not in generated:
                    zero_rate(source, free, values)
                    print(x, free, v, "86", "Award", "markup", sep="\t", file=probes)
                    generated.add(free)
                print(x, free, y, target, "-", sep="\t", file=cases)
    answers = verdicts(root, probe)
    assert answers == ["valid"] * 66, [a for a in answers if a != "valid"][:3]


def check(root):
    schemas = cache(gaeb.Schema)
    cases = list(rows(root / "invoice_markup/cases.tsv"))
    assert len(cases) == 68
    for x, a, y, b, expected in cases:
        order, bill = (gaeb.Document(Path(p).read_bytes()) for p in (a, b))
        assert not schemas(Path(x)).validate(order), a
        assert not schemas(Path(y)).validate(bill), b
        assert not order.check_rules(), a
        assert not bill.check_rules(), b
        issues = order.check_invoice(bill)
        found = sorted(f"{i.code}@{i.line}:{i.column}" for i in issues)
        assert (",".join(found) or "-") == expected, (b, issues)
