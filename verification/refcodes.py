"""Independent checks for references and hierarchy in Award bills."""

from collections import defaultdict

import surcharges
from lxml import etree as ET

PHASES = {"52", "80", "81", "82", "83", "85", "86", "87", "88"} | {
    "83Z",
    "84Z",
    "86ZR",
    "86ZE",
}


def number(node, name):
    try:
        return int(node.findtext(name, ""))
    except ValueError:
        return None


# GAEB 3.1 §§2.7.2.1, 2.7.5.2 and 3.2–3.4 §§4.2.1, 4.5.2.
def hierarchy(bill, ns, version):
    levels = [
        row.findtext(ns + "Type") for row in bill.findall(f"{ns}BoQInfo/{ns}BoQBkdn")
    ]
    readable = levels and set(levels) <= {"Lot", "BoQLevel", "Item", "Index"}
    limit = levels.count("Lot") + levels.count("BoQLevel")
    groups = defaultdict(list)
    for node in bill.iter(ns + "BoQCtgy", ns + "Item", ns + "MarkupItem"):
        if node.tag == ns + "BoQCtgy":
            scope = 1 + sum(1 for _ in node.iterancestors(node.tag))
            if readable and scope > limit:
                yield node, "oz.depth"
            group_tag, serial_tag = "ALNBGroupNo", "ALNBSerNo"
        else:
            scope = node.getparent()
            group_tag, serial_tag = "ALNGroupNo", "ALNSerNo"
        group = number(node, ns + group_tag)
        serial = number(node, ns + serial_tag)
        if group is not None and serial is not None:
            groups[scope, group].append((node, serial == 0))
    for members in groups.values():
        for member in orphans(members, version):
            yield member, "oz.alternative"


def orphans(members, version):
    base_seen = alternative_seen = False
    for node, is_base in members:
        if (is_base and alternative_seen) or (not is_base and not base_seen):
            yield node
        base_seen |= is_base
        alternative_seen |= not is_base
    # 3.1 says "kann", later editions say "muss".
    if not alternative_seen and version != "3.1":
        yield from (node for node, _ in members)


# GAEB 3.1 §§2.7.4.2, 2.7.4.4, 2.7.5.3 and 3.2–3.4 §§4.4.2, 4.4.4.
def provisional(bill, ns, version):
    if version == "3.1":
        modes = [
            p
            for p in bill.iter(ns + "Provis")
            if p.text in {"WithTotal", "WithoutTotal"}
        ]
        for mode in modes[1:]:
            if mode.text != modes[0].text:
                yield mode, "bill.provisional-total"


def subnumbers(bill, ns):
    for item in bill.iter(ns + "Item"):
        if item.find(ns + "RefRNo") is None:
            for i, part in enumerate(item.findall(ns + "SubDescr"), 1):
                n = number(part, ns + "SubDNo")
                if n is not None and n >= 0 and n != i:
                    yield part.find(ns + "SubDNo"), "item.sub-number"


# GAEB 3.1 §§2.7.4.3, 5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3.
def descriptions(bill, ns):
    seen, earlier = set(), set()
    for node in bill.iter(ns + "PerfDescr", ns + "RefPerfNo"):
        if node.tag == ns + "RefPerfNo":
            if node.get("IDRef", "").strip() not in earlier:
                yield node, "ref.performance"
            continue
        number_id = number(node, ns + "PerfNo")
        if number_id is not None and number_id in seen:
            yield node, "ref.performance"
        seen.add(number_id)
        if node.get("ID"):
            earlier.add(node.get("ID").strip())


# GAEB 3.2–3.4 §4.5.6 and tgItem/RefBaseItem.
def holdouts(bill, ns):
    def unit(node):
        value = node.findtext(ns + "QU")
        return value and value.translate(str.maketrans("\n\r\t", "   "))

    bases = {
        node.get("ID").strip(): unit(node)
        for node in bill.iter(ns + "Item")
        if node.get("ID") and node.findtext(ns + "HoldOutType") == "BaseUseItem"
    }
    for link in bill.iter(ns + "RefBaseItem"):
        source = link.getparent()
        role = source.findtext(ns + "HoldOutType")
        key = link.get("IDRef", "").strip()
        if role == "BaseUseItem" or key not in bases:
            yield link, "ref.base-use"
        elif role == "ExtUseItem" and unit(source) != bases[key]:
            yield link, "ref.use-unit"


# GAEB 3.1 §2.7.4.4, 3.2–3.4 §4.4.4 and tgMarkupSubQty/RefItem.
def references(bill, ns):
    items = {n.get("ID").strip() for n in bill.iter(ns + "Item") if n.get("ID")}
    for link in bill.iter(ns + "RefItem"):
        if link.get("IDRef", "").strip() not in items:
            yield link, "ref.item"
    bases = {}
    for node in bill.iter(ns + "Item", ns + "MarkupItem"):
        unit = node.findtext(ns + "QU")
        link = node.find(ns + "RefRNo")
        if link is not None:
            ref = link.get("IDRef", "").strip()
            if ref not in bases or bases[ref] != unit:
                yield link, "ref.repetition"
        elif (
            node.tag == ns + "Item"
            and node.get("ID")
            and node.findtext(ns + "RefDescr") == "Ref"
        ):
            bases[node.get("ID").strip()] = unit


