"""GAEB 3.2–3.4 §§4.2.1, 4.3.4. Sortsys invoices with one and two sections."""

from copy import deepcopy
from pathlib import Path

from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import xml


def positions(tree, version):
    group = tree.find(".//{*}BoQCtgy")
    first, second, *_ = tree.findall(".//{*}Itemlist/{*}Item")
    yield "original", []
    for label, node, number, code in (
        ("duplicate", second, "1", "duplicate"),
        ("part-width", first, "10000", "position-width"),
        ("digit", first, "A", "position-characters"),
        ("group-width", group, "123", "category-width"),
        ("group-digit", group, "A", "category-digits"),
        (
            "padding",
            group,
            "01" if version == "3.2" else "1",
            "leading-zero" if version == "3.2" else None,
        ),
    ):
        before = node.get("RNoPart")
        node.set("RNoPart", number)
        yield label, [(code, node)] if code else []
        node.set("RNoPart", before)
    first.set("RNoPart", "2")
    second.set("RNoPart", "1")
    yield "descending", [("order", second)]
    first.set("RNoPart", "1")
    second.set("RNoPart", "2")
    first.set("RNoIndex", "A")
    yield "no-index", [("position-index", first)]
    second.set("RNoPart", "1")
    mask = tree.findall(".//{*}BoQInfo/{*}BoQBkdn")[-1]
    index = deepcopy(mask)
    index.find("{*}Type").text = "Index"
    index.find("{*}Length").text = "1"
    index.find("{*}Num").text = "No"
    mask.addnext(index)
    for value, code in (("B", None), ("A", "duplicate"), ("0", "order")):
        second.set("RNoIndex", value)
        yield "index-" + value, [(code, second)] if code else []


def masks(tree):
    info = tree.find(".//{*}BoQInfo")
    group, item = info.findall("{*}BoQBkdn")
    item.find("{*}Length").text = "12"
    yield "width14", []
    item.find("{*}Length").text = "13"
    yield "width15", [("width", info)]
    item.find("{*}Length").text = "4"
    info.remove(group)
    yield "too-deep", [("depth", tree.find(".//{*}BoQCtgy"))]
    item.addprevious(group)
    extra = deepcopy(group)
    extra.find("{*}Length").text = "1"
    for _ in range(4):
        item.addprevious(deepcopy(extra))
    yield "unoccupied", []
    item.addprevious(extra)
    yield "six-levels", [("depth", info)]
    # X89 §8.4.3 (3.2), §§8.1.3.2, 8.2.2.2 (3.3/4). X89B needs the contract for K6.
    invoice = tree.find("{*}Invoice")
    invoice.remove(invoice.find("{*}BoQ"))
    yield "no-bill", []


def groups(tree):
    left, right = tree.findall(".//{*}BoQCtgy")
    item = right.find(".//{*}Itemlist/{*}Item")
    a, b = left.get("RNoPart"), right.get("RNoPart")
    item.set("RNoPart", "1")
    yield "separate", []
    left.set("RNoPart", b)
    right.set("RNoPart", a)
    yield "descending-groups", [("order", item)]
    left.set("RNoPart", a)
    yield (
        "duplicate-groups",
        [("category-duplicate", right), ("duplicate", item), ("order", item)],
    )


def variants(root):
    out = root / "numbering"
    for _, xsd, version, phase, case, *_ in rows(root / "billing/cases.tsv"):
        if not case.endswith(("-original", "-split")):
            continue
        data = (Path(case) / "expected.xml").read_bytes()
        checks = [groups] if case.endswith("-split") else [positions, masks]
        for check in checks:
            tree = xml(data)
            cases = check(tree, version) if check is positions else check(tree)
            for label, issues in cases:
                raw = ET.tostring(tree, encoding="utf-8")
                sites = locations(raw, tree)
                expected = " ".join(f"oz.{code}@{sites[node]}" for code, node in issues)
                path = out / f"invoice-{version}-{label}.X{phase}"
                path.write_bytes(raw)
                yield Path(xsd), path, version, phase, "Invoice", label, expected or "-"
