"""GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgMarkupItem."""

from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
import renumber
from award_pairs import locations
from awards import rows as records
from lxml import etree as ET

BVBS = {
    "3.1": {"83": "91", "84": "87", "86": "88"},
    "3.2": {"83": "71", "84": "67", "86": "68"},
    "3.3": {"83": "52", "84": "48", "86": "49"},
}
STATUS = {"83": "Filed", "84": "Offered", "86": "Approved"}


def variants(phase, restricted):
    if restricted:
        # The reduced X84 schemas prohibit even correctly marked supplements.
        yield 1, "Offered", "xsd"
    else:
        yield 1, STATUS[phase], "ok"
        yield 1, "Recog", "rule"
        # tgCONo reserves both numbers for non-supplementary records.
        yield 0, "Recog", "ok"
        yield 999, "Recog", "ok"


def template(path, header, full):
    data = renumber.upgrade(path, header)
    if full:
        data = data.replace(b"<DP>86</DP>", b"<DP>84</DP>")
    tree = renumber.xml(data)
    if path.parent.name == "71":
        # 3.2 §4.2.1 disallows the leading zeroes of this BVBS numeric layout.
        for node in tree.xpath("//*[@RNoPart]"):
            node.set("RNoPart", str(int(node.get("RNoPart"))))
    return tree


def generate(rows, out):
    files = {
        path.parent.name: path
        for _, path, _, _, _, kind, _ in rows
        if kind == "foreign"
    }
    for xsd, header, v, phase, family, kind, _ in rows:
        if kind != "valid" or phase not in STATUS:
            continue
        release = xsd.parent.name
        # The two complete 3.1 schemas require MarkupType and Description even in X84.
        full = phase == "84" and release in {"32", "39"}
        sample = BVBS.get(v, BVBS["3.3"])["86" if full else phase]
        tree = template(files[sample], header, full)
        mark = tree.find(".//{*}MarkupItem")
        ns = f"{{{ET.QName(mark).namespace}}}"
        status = ET.Element(ns + "COStatus")
        number = ET.Element(ns + "CONo")
        mark.insert(0, status)
        mark.insert(0, number)
        for n, value, expected in variants(phase, phase == "84" and not full):
            number.text, status.text = str(n), value
            path = out / f"{release}-{n}-{value}.X{phase}"
            raw = ET.tostring(tree, encoding="utf-8")
            path.write_bytes(raw)
            site = locations(raw, tree)[mark]
            yield xsd, path, v, phase, family, expected, site


def run(root, rows, verdicts):
    out = root / "markup_changes"
    out.mkdir(exist_ok=True)
    manifest = out / "cases.tsv"
    cases = list(generate(rows, out))
    with manifest.open("w", encoding="utf-8") as stream:
        for case in cases:
            print(*case, sep="\t", file=stream)
    assert len(cases) == 53
    for case, answer in zip(cases, verdicts(root, manifest), strict=True):
        assert (answer == "valid") == (case[5] != "xsd"), (case, answer)


def check(root):
    cases = list(records(root / "markup_changes/cases.tsv"))
    assert len(cases) == 53
    for xsd, group in groupby(cases, lambda r: r[0]):
        schema = gaeb.Schema(Path(xsd))
        for _, path, _, _, _, kind, site in group:
            doc = gaeb.Document(Path(path).read_bytes())
            assert bool(schema.validate(doc)) == (kind == "xsd"), path
            expected = [("item.change-status", site)] if kind == "rule" else []
            issues = [(e.code, f"{e.line}:{e.column}") for e in doc.check_rules()]
            assert issues == expected, (path, issues, expected)
