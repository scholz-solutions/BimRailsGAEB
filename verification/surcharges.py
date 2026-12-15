"""BVBS AVA 3.3 §§1.17–1.22. GAEB 3.1 §2.8.2.11 and MarkupItem 4 in 3.1–3.4."""

from copy import deepcopy

import renumber
from lxml import etree as ET

EXPECTED = {
    "markup-original": [],
    "markup-missing": ["markup.list"],
    "markup-marked": ["markup.list"],
    "markup-all": ["markup.list"],
    "markup-group": ["markup.group"],
    "markup-separate": [],
}


def published(doc):
    by_oz = {renumber.oz(n): n for n in doc.xpath("//*[@RNoPart]")}
    for part in ("10", "20", "30"):
        assert by_oz["1.30.10." + part].findtext("{*}MarkupIt") == (
            None if part == "20" else "Yes"
        )
    assert not by_oz["1.30.20"].findall(".//{*}MarkupIt")
    marks = doc.findall(".//{*}MarkupItem")
    assert {renumber.oz(n): n.findtext("{*}MarkupType") for n in marks} == {
        "1.30.10.40": "IdentAsMark",
        "1.30.20.40": "AllInCat",
        "1.30.20.50": "AllInCat",
        "1.30.20.70": "AllInCat",
        "1.30.30.30": "ListInSubQty",
        "1.30.30.40": "ListInSubQty",
    }
    for node, ref in zip(marks[-2:], ("1.30.30.20", "1.10.30.20"), strict=True):
        assert node.find("{*}MarkupSubQty/{*}RefItem").get("IDRef") == by_oz[ref].get(
            "ID"
        )
    for oz in ("1", "1.30"):
        node = by_oz[oz]
        node.getparent()[:] = [node]
    marks[-1].getparent().remove(marks[-1])
    for note in doc.findall("{*}Award/{*}AddText"):
        note.getparent().remove(note)
    return doc


def mutate(doc, kind):
    marked, first, second, last, listed = doc.findall(".//{*}MarkupItem")
    link = listed.find("{*}MarkupSubQty")
    if kind == "markup-original":
        return
    if kind == "markup-missing":
        target = listed
        target.remove(link)
    elif kind in {"markup-all", "markup-marked"}:
        target = first if kind == "markup-all" else marked
        target.find("{*}MarkupType").addnext(deepcopy(link))
    else:
        target = second if kind == "markup-group" else last
        target.find("{*}MarkupType").text = "IdentAsMark"
        item = next(target.itersiblings("{*}Item", preceding=True))
        item.insert(0, deepcopy(doc.find(".//{*}MarkupIt")))
    target.set("ID", "surcharge")


def variants(cases, root):
    bvbs = next(p for _, p, *_ in cases if p.parent.name == "47")
    for xsd, path, v, dp, family, kind in cases:
        if dp != "81":
            continue
        if kind == "foreign" and path.parent.name in {"42", "66", "47"}:
            raw = path.read_bytes()
        elif v == "3.4" and kind == "valid":
            raw = renumber.upgrade(bvbs, path)
        else:
            continue
        source = published(renumber.xml(raw))
        for name in EXPECTED:
            if name in {"markup-group", "markup-separate"} and v != "3.1":
                continue
            doc = deepcopy(source)
            mutate(doc, name)
            target = root / "generated" / f"{v}-{name}.xml"
            target.write_bytes(ET.tostring(doc, encoding="utf-8"))
            yield xsd, target, v, dp, family, name


def codes(bill, ns, version, phase):
    if phase not in {"80", "81", "82", "83", "84", "85", "86"}:
        return
    for node in bill.iter(ns + "MarkupItem"):
        kind = node.findtext(ns + "MarkupType")
        refs = node.findall(ns + "MarkupSubQty")
        if (kind == "ListInSubQty" and not refs) or (
            kind in {"AllInCat", "IdentAsMark"} and refs
        ):
            yield node, "markup.list"
        prev = next(node.itersiblings(ET.Element, preceding=True), None)
        if (
            version == "3.1"
            and prev is not None
            and prev.tag == node.tag
            and {prev.findtext(ns + "MarkupType"), kind} == {"AllInCat", "IdentAsMark"}
        ):
            yield node, "markup.group"
