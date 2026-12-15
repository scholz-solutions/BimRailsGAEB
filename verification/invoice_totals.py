"""GAEB 3.2 §§4.6.16, 8.4.7, 3.3/3.4 §§4.6.17, 8.1.3.6, 8.2.2.6."""

from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import xml
from valuation import DECIMAL, amounts

CENT = Decimal("0.01")


def number(node, key, ns):
    text = node.findtext("g:" + key, "", ns).strip()
    return Decimal(text) if DECIMAL.fullmatch(text) else None


def reconcile(area, ns, errors):
    children = area.findall("g:BoQBody/g:BoQCtgy", ns)
    parts = [reconcile(child, ns, errors) for child in children]
    items = area.xpath(
        "g:BoQBody/g:Itemlist/*[self::g:Item or self::g:MarkupItem]", namespaces=ns
    )
    parts.extend(number(item, "IT", ns) for item in items)
    if not parts or None in parts:
        return
    path = "g:BoQInfo/g:Totals" if ET.QName(area).localname == "BoQ" else "g:Totals"
    totals = area.find(path, ns)
    if totals is None:
        return
    value = sum(parts)
    if number(totals, "Total", ns) not in (None, value):
        errors[totals.find("g:Total", ns)] = "invoice.total"
    if (pct := number(totals, "DiscountPcnt", ns)) is not None:
        value = (value * (1 - pct / 100)).quantize(CENT, ROUND_HALF_UP)
    elif (amount := number(totals, "DiscountAmt", ns)) is not None:
        value -= amount
    else:
        return value
    if number(totals, "TotAfterDisc", ns) not in (None, value):
        errors[totals.find("g:TotAfterDisc", ns)] = "invoice.discount"
    return value


def references(tree, ns):
    for bill in tree.findall("g:Invoice/g:BoQ", ns):
        errors = {}
        reconcile(bill, ns, errors)
        yield from (errors[n] for n in bill.iter() if n in errors)


def charges(root):
    net, _, first, second, *_ = next(rows(root / "billing/split.tsv"))
    assert Decimal(first) + Decimal(second) == Decimal(net)
    # 50% of 4693.43 is a half-cent tie. The second section has a fixed surcharge.
    left, right = amounts(
        [("DiscountPcnt", first, "0", "50"), ("DiscountAmt", second, "-8.67", "0")]
    ).values()
    total = amounts([("Sum", str(left), str(right), "0")]).popitem()[1]
    result = amounts([("DiscountPcnt", str(total), "0", "-1.50")]).popitem()[1]
    gross = amounts([("MarkupItem", str(result), "119", "0")]).popitem()[1]
    return [
        (str(total), "DiscountPcnt", "-1.50", str(result)),
        (first, "DiscountPcnt", "50", str(left)),
        (second, "DiscountAmt", "-8.67", str(right)),
    ], str(gross)


def variants(case, terms, gross):
    tree = xml((case / "expected.xml").read_bytes())
    totals = tree.findall(".//{*}Totals")
    for node, (total, kind, rate, after) in zip(totals, terms, strict=True):
        ns = f"{{{ET.QName(node).namespace}}}"
        node.find("{*}Total").text = total
        ET.SubElement(node, ns + kind).text = rate
        ET.SubElement(node, ns + "TotAfterDisc").text = after
    for node in tree.findall(".//{*}InvoiceShare/{*}Total"):
        node.text = terms[0][-1]
    for node in tree.findall(".//{*}TotalGross"):
        node.text = gross
    yield ET.tostring(tree, encoding="utf-8"), "-"
    for subtotal in totals:
        for field, code in (("Total", "total"), ("TotAfterDisc", "discount")):
            node = subtotal.find("{*}" + field)
            original = node.text
            for diff in (-CENT, CENT):
                node.text = str(Decimal(original) + diff)
                raw = ET.tostring(tree, encoding="utf-8")
                yield raw, f"invoice.{code}@{locations(raw, tree)[node]}"
            node.text = original


def run(root, verdicts):
    out = root / "invoice_totals"
    out.mkdir(exist_ok=True)
    reference = charges(root)
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for _, xsd, v, h, case, *_ in rows(root / "billing/cases.tsv"):
            if not case.endswith("-split"):
                continue
            for i, (raw, expected) in enumerate(variants(Path(case), *reference)):
                path = out / f"{v}-{i}.X{h}"
                path.write_bytes(raw)
                print(xsd, path, v, h, "Invoice", expected, sep="\t", file=stream)
    assert verdicts(root, manifest) == ["valid"] * 65


def check(root):
    cases = list(rows(root / "invoice_totals/cases.tsv"))
    assert len(cases) == 65
    schemas = {}
    for xsd, path, *_, expected in cases:
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        doc = gaeb.Document(Path(path).read_bytes())
        assert not schemas[xsd].validate(doc), path
        found = [f"{d.code}@{d.line}:{d.column}" for d in doc.check_rules()]
        assert found == ([] if expected == "-" else [expected]), (path, found, expected)
