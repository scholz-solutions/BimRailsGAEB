"""GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3, Totals 1–2."""

from decimal import Decimal

from lxml import etree as ET
from valuation import DECIMAL, results

PHASES = {str(n) for n in range(80, 87)}


def adjustment(node):
    total = node.findtext("{*}Total", "").strip()
    for name in ("DiscountAmt", "DiscountPcnt"):
        field = node.find("{*}" + name)
        if field is None:
            continue
        discount = (field.text or "").strip()
        net = node.findtext("{*}TotAfterDisc", "").strip()
        if not all(DECIMAL.fullmatch(v) for v in (total, discount)):
            return
        if node.find("{*}TotAfterDisc") is None:
            yield "total.discount"
        elif DECIMAL.fullmatch(net):
            values = (discount, "0") if name == "DiscountAmt" else ("0", discount)
            yield (name, total, *values), Decimal(net)


def facts(path, version):
    raw = path.read_bytes()
    if b"Totals" not in raw:
        return
    root = ET.fromstring(raw, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = {"g": ET.QName(root).namespace}
    for bill in root.xpath("g:Award/g:BoQ", namespaces=ns):
        lot = bill.findtext("{*}BoQInfo/{*}BoQBkdn/{*}Type") == "Lot"
        for totals in bill.xpath(
            "g:BoQInfo/g:Totals|.//g:BoQCtgy/g:Totals", namespaces=ns
        ):
            yield from adjustment(totals)
            if version == "3.1":
                yield from tax_fields(totals, ns, lot)


def tax_fields(totals, ns, lot):
    depth = len(totals.xpath("ancestor::g:BoQCtgy", namespaces=ns))
    if depth > int(lot):
        for _ in totals.xpath("g:VAT|g:TotalGross", namespaces=ns):
            yield "total.category-tax"


def references(rows):
    rules = {
        doc: list(facts(doc, v))
        for _, doc, v, h, _, kind, _ in rows
        if h in PHASES and kind not in {"entity", "utf8", "truncated"}
    }
    return results(rules, "total.discount")
