from decimal import Decimal
from itertools import chain, permutations, product
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET

MISSING = {"missing-project", "wrong-project"}
CASES = MISSING | {"native", "project"}


def parse(path):
    return ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))


def add(parent, name, value=None, **attributes):
    ns = ET.QName(parent).namespace
    node = ET.SubElement(parent, f"{{{ns}}}{name}", **attributes)
    node.text = value
    return node


def embedded(header, phase, source, prefix):
    tree = parse(header)
    ns = ET.QName(tree.getroot()).namespace

    award = parse(source).find("{*}Award")
    bill = award.find("{*}BoQ")
    old = ET.QName(bill).namespace
    bill = ET.fromstring(ET.tostring(bill).replace(old.encode(), ns.encode(), 1))
    costs = tree.find("{*}ElementalCosting")
    costs.find("{*}DP").addnext(bill)
    currency = award.findtext("{*}AwardInfo/{*}Cur")
    assert currency == "EUR"
    add(costs.find("{*}ECInfo"), "Cur", currency)

    # GAEB 3.3/3.4 §§10.1–2, Lib5x tgBoQItemRef: local IDs, explicit full portions.
    body = costs.find("{*}ECBody")
    for i, item in enumerate(bill.findall(".//{*}Itemlist/{*}Item"), 1):
        key = f"{prefix}_{i}"
        item.set("ID", key)
        element = add(body, "CostElement", ID=f"cost_{key}")
        if phase.endswith(".1"):
            element.set("ElePart", str(i))
        else:
            add(element, "EleNo", str(i))
        add(add(element, "Descr"), "span", item.findtext(".//{*}span"))
        add(element, "QU", item.findtext("{*}QU"))
        ref = add(add(element, "RefGroup"), "BoQItemRef", IDRef=key, Type="base")
        add(ref, "Portion", "100")
    return tree


def add_cost(parent, phase, item, group, i):
    part = item.attrib["RNoPart"]
    element = add(parent, "CostElement", ID=f"part_{i}")
    if phase.endswith(".1"):
        element.set("ElePart", part)
    else:
        add(element, "EleNo", f"{group}.{part}")
    add(add(element, "Descr"), "span", item.findtext(".//{*}span"))
    fields = ("Qty", "QU", "UP") if i % 2 == 0 else ("QU", "IT")
    for field in fields:
        value = item.findtext("{*}" + field)
        assert value is not None
        add(element, field, value)
    return element


# GAEB 3.3 p. 75 and 3.4 p. 76, §§10.1–2: ElePart is relative, EleNo complete.
def native(header, phase, source, kind):
    tree = parse(header)
    costs = tree.find("{*}ElementalCosting")
    bill = parse(source).find("{*}Award/{*}BoQ")
    name = bill.findtext("{*}BoQInfo/{*}Name")
    (section,) = bill.findall("{*}BoQBody/{*}BoQCtgy")
    level = section.attrib["RNoPart"]
    group = "314" if kind == "project" else level
    add(costs.find("{*}ECInfo"), "Cur", "EUR")
    root = costs.find("{*}ECBody")
    container = "ECCtgy" if phase.startswith("50") else "CostElement"
    parent = add(root, container, ID="group")
    if phase.endswith(".1"):
        parent.set("ElePart", group)
    else:
        add(parent, "EleNo", "300")
    add(add(parent, "Descr"), "span", section.findtext("{*}LblTx/{*}p/{*}span"))
    if container == "ECCtgy":
        parent = add(parent, "ECBody")
    else:
        add(parent, "QU", "St")
    for i, item in enumerate(section.findall("{*}BoQBody/{*}Itemlist/{*}Item")):
        part = item.attrib["RNoPart"]
        element = add_cost(parent, phase, item, group, i)
        if phase.startswith("51") and not (i == 0 and kind == "missing-project"):
            # Lib5x tgProjectBoQItemRef identifies a position in a named external bill.
            ref = add(add(element, "RefGroup"), "ProjectBoQItemRef")
            add(ref, "BoQName", "Other" if i == 0 and kind == "wrong-project" else name)
            add(ref, "BoQItemRNo", f"{level}.{part}")
    return tree


def variants(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        if kind != "valid" or phase not in {"50.1", "50.2", "51.1", "51.2"}:
            continue
        source = root / (
            "ava/reconcile.X86"
            if phase.startswith("51")
            else "files/sortsys/sortsys.x86"
        )
        target = root / "generated" / f"{version}-{phase}-embedded.xml"
        embedded(path, phase, source, f"lv{version}_{phase}").write(
            target, encoding="utf-8"
        )
        yield xsd, target, version, phase, family, "embedded"
        for case in sorted(CASES) if phase.startswith("51") else ("native",):
            target = root / "generated" / f"{version}-{phase}-{case}.xml"
            native(path, phase, source, case).write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, case


def inputs(rows):
    for _, path, _, phase, _, kind, valid in rows:
        if kind not in CASES | {"reconcile", "embedded"} and not (
            path.parent.name == "sortsys" and phase in {"52", "86"}
        ):
            continue
        assert valid
        changed = kind == "reconcile" or phase.startswith("51")
        yield path, phase, int(changed), kind


def comparisons(rows):
    embedded, native, links, bills = [], [], [], []
    for entry in inputs(rows):
        _, phase, _, kind = entry
        if kind not in CASES:
            embedded.append(entry)
        if kind == "native":
            native.append(entry)
        if kind in CASES and phase.startswith("51"):
            links.append(entry)
        if phase in {"52", "86"}:
            bills.append(entry)
    assert (len(embedded), len(native), len(links), len(bills)) == (11, 8, 16, 3)
    return chain(
        permutations(embedded, 2),
        permutations(native, 2),
        product(links, bills),
        product(bills, links),
    )


def references(root, rows):
    with (root / "reconcile.tsv").open("w", encoding="utf-8") as out:
        for (left, a, i, x), (right, b, j, y) in comparisons(rows):
            if a == b == "86":
                continue
            expected = (
                "bill.reference"
                if x in MISSING or y in MISSING
                else root / "ava" / f"reconcile-{i}{j}.tsv"
            )
            print(left, right, expected, sep="\t", file=out)


def check_row(row, line, pair):
    path, item, index, *amounts = line.split("\t")
    assert (row.categories, row.item, row.index) == (
        path.split("."),
        item,
        index or None,
    )
    values = row.left, row.right, row.difference
    for actual, amount in zip(values, amounts, strict=True):
        if amount == "-":
            assert actual is None, (pair, line)
        else:
            assert isinstance(actual, Decimal) and actual == Decimal(amount), (
                pair,
                line,
            )


def check(root):
    pairs = (root / "reconcile.tsv").read_text(encoding="utf-8").splitlines()
    assert len(pairs) == 260
    rejected = 0
    for pair in pairs:
        source, target, table = pair.split("\t")
        left = gaeb.Document(Path(source).read_bytes())
        right = gaeb.Document(Path(target).read_bytes())
        if table == "bill.reference":
            try:
                left.reconcile_items(right)
            except ValueError as error:
                assert str(error).startswith(f"{table} at "), pair
                rejected += 1
                continue
            raise AssertionError(pair)
        expected = Path(table).read_text(encoding="utf-8").splitlines()
        assert expected
        for row, line in zip(left.reconcile_items(right), expected, strict=True):
            check_row(row, line, pair)
    assert rejected == 48
    print(
        len(pairs) - rejected,
        "X50–X52 and X86 comparisons checked against gaebboss-core",
    )
    print(rejected, "missing or mismatched project references rejected")
