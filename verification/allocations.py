"""Item 6, GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3."""

from copy import deepcopy
from decimal import Decimal

from lxml import etree as ET

PHASES = {"80", "81", "82", "83", "84", "85", "86"}
CASES = {
    "split-absolute": (("0.100", "0.200", "2.700"), True),
    "split-short": (("1.000", "1.999"), False),
    "split-excess": (("3.001",), False),
    "split-percent": (("33.35%", "33.35%", "33.30%"), True),
    "split-percent-short": (("25.00%", "74.99%"), False),
    "split-mixed": (("25.00%", "0.750", "50.00%"), True),
    "split-mixed-excess": (("1.500", "50.01%"), False),
    "split-precision": (("49.999999%", "1.500"), False),
}
EXPECTED = {
    name: [] if valid else ["item.split-total"] for name, (_, valid) in CASES.items()
}


def branch(item, phase):
    portions = item.findall("{*}QtySplit")
    total = item.findtext("{*}Qty")
    if phase not in PHASES or not portions or total is None:
        return
    quantity = Decimal(total)
    assigned = Decimal(0)
    for part in portions:
        amount = part.findtext("{*}Qty")
        percent = part.findtext("{*}QtyPcnt")
        if (amount is None) == (percent is None):
            return
        assigned += (
            Decimal(amount) if amount is not None else quantity * Decimal(percent) / 100
        )
    if assigned != quantity:
        yield "item.split-total"


def foreign(path, phase):
    if phase not in PHASES:
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    for item in tree.findall(".//{*}Itemlist/{*}Item"):
        yield from branch(item, phase)


def template(source, header):
    tree = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
    if header != source:
        target = ET.parse(header, ET.XMLParser(no_network=True, resolve_entities=False))
        for tag in ("Version", "VersDate"):
            name = "{*}GAEBInfo/{*}" + tag
            tree.find(name).text = target.findtext(name)
        old = ET.QName(tree.getroot()).namespace
        new = ET.QName(target.getroot()).namespace
        tree = ET.fromstring(
            ET.tostring(tree).replace(old.encode(), new.encode(), 1)
        ).getroottree()
    for text in tree.findall("{*}Award/{*}AddText"):
        text.getparent().remove(text)
    samples = tree.findall(".//{*}Itemlist/{*}Item/{*}QtySplit")
    item = next(
        i
        for i in tree.findall(".//{*}Itemlist/{*}Item")
        if i.findtext("{*}Qty") == "3.000"
        and i.find("{*}CtlgAssign") is None
        and i.find("{*}ALNGroupNo") is None
    )
    for level in list(item.iterancestors("{*}BoQCtgy")):
        level.getparent()[:] = [level]
    item.getparent()[:] = [item]
    return tree, samples


def example(tree, samples, name):
    trial = deepcopy(tree)
    item = trial.find(".//{*}Itemlist/{*}Item")
    qty = item.find("{*}Qty")
    for sample, value in zip(samples, CASES[name][0], strict=False):
        part = deepcopy(sample)
        field = "QtyPcnt" if value.endswith("%") else "Qty"
        part[0].tag = f"{{{ET.QName(item).namespace}}}{field}"
        part[0].text = value.rstrip("%")
        qty.addnext(part)
        qty = part
    assert list(branch(item, "86")) == EXPECTED[name]
    return trial


def variants(cases, root):
    sources = {
        path.parent.name: path
        for _, path, _, phase, _, kind in cases
        if kind == "foreign"
        and phase == "86"
        and (path.parent.name != "42" or path.stem.endswith("-001"))
    }
    archives = {"3.1": "42", "3.2": "68", "3.3": "49", "3.4": "49"}
    for xsd, path, version, phase, family, kind in cases:
        source = sources[archives[version]]
        if path != source and not (version == "3.4" and kind == "rounding"):
            continue
        tree, samples = template(source, path)
        for name in CASES:
            if version == "3.1" and name == "split-precision":
                continue
            target = root / "generated" / f"{version}-{name}.xml"
            example(tree, samples, name).write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, name
