"""GAEB 3.2–3.4 §§4.2.1, 4.3.3, 7.2.2. X31 tgQtyDetermination/BoQ is an LV."""

from copy import deepcopy

from award_pairs import locations
from lxml import etree as ET
from profiles import entries
from tender import xml


def template(files, schema, version, ns):
    sample = files / ("76" if version == "3.2" else "57")
    tree = xml(next(sample.glob("*.x31")).read_bytes())
    header = tree.find("{*}GAEBInfo")
    header.find("{*}Version").text = version
    header.find("{*}VersDate").text = schema.stem.rsplit("_", 1)[1]
    if version == "3.2":
        # BVBS 76 pads the numeric levels despite §4.2.1.
        for n in tree.xpath("//*[@RNoPart]"):
            n.set("RNoPart", str(int(n.get("RNoPart"))))
    raw = ET.tostring(tree, encoding="utf-8")
    return xml(raw.replace(ET.QName(tree).namespace.encode(), ns.encode(), 1))


def cases(tree):
    bill = tree.find("{*}QtyDeterm/{*}BoQ")
    levels = bill.findall("{*}BoQBkdn")
    assert [n.findtext("{*}Length") for n in levels] == ["3", "3", "4", "1"]
    item = levels[2].find("{*}Length")
    yield "indexed", None, None
    for explicit, bound in ((True, 7), (False, 8)):
        if not explicit:
            bill.remove(levels[-1])
            for i, n in enumerate(bill.iter("{*}Item"), 1):
                n.attrib.pop("RNoIndex", None)
                n.set("RNoPart", str(i))
        for width, code in ((bound, None), (bound + 1, "oz.width")):
            item.text = str(width)
            yield f"{width}-{'index' if explicit else 'plain'}", code, bill


def violations(tree):
    bill = tree.find("{*}QtyDeterm/{*}BoQ")
    index = bill.find("{*}BoQBkdn[{*}Type='Index']/{*}Length")
    index.text = "2"
    yield "long-index", "oz.index", bill
    index.text = "1"
    item = bill.find(".//{*}Item[@ID='ID057F8A10']")
    assert item.get("RNoIndex") == "1"
    del item.attrib["RNoIndex"]
    yield "duplicate", "oz.duplicate", item


def variants(root):
    for schema, v, phase, ns, family in entries(root / "files"):
        if phase != "31":
            continue
        sample = template(root / "files", schema, v, ns)
        for generate in (cases, violations):
            tree = deepcopy(sample)
            for key, code, field in generate(tree):
                path = root / "numbering" / f"{schema.parent.name}-{key}.X31"
                raw = ET.tostring(tree, encoding="utf-8")
                path.write_bytes(raw)
                error = f"{code}@{locations(raw, tree)[field]}" if code else "-"
                yield schema, path, v, phase, family, key, error
