"""GAEB 3.2 §10.2, 3.3/3.4 §10.3.2 and Lib5x tgBoQInfo/tgItem."""

from copy import deepcopy

from lxml import etree as ET

EMBEDDED = {"50.1", "50.2", "51.1", "51.2"}
PHASES = {"52", "80", *EMBEDDED}
FIELDS = {
    "cost-description": "CostDescription",
    "cost-unit": "CostTypeUnit",
    "cost-markup": "Markup",
}
EXPECTED = {
    "cost-valid": [],
    "cost-inherit": [],
    "cost-duplicate": ["cost.key-duplicate"],
    "cost-unknown": ["cost.key-missing"],
    "cost-description": ["cost.description"],
    "cost-unit": ["cost.unit"],
    "cost-markup": ["cost.markup"],
    "cost-separate": [],
    "cost-cross": ["cost.key-missing"],
}


def additional(path, phase, kind):
    if phase not in PHASES or kind not in {"branch", "lexical", "foreign"}:
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    for bill in tree.findall("*/{*}BoQ"):
        types = bill.findall("{*}BoQInfo/{*}CostType")
        for entry in types:
            label = entry.find("{*}CostDescription")
            if label is None or not any(t.strip() for t in label.itertext()):
                yield "cost.description"
        keys = {entry.get("Key") for entry in types}
        for approach in bill.findall(".//{*}Item/{*}CostApproach"):
            if approach.get("Key") not in keys:
                yield "cost.key-missing"


def template(path, source):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    old = ET.QName(source).namespace
    ns = ET.QName(tree.getroot()).namespace
    bill = ET.fromstring(ET.tostring(source).replace(old.encode(), ns.encode(), 1))
    tree.find("*/{*}DP").addnext(bill)
    # Numeric category parts in 3.2 must not have leading zeros (§4.2.1).
    for category in bill.findall(".//{*}BoQCtgy"):
        category.set("RNoPart", str(int(category.get("RNoPart"))))
    add_wages(bill)
    return tree


def add_wages(bill):
    ns = ET.QName(bill).namespace
    info = bill.find("{*}BoQInfo")
    primary = ET.SubElement(info, f"{{{ns}}}CostType", Key="Lohn")
    label = ET.SubElement(primary, f"{{{ns}}}CostDescription")
    ET.SubElement(label, f"{{{ns}}}span").text = "Stundenlohn"
    ET.SubElement(primary, f"{{{ns}}}CostTypeUnit").text = "h"
    ET.SubElement(primary, f"{{{ns}}}Markup").text = "0"


def example(tree, name):
    trial = deepcopy(tree)
    bill = trial.find("*/{*}BoQ")
    primary = bill.find("{*}BoQInfo/{*}CostType")
    approach = bill.find(".//{*}Item/{*}CostApproach")
    if name in FIELDS:
        primary.remove(primary.find("{*}" + FIELDS[name]))
    elif name == "cost-duplicate":
        primary.addnext(deepcopy(primary))
    elif name == "cost-unknown":
        approach.set("Key", "Material")
    elif name == "cost-inherit":
        approach.remove(approach.find("{*}CostApproachQU"))
    elif name in {"cost-separate", "cost-cross"}:
        other = deepcopy(bill)
        for node in other.iter():
            if node.get("ID"):
                node.set("ID", "other_" + node.get("ID"))
        bill.addnext(other)
        if name == "cost-cross":
            primary.set("Key", "Material")
            for entry in bill.findall(".//{*}CostApproach"):
                entry.set("Key", "Material")
            other.find(".//{*}CostApproach").set("Key", "Material")
    return trial


def variants(cases, root):
    original = root / "files" / "sortsys" / "sortsys.x52"
    tree = ET.parse(original, ET.XMLParser(no_network=True, resolve_entities=False))
    source = tree.find("{*}Award/{*}BoQ")
    for schema, path, version, phase, family, kind in cases:
        if kind != "valid" or phase not in PHASES:
            continue
        base = template(path, source)
        for name in EXPECTED:
            if (phase in EMBEDDED) != (name in {"cost-separate", "cost-cross"}):
                continue
            target = root / "generated" / f"{version}-{phase}-{name}.xml"
            example(base, name).write(target, encoding="utf-8")
            yield schema, target, version, phase, family, name


def location(xml, kind):
    tag = (
        '<CostApproach Key="Material"'
        if kind in {"cost-cross", "cost-unknown"}
        else "<CostType "
    )
    prefix = xml[: xml.rindex(tag)]
    return prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1
