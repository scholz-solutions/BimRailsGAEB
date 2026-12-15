"""Order pairs derived from the Sortsys X93/X94 and X96/X97 demo files."""

from copy import deepcopy
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from profiles import entries

# GAEB 3.1 §7.1, 3.2–3.4 §9.1. tgOrderInfo identifies the originating
# document in InquiryNo and PartNo. tgRefItems requires every customer OZ
# to return unchanged, independently of the supplier's own OZ.
PAIRS = {"93": "94", "96": "97"}
CASES = {
    "order-keyed": (),
    "order-number": ("order.reference",),
    "order-unreferenced": ("order.reference",),
    "order-oz": ("order.customer",),
    "order-omit": ("order.customer",),
    "order-both": ("order.reference", "order.customer"),
}


def keyed(source, version, phase, release):
    tree = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = ET.QName(tree.getroot()).namespace
    tree.find("{*}GAEBInfo/{*}Version").text = version
    tree.find("{*}GAEBInfo/{*}VersDate").text = release
    order = tree.find("{*}Order")
    info = order.find("{*}OrderInfo")
    info[:] = []
    if version == "3.1":
        tree.getroot().remove(tree.find("{*}PrjInfo"))
        for item in order.findall("{*}OrderItem"):
            item.remove(item.find("{*}OrderPosNo"))
        ET.SubElement(info, f"{{{ns}}}Inquiry").text = "project-inquires"
    key = "InquiryNo" if phase in ("93", "94") else "PartNo"
    ET.SubElement(info, f"{{{ns}}}{key}").text = "A-125"
    if phase in PAIRS.values():
        new = "OfferNo" if phase == "94" else "OrderConfNo"
        ET.SubElement(info, f"{{{ns}}}{new}").text = "B-900"
    currency = ET.SubElement(info, f"{{{ns}}}Cur")
    if version == "3.1":
        currency.set("ISO", "EUR")
    else:
        currency.text = "EUR"
    add_numbers(order, version, phase)
    return tree


def add_numbers(order, version, phase):
    ns = ET.QName(order).namespace
    customer = "Costumer" if version == "3.1" else "Customer"
    items = order.findall("{*}OrderItem")
    for item, numbers in zip(items[:2], (("1.010", "1.020"), ("1.030",)), strict=True):
        refs = ET.Element(f"{{{ns}}}RefItems")
        item.insert(0, refs)
        for number in numbers:
            ET.SubElement(refs, f"{{{ns}}}{customer}").text = number
        if phase in PAIRS.values():
            ET.SubElement(refs, f"{{{ns}}}Supplier").text = "S-" + numbers[0]


def mutate(tree, phase, kind):
    order = tree.find("{*}Order")
    key = "InquiryNo" if phase in ("93", "94") else "PartNo"
    origin = order.find("{*}OrderInfo/{*}" + key)
    if kind == "order-unreferenced":
        origin.getparent().remove(origin)
    elif kind in ("order-number", "order-both"):
        origin.text = "A-126"
    first, second = order.findall("{*}OrderItem/{*}RefItems")
    if kind in ("order-oz", "order-both"):
        first[1].text = "1.20"
    if kind == "order-omit":
        second.getparent().remove(second)


def originals(samples):
    return {
        phase: path
        for _, path, _, phase, *_ in samples
        if path.parent.name == "sortsys"
    }


def variants(samples, root):
    sources = originals(samples)
    for xsd, version, phase, namespace, family in entries(root / "files"):
        if family != "Order":
            continue
        release = "2007-06" if version == "3.1" else xsd.stem.split("_")[-1]
        base = keyed(sources[phase], version, phase, release)
        ns = ET.QName(base.getroot()).namespace
        origins = ("order-keyed", "order-unreferenced")
        for kind in CASES if phase in PAIRS.values() else origins:
            tree = deepcopy(base)
            mutate(tree, phase, kind)
            target = root / "generated" / f"{kind}-{version}-{phase}.xml"
            data = ET.tostring(tree, encoding="utf-8", pretty_print=True)
            target.write_bytes(data.replace(ns.encode(), namespace.encode(), 1))
            yield xsd, target, version, phase, family, kind


def references(root, rows):
    native = originals(rows)
    cases = {
        (v, phase, kind): path
        for _, path, v, phase, _, kind, valid in rows
        if kind in CASES and valid
    }
    with (root / "orders.tsv").open("w", encoding="utf-8") as out:
        for origin, reply in PAIRS.items():
            print(native[origin], native[reply], "-", sep="\t", file=out)
            other = "97" if reply == "94" else "94"
            print(native[origin], native[other], "error", sep="\t", file=out)
            for v in ("3.1", "3.2", "3.3", "3.4"):
                # tgOrderInfo calls these the numbers "aus D93" / "aus D96".
                # For a paired reply the same optional customer key identifies both sides.
                blank = cases[v, origin, "order-unreferenced"]
                print(
                    blank,
                    cases[v, reply, "order-keyed"],
                    "order.reference",
                    sep="\t",
                    file=out,
                )
                print(
                    blank,
                    cases[v, reply, "order-unreferenced"],
                    "-",
                    sep="\t",
                    file=out,
                )
                source = cases[v, origin, "order-keyed"]
                for kind, expected in CASES.items():
                    print(
                        source,
                        cases[v, reply, kind],
                        ",".join(expected) or "-",
                        sep="\t",
                        file=out,
                    )


def check(root):
    pairs = (root / "orders.tsv").read_text(encoding="utf-8").splitlines()
    assert pairs
    for line in pairs:
        source, reply, expected = line.split("\t")
        request = gaeb.Document(Path(source).read_bytes())
        response = gaeb.Document(Path(reply).read_bytes())
        if expected == "error":
            try:
                request.check_order(response)
            except ValueError:
                continue
            raise AssertionError(line)
        issues = request.check_order(response)
        actual = sorted(d.code for d in issues) or ["-"]
        assert actual == sorted(expected.split(",")), (line, actual)
        for d in issues:
            assert d.line > 0 and d.column > 0, line
            assert any(s in d.message for s in ("§", "tgRefItems", "tgOrderInfo")), line
    print(len(pairs), "X93/X94 and X96/X97 pairs checked")
