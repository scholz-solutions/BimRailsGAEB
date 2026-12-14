"""GAEB 3.1 §§2.7.5.1, 2.7.5.5 and 3.2–3.4 §§4.5.1, 4.5.5."""

from copy import deepcopy

from lxml import etree as ET

EXPECTED = {
    "lump-implicit": [],
    "lump-quantity": ["item.lump-quantity"],
    "lump-provisional": ["item.lump-provisional"],
    "lump-unit": ["item.lump-unit"],
    "lump-free": ["item.lump-free"],
    "lump-partial": [],
    "lump-excess": ["item.lump-invoice"],
}


def branch(item, version):
    if item.findtext("{*}LumpSumItem") != "Yes":
        return
    if item.findtext("{*}QtyTBD") == "Yes":
        yield "item.lump-free"
    if version == "3.1":
        assert item.findtext("{*}QU") == "1"
        yield "item.lump-unit"


def invoices(tree):
    for item in tree.findall(".//{*}Itemlist/{*}Item"):
        if item.findtext("{*}LumpSumItem") == "Yes":
            bill = item.find("{*}BillQty")
            bill.text = "0.375"
            yield "lump-partial", tree
            bill.text = "1.001"
            yield "lump-excess", tree
            return


def contracts(tree, version):
    first = tree.find(".//{*}Itemlist/{*}Item")
    if first.findtext("{*}LumpSumItem") != "Yes":
        return
    qty = first.find("{*}Qty")
    assert qty.text == "1.000"
    qty.text = "0.500"
    yield "lump-quantity", tree
    first.remove(qty)
    yield "lump-implicit", tree
    if version == "3.1":
        first.find("{*}QU").text = "kg"
        yield "lump-unit", tree
        first.find("{*}QU").text = "psch"
        flag = ET.Element(f"{{{ET.QName(first).namespace}}}Provis")
        flag.text = "WithoutTotal"
        first.insert(0, flag)
        yield "lump-provisional", tree
    else:
        copy = deepcopy(qty)
        copy.tag = f"{{{ET.QName(first).namespace}}}QtyTBD"
        copy.text = "Yes"
        first.find("{*}QU").addprevious(copy)
        yield "lump-free", tree


def variants(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        order = phase == "86" and path.parent.name in {"42", "49", "68"}
        invoice = phase in {"89", "89B"} and kind == "branch"
        if not (order or invoice):
            continue
        tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
        for name, result in contracts(tree, version) if order else invoices(tree):
            target = root / "generated" / f"{version}-{phase}-{name}.xml"
            result.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, name
