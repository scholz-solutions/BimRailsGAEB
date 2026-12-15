"""GAEB 3.1 §§2.7.4.2, 2.7.4.4, 2.7.5.3 and 3.2–3.4 §§4.4.2, 4.4.4."""

from copy import deepcopy
from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from renumber import upgrade, xml

BVBS = {"3.1": ("91", "92"), "3.2": ("71", "72"), "3.3": ("52", "53")}


def numbering(lead):
    first, second = lead.findall("{*}SubDescr/{*}SubDNo")
    # BVBS 91 and 71 use 1,2. BVBS 52 uses 01,02.
    for name, a, b, wrong in (
        ("plain", "1", "2", []),
        ("padded", "01", "02", []),
        ("gap", "01", "03", [second]),
        ("duplicate", "01", "01", [second]),
        ("start", "02", "02", [first]),
        ("swapped", "02", "01", [first, second]),
    ):
        first.text, second.text = a, b
        yield name, "item.sub-number", wrong
    first.text, second.text = "01", "02"


def repetition(lead):
    ns = f"{{{ET.QName(lead).namespace}}}"
    repeat = deepcopy(lead)
    repeat.set("ID", "repeat")
    repeat.set("RNoPart", "20")
    repeat.remove(repeat.find(ns + "SubDescr"))
    repeat.find(ns + "SubDescr").find(".//{*}span").text = "Geändert"
    repeat.insert(0, ET.Element(ns + "RefRNo", IDRef=lead.get("ID")))
    lead.addnext(repeat)
    for item, kind in ((lead, "Ref"), (repeat, "Rep")):
        flag = ET.Element(ns + "RefDescr")
        flag.text = kind
        item.insert(0, flag)


def provisional(tree, version):
    first, second = tree.findall(".//{*}Provis")
    other = deepcopy(second)
    tree.find(".//{*}MarkupItem").insert(0, other)
    assert tree.findall(".//{*}Provis") == [first, second, other]
    for name, values, wrong in (
        ("without", (False, False, False), []),
        ("different", (False, True, False), [second]),
        ("another-area", (True, True, False), [other]),
        ("two", (True, False, False), [second, other]),
    ):
        for node, with_total in zip((first, second, other), values, strict=True):
            node.text = "WithTotal" if with_total else "WithoutTotal"
        yield name, "bill.provisional-total", wrong if version == "3.1" else []
    first.text = second.text = "WithTotal"
    other.getparent().remove(other)


def variants(tree, phase, version):
    lead = tree.find(".//{*}SubDescr").getparent()
    if phase == "84":
        # A response can contain just the second subitem.
        lead.remove(lead.find("{*}SubDescr"))
        yield "partial", "-", []
        return
    yield from numbering(lead)
    yield from provisional(tree, version)
    repetition(lead)
    yield "repeat", "-", []


def template(source, header, version):
    tree = xml(upgrade(source, header))
    if version == "3.2":
        # §4.2.1: BVBS 71 and 72 have leading zeros on numeric levels.
        for node in tree.xpath("//*[@RNoPart]"):
            node.set("RNoPart", str(int(node.get("RNoPart"))))
    if source.parent.name == "92":
        # §5.4 Totals 2: this bill has no lots.
        for node in tree.findall(".//{*}BoQCtgy/{*}Totals/{*}TotalGross"):
            node.getparent().remove(node)
    return tree


def inputs(root):
    catalog = list(rows(root / "cases.tsv"))
    files = {
        Path(p).parent.name: Path(p)
        for _, p, _, _, _, k, _ in catalog
        if k == "foreign"
    }
    for xsd, path, v, phase, _, kind, _ in catalog:
        if kind != "valid" or phase not in {"83", "84"}:
            continue
        if phase == "84" and Path(xsd).parent.name in {"32", "39"}:
            continue
        source = BVBS.get(v, BVBS["3.3"])[int(phase == "84")]
        yield Path(xsd), v, phase, template(files[source], Path(path), v)


def run(root, verdicts):
    out = root / "subnumbers"
    out.mkdir(exist_ok=True)
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for xsd, version, phase, tree in inputs(root):
            for name, code, wrong in variants(tree, phase, version):
                path = out / f"{xsd.parent.name}-{name}.X{phase}"
                raw = ET.tostring(tree, encoding="utf-8")
                path.write_bytes(raw)
                points = locations(raw, tree)
                expected = " ".join(f"{code}@{points[n]}" for n in wrong)
                print(
                    xsd,
                    path,
                    version,
                    phase,
                    "Award",
                    name,
                    expected or "-",
                    sep="\t",
                    file=stream,
                )
    assert verdicts(root, manifest) == ["valid"] * 60


def check(root):
    cases = list(rows(root / "subnumbers/cases.tsv"))
    assert len(cases) == 60
    for xsd, group in groupby(cases, lambda r: r[0]):
        schema = gaeb.Schema(Path(xsd))
        for _, path, _, _, _, _, expected in group:
            doc = gaeb.Document(Path(path).read_bytes())
            assert not schema.validate(doc), path
            errors = " ".join(
                f"{d.code}@{d.line}:{d.column}" for d in doc.check_rules()
            )
            assert (errors or "-") == expected, (path, errors, expected)
