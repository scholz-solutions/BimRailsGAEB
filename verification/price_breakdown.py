"""GAEB 3.2 §4.6.4, 3.3/3.4 §4.6.5, §4.4.2, tgLblUpComp and tgSubDescr."""

from decimal import Decimal
from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from renumber import upgrade, xml


def total(node):
    return sum(Decimal(node.findtext(f"{{*}}UPComp{i}", "0")) for i in range(1, 7))


def items(tree):
    info = tree.find(".//{*}BoQInfo")
    item = tree.find(".//{*}Item[{*}UPComp4]")
    ns = f"{{{ET.QName(item).namespace}}}"
    count = info.find(ns + "NoUPComps")
    assert count.text == "4" and info.find(ns + "LblUPComp5") is None
    price = Decimal(item.findtext(ns + "UP"))
    assert total(item) == price
    yield "original", None, "-"
    first = item.find(ns + "UPComp1")
    extra = ET.Element(ns + "UPComp5")
    extra.text, first.text = first.text, "0.000"
    item.find(ns + "UPComp4").addnext(extra)
    assert total(item) == price
    yield "unlabelled", extra, "item.component-label"
    count.text = "5"
    label = ET.Element(ns + "LblUPComp5", Type="Unknown")
    label.text = "Extra"
    info.find(ns + "LblUPComp4").addnext(label)
    yield "unknown", None, "-"


def subitems(tree):
    # BVBS 52, position ID0F9802D8. The subitem has its own unit price.
    part = tree.find(".//{*}Item[@ID='ID0F9802D8']/{*}SubDescr")
    ns = f"{{{ET.QName(part).namespace}}}"
    for field in ("UPSpec", "UPBkdn"):
        ET.SubElement(part, ns + field).text = "Yes"
    ET.SubElement(part, ns + "UP").text = "10.000"
    ET.SubElement(part, ns + "UPComp1").text = "6.000"
    second = ET.SubElement(part, ns + "UPComp2")
    second.text = "4.000"
    assert total(part) == Decimal("10.000")
    yield "sub", None, "-"
    second.text = "4.001"
    assert total(part) == Decimal("10.001")
    yield "sub-sum", part, "item.price-components"
    second.text = "0.000"
    extra = ET.SubElement(part, ns + "UPComp5")
    extra.text = "4.000"
    assert total(part) == Decimal("10.000")
    yield "sub-unlabelled", extra, "item.component-label"


def inputs(root):
    folder = root / "awards"
    for key, _, _, schema, *_ in rows(folder / "cases.tsv"):
        if key not in {"gaeb-2", "gaeb-12", "gaeb-22"}:
            continue
        path = folder / f"{key}-1.X86"
        tree = xml(path.read_bytes())
        version = tree.findtext("{*}GAEBInfo/{*}Version")
        yield schema, version, tree, items(tree)
        if version != "3.2":
            tree = xml(upgrade(folder / "bvbs52-0-1.X86", path))
            yield schema, version, tree, subitems(tree)


def run(root, verdicts):
    out = root / "price_breakdown"
    out.mkdir(exist_ok=True)
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for xsd, version, tree, cases in inputs(root):
            for name, node, code in cases:
                raw = ET.tostring(tree, encoding="utf-8")
                path = out / f"{version}-{name}.X86"
                path.write_bytes(raw)
                site = "-" if node is None else locations(raw, tree)[node]
                print(
                    xsd, path, version, "86", "Award", code, site, sep="\t", file=stream
                )
    assert verdicts(root, manifest) == ["valid"] * 15


def check(root):
    cases = list(rows(root / "price_breakdown/cases.tsv"))
    assert len(cases) == 15
    for xsd, group in groupby(cases, lambda r: r[0]):
        schema = gaeb.Schema(Path(xsd))
        for _, path, _, _, _, code, site in group:
            doc = gaeb.Document(Path(path).read_bytes())
            assert not schema.validate(doc), path
            errors = [(d.code, f"{d.line}:{d.column}") for d in doc.check_rules()]
            expected = [] if code == "-" else [(code, site)]
            assert errors == expected, (path, errors, expected)
