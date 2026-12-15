"""GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1, tgBoQBkdn/Num and Alignment."""

from copy import deepcopy

from lxml import etree as ET

# Colons separate the position number from the optional index.
POSITIONS = {
    "position-width": (["1234567"], ["oz.position-width"]),
    "position-digit": (["A1"], ["oz.position-characters"]),
    "position-legacy-index-valid": (["1:1"], []),
    "position-legacy-index-invalid": (["1:A"], ["oz.position-index"]),
    "position-no-index": (["1:A"], ["oz.position-index"]),
    "position-numeric": (["0", "9", "10", "999999"], []),
    "position-order": (["10", "9"], ["oz.order"]),
    "position-duplicate": ([" 10 ", "000010"], ["oz.duplicate"]),
    "position-reused": (["1", "2", "1"], ["oz.duplicate", "oz.order"]),
    "position-index": (["1", "1:0", "1:Z", "1:_", "1:a", "2"], []),
    "position-index-order": (["1:a", "1:_"], ["oz.order"]),
    "position-index-duplicate": (["1:A", "01:A"], ["oz.duplicate"]),
    "position-alpha": (["01", "1", "A", "A1", "_1", "a"], []),
    "position-alpha-order": (["A1", "A"], ["oz.order"]),
    "position-alpha-right": (["Z", "A1"], []),
    "position-alpha-left": (["Z", "A1"], ["oz.order"]),
}
# GAEB 3.1 §§2.7.2.3, 2.7.3.4 and 3.2–3.4 §§4.2.3, 4.3.4.
GROUPS = {
    "position-groups": (("9", "10"), []),
    "position-group-order": (("10", "9"), ["oz.order"]),
    "position-group-duplicate": (
        ("1", "01"),
        ["oz.category-duplicate", "oz.duplicate"],
    ),
    "position-group-same": (("1", "1"), ["oz.category-duplicate"]),
    "position-group-repeated": (("1", "1"), ["oz.category-duplicate"]),
    "position-group-alpha": (("01", "1"), []),
    "position-group-parents": (("1", "2"), []),
    "position-group-short": (("1", "2"), []),
}
CASES = {
    **{test: codes for test, (_, codes) in GROUPS.items()},
    **{test: codes for test, (_, codes) in POSITIONS.items()},
    "category-underscore": ["oz.category-characters"],
    "category-alpha-zero": [],
    "category-width": ["oz.category-width"],
    "category-digit": ["oz.category-digits"],
    "category-padding": [],
    "category-zero": [],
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
    if kind == "position-no-index":
        index = []
    if kind == "oz-width":
        item = [("Item", 7)]
    if kind == "oz-depth":
        hierarchy.append(("BoQLevel", 1))
        index = []
    if kind == "oz-lot":
        hierarchy[1] = ("Lot", 2)
    if kind == "oz-item":
        item = [("Item", 4), ("Item", 3)]
        index = []
    if kind == "oz-index":
        index = [("Index", 2)]
        item = [("Item", 5)]
    return [*hierarchy, *item, *index]


def attributes(kind, role, pos):
    if role == "BoQLevel" and kind == "position-group-alpha":
        return "No", "left"
    if role == "Item" and kind.startswith("position-alpha"):
        return "No", "right" if kind.endswith("-right") else "left"
    if role == "Index":
        numeric = (
            "Yes"
            if kind == "oz-numeric" or kind.startswith("position-legacy-")
            else "No"
        )
        return numeric, "right" if kind == "oz-alignment" else "left"
    if pos == 0 and kind in ("category-underscore", "category-alpha-zero"):
        return "No", None
    return "Yes", None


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
        numeric, alignment = attributes(kind, role, pos)
        ET.SubElement(node, f"{{{ns}}}Num").text = numeric
        if alignment:
            ET.SubElement(node, f"{{{ns}}}Alignment").text = alignment
        info.insert(start + pos, node)


def supported(version):
    for test in CASES:
        if test.startswith("position-legacy-") and version != "3.1":
            continue
        if test == "position-group-duplicate" and version == "3.2":
            continue
        if test == "oz-numeric" and version == "3.1":
            continue
        if test == "oz-alignment" and version != "3.2":
            continue
        yield test


def position_list(tree, test):
    first = tree.find(".//{*}Itemlist/{*}Item")
    for level in first.iterancestors("{*}BoQCtgy"):
        level.getparent()[:] = [level]
        level.set("RNoPart", "1")
    items = first.getparent()
    items[:] = []
    numbers = POSITIONS.get(test, (["1"], []))[0]
    for i, value in enumerate(numbers, 1):
        item = deepcopy(first)
        number, _, index = value.partition(":")
        item.set("ID", "ozTest" if i == len(numbers) else f"oz{i}")
        item.set("RNoPart", number)
        if index:
            item.set("RNoIndex", index)
        items.append(item)
    if test in GROUPS:
        siblings(items, test)


def siblings(items, test):
    left, right = GROUPS[test][0]
    group = next(items.iterancestors("{*}BoQCtgy"))
    if test in {"position-group-parents", "position-group-short"}:
        group = next(group.iterancestors("{*}BoQCtgy"))
    earlier = deepcopy(group)
    earlier.set("ID", "priorGroup")
    for i, node in enumerate(earlier.xpath(".//*[@ID]")):
        node.set("ID", f"prior{i}")
    earlier.set("RNoPart", left)
    group.set("RNoPart", right)
    group.set("ID", "ozGroup")
    group.addprevious(earlier)
    if test == "position-group-same":
        items.find("{*}Item").set("RNoPart", "2")
    if test == "position-group-short":
        earlier.find("{*}BoQBody")[:] = [earlier.find(".//{*}Itemlist")]
    if test == "position-group-repeated":
        earlier.find("{*}BoQBody")[:] = []
        middle = deepcopy(earlier)
        middle.set("ID", "middleGroup")
        middle.set("RNoPart", "2")
        group.addprevious(middle)


def example(tree, test):
    copy = deepcopy(tree)
    position_list(copy, test)
    info = copy.find(".//{*}BoQInfo")
    replace(info, test)
    values = {
        "category-underscore": "_",
        "category-alpha-zero": "0",
        "category-digit": "A",
        "category-width": "12",
        "category-padding": "01",
        "category-zero": "0",
    }
    if test in values:
        copy.find(".//{*}BoQCtgy").set("RNoPart", values[test])
    if test == "category-padding":
        levels = info.findall("{*}BoQBkdn")
        levels[0].find("{*}Length").text = "2"
        levels[-2].find("{*}Length").text = "5"
    return copy


def variants(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        if kind == "cost-separate":
            # GAEB 3.3/3.4 §§4.2.1, 10.1–2, Lib5x tgElementalCosting.
            # Both bills may use the same OZ. Repeat one within the second bill.
            tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
            _, bill = tree.findall("{*}ElementalCosting/{*}BoQ")
            items = bill.find(".//{*}Itemlist")
            items[-1].set("ID", "ozTest")
            items[-1].set("RNoPart", items[-2].get("RNoPart"))
            target = root / "generated" / f"{version}-{phase}-position-duplicate.xml"
            tree.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, "position-duplicate"
            continue
        if kind != "rounding" and not (kind == "lump-implicit" and version == "3.1"):
            continue
        tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
        for test in supported(version):
            target = root / "generated" / f"{version}-{test}.xml"
            example(tree, test).write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, test


def breakdowns(path):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    for bill in tree.findall("*/{*}BoQ"):
        info = bill.find("{*}BoQInfo")
        owner = bill if info is None else info
        levels = owner.findall("{*}BoQBkdn")
        if levels:
            yield bill, levels


def missing(path, family):
    if family == "Order":
        return
    for _, levels in breakdowns(path):
        if all(level.findtext("{*}Type") != "Item" for level in levels):
            yield "oz.item"


def additional(doc, kind, version):
    if kind == "category-alpha-zero" and version != "3.1":
        yield "oz.category-zero"
    if kind == "category-padding" and version == "3.2":
        yield "oz.leading-zero"
    if kind in {"foreign", "free"} or kind.startswith(("pair-", "key-")):
        yield from imported_numbers(doc, version)
    if kind == "pair-order":
        yield "oz.order"


# Only GAEB 3.2 §4.2.1 bans leading zeros on numeric hierarchy levels.
def imported_numbers(doc, version):
    for bill, mask in breakdowns(doc):
        for node in bill.findall(".//{*}BoQCtgy"):
            level = mask[len(list(node.iterancestors("{*}BoQCtgy")))]
            part = node.get("RNoPart")
            if len(part) > int(level.findtext("{*}Length")):
                yield "oz.category-width"
            if (
                version == "3.2"
                and level.findtext("{*}Num") == "Yes"
                and part != str(int(part))
            ):
                yield "oz.leading-zero"
        if not any(level.findtext("{*}Type") == "Index" for level in mask):
            for _ in bill.findall(".//{*}Itemlist/*[@RNoIndex]"):
                yield "oz.position-index"


def location(xml, kind, code):
    if code == "oz.category-duplicate":
        tag = '<BoQCtgy ID="ozGroup"'
    elif kind.startswith("category-"):
        tag = "<BoQCtgy "
    elif kind.startswith("position-"):
        tag = '<Item ID="ozTest"'
    else:
        tag = "<BoQInfo>"
    prefix = xml[: xml.index(tag)]
    return prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1