# BoQInfo 9–10, GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3.
def components(bill, ns, phase):
    info = bill.find(ns + "BoQInfo")
    if info is None or phase not in {"80", "81", "82", "83", "85", "86"}:
        return
    labels = sum(info.find(ns + f"LblUPComp{i}") is not None for i in range(1, 7))
    count = number(info, ns + "NoUPComps")
    if count is None:
        if labels or bill.find(f".//{ns}UPBkdn[.='Yes']") is not None:
            yield info, "boq.components"
    elif labels != count:
        yield info, "boq.components"


# GAEB 3.1 §2.8.2.1, 3.2 §4.6.4 and 3.3/3.4 §4.6.5 (mandatory category).
def component_labels(bill, ns, version):
    info = bill.find(ns + "BoQInfo")
    if version in {"3.1", "3.2"} and bill.find(f"{ns}BoQInfo/{ns}NoUPComps") is None:
        return
    for i in range(1, 7):
        if info is None or info.find(ns + f"LblUPComp{i}") is None:
            for node in bill.iter(ns + f"UPComp{i}"):
                if node.getparent().tag in {ns + "Item", ns + "SubDescr"}:
                    yield node, "item.component-label"


# GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQBody 1 and LotGrp 1.
def lots(bill, ns):
    ids = set()
    if bill.findtext(f"{ns}BoQInfo/{ns}BoQBkdn/{ns}Type") == "Lot":
        ids = {
            n.get("ID").strip()
            for n in bill.findall(f"{ns}BoQBody/{ns}BoQCtgy")
            if n.get("ID")
        }
    for group in bill.findall(ns + "LotGrp"):
        if not ids:
            yield "oz.lot-group"
        for link in group.findall(ns + "RefLotNo"):
            if link.get("IDRef", "").strip() not in ids:
                yield "ref.lot"
    for link in bill.getparent().findall(f"{ns}WgChange/{ns}RefLotNo"):
        if link.get("IDRef", "").strip() not in ids:
            yield "ref.lot"


# BoQBkdn 1, GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3.
def labels(bill, ns, phase):
    if phase not in {"80", "81", "82", "83", "84", "85", "86"}:
        return
    for part in bill.findall(f"{ns}BoQInfo/{ns}BoQBkdn"):
        if (
            part.findtext(ns + "Type") in {"Lot", "Index", "Item"}
            and part.find(ns + "LblBoQBkdn") is not None
        ):
            yield "boq.label"


def codes(tree, version, phase):
    for bill in tree.findall("{*}Award/{*}BoQ"):
        ns = f"{{{ET.QName(bill).namespace}}}"
        yield from labels(bill, ns, phase)
        markups = list(surcharges.codes(bill, ns, version, phase))
        if phase == "84":
            yield from (code for _, code in markups)
            continue
        by_node = defaultdict(list)
        for node, code in [
            *markups,
            *components(bill, ns, phase),
            *component_labels(bill, ns, version),
            *hierarchy(bill, ns, version),
            *descriptions(bill, ns),
            *provisional(bill, ns, version),
            *subnumbers(bill, ns),
            *references(bill, ns),
            *holdouts(bill, ns),
        ]:
            by_node[node].append(code)
        if by_node:
            for node in bill.iter():
                yield from by_node.get(node, ())
        yield from lots(bill, ns)


# GAEB 3.1 §2.8.1.1, 3.2–3.4 §4.6.1. MastMaintAgree allows both details.
def agreements(tree, version, phase):
    # tgAwardInfo has no SpecialType in 3.2–3.4 X86 and X87.
    has_type = (version == "3.1" and phase != "84") or phase in {
        "52",
        "80",
        "81",
        "82",
        "83",
    }
    for info in tree.findall("{*}Award/{*}AwardInfo"):
        kind = info.findtext("{*}SpecialType")
        missing = kind is None and has_type
        if (missing or kind == "MastAgree") and info.find("{*}MaintInfo") is not None:
            yield "award.maintenance"
        if (missing or kind == "Maint") and info.find("{*}MastAgrInfo") is not None:
            yield "award.framework"


def additional(path, version, phase, family, kind):
    if (
        family not in {"Award", "Invoice", "ElementalCosting"}
        or (family == "Award" and phase not in PHASES | {"84"})
        or kind.startswith("req-use-")
        or kind in surcharges.EXPECTED
        or kind in {"truncated", "entity", "utf8"}
    ):
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    if family != "Award":
        ns = f"{{{ET.QName(tree.getroot()).namespace}}}"
        for bill in tree.findall(f"{ns}{family}/{ns}BoQ"):
            yield from (code for _, code in holdouts(bill, ns))
        return
    if not kind.startswith("req-"):
        yield from agreements(tree, version, phase)
    yield from codes(tree, version, phase)
