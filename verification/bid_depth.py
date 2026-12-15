"""GAEB 3.1 §§2.7.3.4, 5.4 and 3.2–3.4 §§4.3.4, 11.2.4/11.2.3/12.2.3 BoQInfo 1."""

from copy import deepcopy
from pathlib import Path

from award_pairs import locations
from awards import rows
from lxml import etree as ET
from renumber import upgrade, xml


def inputs(root):
    catalog = list(rows(root / "cases.tsv"))
    files = {
        Path(p).parent.name: Path(p)
        for _, p, _, phase, _, k, _ in catalog
        if k == "foreign" and phase == "84"
    }
    for xsd, path, version, phase, _, kind, _ in catalog:
        if kind != "valid" or phase != "84" or Path(xsd).parent.name in {"32", "39"}:
            continue
        source = files[{"3.1": "42", "3.2": "67"}.get(version, "48")]
        yield Path(xsd), version, xml(upgrade(source, Path(path)))


def changes(tree):
    info = tree.find(".//{*}BoQInfo")
    levels = info.findall("{*}BoQBkdn")
    assert [n.findtext("{*}Type") for n in levels] == [
        "BoQLevel",
        "BoQLevel",
        "BoQLevel",
        "Item",
        "Index",
    ]
    areas = tree.findall(".//{*}BoQCtgy")
    # GAEB 2008-001 and BVBS AVA contain item lists at all three depths.
    depth = {n: 1 + len(list(n.iterancestors("{*}BoQCtgy"))) for n in areas}
    assert {
        depth[n] for n in areas if n.find("{*}BoQBody/{*}Itemlist") is not None
    } == {1, 2, 3}
    extra = deepcopy(levels[2])
    extra.find("{*}LblBoQBkdn").text = "Titel"
    levels[2].addnext(extra)
    for count, remove, errors in (
        (4, None, 0),
        (3, extra, 0),
        (2, levels[2], 15),
        (1, levels[1], 19),
    ):
        if remove is not None:
            info.remove(remove)
        raw = ET.tostring(tree, encoding="utf-8")
        points = locations(raw, tree)
        wrong = [f"oz.depth@{points[n]}" for n in areas if depth[n] > count]
        assert len(wrong) == errors
        yield count, raw, " ".join(wrong) or "-"


def variants(root):
    for xsd, version, tree in inputs(root):
        for depth, raw, expected in changes(tree):
            path = root / "numbering" / f"{xsd.parent.name}-{depth}.X84"
            path.write_bytes(raw)
            yield xsd, path, version, "84", "Award", "bid-depth", expected
