from decimal import Decimal
from itertools import permutations
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET


def parse(path):
    return ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))


def embedded(header, phase, source, prefix):
    tree = parse(header)
    ns = ET.QName(tree.getroot()).namespace

    def add(parent, name, value=None, **attributes):
        node = ET.SubElement(parent, f"{{{ns}}}{name}", **attributes)
        node.text = value
        return node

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


def references(root, rows):
    inputs = []
    for _, path, _, phase, _, kind, valid in rows:
        if kind in {"reconcile", "embedded"} or (
            path.parent.name == "sortsys" and phase in {"52", "86"}
        ):
            assert valid
            changed = kind == "reconcile" or phase.startswith("51")
            inputs.append((path, phase, int(changed)))
    assert len(inputs) == 11
    with (root / "reconcile.tsv").open("w", encoding="utf-8") as out:
        for (left, a, i), (right, b, j) in permutations(inputs, 2):
            if a == b == "86":
                continue
            print(
                left, right, root / "ava" / f"reconcile-{i}{j}.tsv", sep="\t", file=out
            )


def check(root):
    pairs = (root / "reconcile.tsv").read_text(encoding="utf-8").splitlines()
    assert len(pairs) == 108
    for pair in pairs:
        source, target, table = pair.split("\t")
        left = gaeb.Document(Path(source).read_bytes())
        right = gaeb.Document(Path(target).read_bytes())
        expected = Path(table).read_text(encoding="utf-8").splitlines()
        assert expected
        for row, line in zip(left.reconcile_items(right), expected, strict=True):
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
    print(len(pairs), "X50–X52 and X86 comparisons checked against gaebboss-core")
