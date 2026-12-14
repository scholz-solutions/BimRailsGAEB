"""GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1. Isolate OZ layout violations."""

from copy import deepcopy

from lxml import etree as ET

CASES = {
    "oz-boundary": [],
    "oz-width": ["oz.width"],
    "oz-depth": ["oz.depth"],
    "oz-lot": ["oz.lot"],
    "oz-item": ["oz.item"],
    "oz-index": ["oz.index"],
    "oz-numeric": ["oz.index-numeric"],
    "oz-alignment": ["oz.index-alignment"],
}


def mask(kind):
    hierarchy = [
        ("BoQLevel", 1),
        ("BoQLevel", 2),
        ("BoQLevel", 2),
        ("BoQLevel", 1),
        ("BoQLevel", 1),
    ]
    item = [("Item", 6)]
    index = [("Index", 1)]
    if kind == "oz-width":
        item = [("Item", 7)]
    if kind == "oz-depth":
        hierarchy.append(("BoQLevel", 1))
        index = []
    if kind == "oz-lot":
        hierarchy[1] = ("Lot", 1)
    if kind == "oz-item":
        item = [("Item", 4), ("Item", 3)]
        index = []
    if kind == "oz-index":
        index = [("Index", 2)]
        item = [("Item", 5)]
    return [*hierarchy, *item, *index]


def replace(info, kind):
    ns = ET.QName(info).namespace
    original = info.findall("{*}BoQBkdn")
    start = info.index(original[0])
    for old in original:
        info.remove(old)
    for pos, (role, width) in enumerate(mask(kind)):
        node = ET.Element(f"{{{ns}}}BoQBkdn")
        ET.SubElement(node, f"{{{ns}}}Type").text = role
        ET.SubElement(node, f"{{{ns}}}Length").text = str(width)
        numeric = role != "Index" or kind == "oz-numeric"
        ET.SubElement(node, f"{{{ns}}}Num").text = "Yes" if numeric else "No"
        if role == "Index":
            ET.SubElement(node, f"{{{ns}}}Alignment").text = (
                "right" if kind == "oz-alignment" else "left"
            )
        info.insert(start + pos, node)


def supported(version):
    for test in CASES:
        if test == "oz-numeric" and version == "3.1":
            continue
        if test == "oz-alignment" and version != "3.2":
            continue
        yield test


def variants(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        if kind != "rounding" and not (kind == "lump-implicit" and version == "3.1"):
            continue
        tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
        for test in supported(version):
            copy = deepcopy(tree)
            for level in copy.findall(".//{*}BoQCtgy"):
                level.set("RNoPart", str(int(level.get("RNoPart"))))
            replace(copy.find(".//{*}BoQInfo"), test)
            target = root / "generated" / f"{version}-{test}.xml"
            copy.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, test


def missing(path, family):
    if family != "Award":
        return []
    root = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    result = []
    for info in root.findall("{*}Award/{*}BoQ/{*}BoQInfo"):
        roles = [n.text for n in info.findall("{*}BoQBkdn/{*}Type")]
        if roles and "Item" not in roles:
            result.append("oz.item")
    return result
