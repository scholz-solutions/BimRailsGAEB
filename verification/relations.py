"""GAEB 3.1 §§2.7.2.1, 2.7.4.4, 2.7.5.2 and 3.2–3.4 §§4.2.1, 4.4.4, 4.5.2."""

from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
import renumber


def locations(raw):
    parser = expat.ParserCreate()
    elements, references = {}, {}
    item = None

    def start(tag, attrs):
        nonlocal item
        pos = parser.CurrentLineNumber, parser.CurrentColumnNumber + 1
        if tag in {"BoQCtgy", "Item", "MarkupItem"}:
            item = attrs["ID"]
            elements[item] = pos
        elif tag == "RefRNo":
            references[item] = (attrs["IDRef"], pos)

    parser.StartElementHandler = start
    parser.Parse(raw, True)
    return elements, references


def expected(raw, key, arg, status):
    if status == "ok":
        return [("ok", 0, 0)]
    elements, refs = locations(raw)
    if status in {"chain", "wrong-kind", "unit"}:
        return [("ref.repetition", *refs[key][1])]
    if status == "forward-ref":
        sites = [pos for target, pos in refs.values() if target == key]
        assert len(sites) == 2
        return [("ref.repetition", *pos) for pos in sites]
    if status == "no-alternative":
        categories = renumber.xml(raw).iter("{*}BoQCtgy")
        (key,) = (n.get("ID") for n in categories if renumber.oz(n) == "1.10.30")
    code, element = {
        "no-alternative": ("oz.alternative", key),
        "split-alternative": ("oz.alternative", key),
        "depth": ("oz.depth", "inner"),
        "duplicate-oz": ("oz.duplicate", key),
        "order": ("oz.order", arg),
    }[status]
    return [(code, *elements[element])]


def references(root):
    rows = (root / "tree_edits/cases.tsv").read_text(encoding="utf-8").splitlines()
    with (root / "relations.tsv").open("w", encoding="utf-8") as stream:
        for row in rows:
            _, _, _, key, arg, status, target = row.split("\t")
            if status == "xsd":
                continue
            sites = expected(Path(target).read_bytes(), key, arg, status)
            for site in sites:
                print(target, *site, sep="\t", file=stream)


def check(root):
    cases = {}
    for row in (root / "relations.tsv").read_text(encoding="utf-8").splitlines():
        target, code, line, column = row.split("\t")
        sites = cases.setdefault(target, set())
        if code != "ok":
            sites.add((code, int(line), int(column)))
    assert len(cases) == 118 and sum(map(len, cases.values())) == 48
    for target, sites in cases.items():
        issues = gaeb.Document(Path(target).read_bytes()).check_rules()
        actual = {(e.code, e.line, e.column) for e in issues}
        assert sites <= actual if sites else not actual, (target, sites, actual)
