"""GAEB 3.2 §10.2, 3.3/3.4 §10.3.2, Lib tgCostApproach and Lib5x tgItem."""

from copy import deepcopy
from decimal import ROUND_HALF_UP, Decimal, localcontext
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import xmlschema
from awards import rows
from lxml import etree as ET
from tender import DATE, PROGRAM, xml

FIELDS = ("CostApproachQty", "CostApproachQU", "Performance", "Value")
OPERANDS = (
    ("Lohn", "2.000", None, "1.000", "2.010"),
    ("Material", "2.000", "kg", "1.000", "-2.010"),
    ("Lohn", "-2.000", None, "1.000", "-2.010"),
    ("Material", "3.000", None, "2.500", "5.000"),
    ("Lohn", "+000.125", "min", "1.250", "+00004.001"),
    ("Lohn", "0.000", None, "1.000", "5.000"),
    ("Lohn", "2.000", None, "0.000", "3.000"),
    ("Lohn", "2.000", None, "5.000", "0.000"),
    ("Material", "0.001", None, "9999999999.999", "9999999999.999"),
    ("Material", "9999999999.999", None, "0.001", "0.001"),
)


def unit_cost(quantity, performance, value):
    if not quantity or not performance or value is None:
        return None
    with localcontext() as context:
        context.prec = 64
        result = value * performance / quantity
        return result.quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)


def reference(doc):
    normalized = xmlschema.XMLSchema10.builtin_types()["normalizedString"]
    for bill in doc.findall("*/{*}BoQ"):
        units = {
            normalized.decode(node.get("Key")): node.findtext("{*}CostTypeUnit")
            for node in bill.findall("{*}BoQInfo/{*}CostType")
        }
        for item in bill.iter("{*}Item"):
            for node in item.findall("{*}CostApproach"):
                key = normalized.decode(node.get("Key"))
                qty, unit, perf, value = (node.findtext("{*}" + tag) for tag in FIELDS)
                args = [Decimal(s) if s else None for s in (qty, perf, value)]
                price = unit_cost(*args)
                yield item.get("ID"), key, unit or units[key], qty, perf, value, price


def keys(doc):
    # XSD 1.0 Part 2 §3.3.1. Character references survive XML attribute normalization.
    primary = doc.find(".//{*}CostType")
    bill = doc.findtext("{*}Award/{*}DP") == "80"
    primary.set("Key", "Lohn A" if bill else "Lohn\tA")
    for key, unit in ((" Lohn A", "min"), ("Lohn A ", "Tag"), ("Lohn  A", "W")):
        extra = deepcopy(primary)
        extra.set("Key", key)
        extra.find("{*}CostTypeUnit").text = unit
        primary.addnext(extra)
    if bill:
        primary.find("{*}Markup").text = "10"
    entries = doc.findall(".//{*}CostApproach")
    names = ["Lohn\nA", "Lohn\rA", " Lohn A", "Lohn A ", "Lohn  A"]
    for index, entry in enumerate(entries):
        entry.set("Key", names[index] if index < len(names) else "Lohn A")
        if (unit := entry.find("{*}CostApproachQU")) is not None:
            entry.remove(unit)
    yield "keys", doc, "-"
    unknown = deepcopy(doc)
    unknown.find(".//{*}CostApproach").set("Key", "Lohn   A")
    yield "spaces", unknown, "cost.key-missing"
    other = deepcopy(primary)
    other.set("Key", "Lohn\rA")
    other.find("{*}CostTypeUnit").text = "Tag"
    primary.addnext(other)
    yield "duplicate", doc, "cost.key-duplicate"


def variants(doc):
    yield from keys(deepcopy(doc))
    first = doc.find(".//{*}Item")
    ns = f"{{{ET.QName(first).namespace}}}"
    primary = doc.find(".//{*}CostType")
    material = deepcopy(primary)
    material.set("Key", "Material")
    material.find("{*}CostDescription/{*}span").text = "Baustoff"
    material.find("{*}CostTypeUnit").text = "t"
    material.find("{*}Markup").text = "25.00"
    primary.addnext(material)
    for key, *operands in OPERANDS:
        entry = ET.SubElement(first, ns + "CostApproach", Key=key)
        for tag, text in zip(FIELDS, operands, strict=True):
            if text is not None:
                ET.SubElement(entry, ns + tag).text = text
    yield "values", doc, "-"
    # The manuals allow an absent quantity or value. Both elements are XSD-required.
    for field in ("CostApproachQty", "Value"):
        trial = deepcopy(doc)
        row = trial.findall(".//{*}CostApproach")[1]
        row.remove(row.find("{*}" + field))
        yield field, trial, "-"
    trial = deepcopy(doc)
    trial.find(".//{*}CostApproach").set("Key", "unknown")
    yield "unknown", trial, "cost.key-missing"
    trial = deepcopy(doc)
    cost = trial.find(".//{*}CostType")
    cost.remove(cost.find("{*}CostTypeUnit"))
    yield "unit", trial, "cost.unit"
    other = deepcopy(primary)
    other.find("{*}CostTypeUnit").text = "Tag"
    primary.addnext(other)
    yield "ambiguous", doc, "cost.key-duplicate"
    for entry in doc.findall(".//{*}CostApproach[@Key='Lohn']"):
        if entry.find("{*}CostApproachQU") is None:
            unit = ET.Element(ns + "CostApproachQU")
            unit.text = "min"
            entry.insert(1, unit)
    yield "explicit", doc, "cost.key-duplicate"


def examples(root):
    for x, path, v, h, family, kind, _ in rows(root / "cases.tsv"):
        p = Path(path)
        if kind == "cost-inherit":
            for case in variants(xml(p.read_bytes())):
                yield x, v, h, family, *case
        elif kind == "cost-separate":
            doc = xml(p.read_bytes())
            for bill, unit in zip(doc.findall("*/{*}BoQ"), ("h", "Tag"), strict=True):
                bill.find(".//{*}CostTypeUnit").text = unit
                row = bill.find(".//{*}CostApproach")
                row.remove(row.find("{*}CostApproachQU"))
            yield x, v, h, family, "scoped", doc, "-"
        elif kind == "foreign" and p.name == "sortsys.x52":
            yield x, v, h, family, "sortsys", xml(p.read_bytes()), "cost.key-missing"


def write_reference(path, doc, kind):
    if kind in {"unknown", "unit", "ambiguous", "duplicate", "spaces"}:
        return "-"
    with path.open("w", encoding="utf-8") as stream:
        for fields in reference(doc):
            print(*("" if f is None else f for f in fields), sep="\t", file=stream)
    return path


def run(root, verdicts):
    out = root / "cost_approaches"
    out.mkdir(exist_ok=True)
    probe = out / "probe.tsv"
    valid = []
    with (
        probe.open("w", encoding="utf-8") as probes,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, v, h, family, kind, doc, rule in examples(root):
            stem = f"{v}-{h}-{kind}"
            path = out / f"{stem}.xml"
            if kind == "sortsys":
                path = root / "files/sortsys/sortsys.x52"
            else:
                path.write_bytes(ET.tostring(doc, encoding="utf-8"))
            print(x, path, v, h, family, kind, sep="\t", file=probes)
            good = kind not in {"CostApproachQty", "Value"}
            valid.append(good)
            expected = write_reference(out / f"{stem}.tsv", doc, kind)
            rules = ",".join([rule] * 11) if kind == "sortsys" else rule
            print(x, path, int(good), rules, expected, sep="\t", file=cases)
    answers = verdicts(root, probe)
    assert len(answers) == 69 and [a == "valid" for a in answers] == valid, answers


def compare(actual, record):
    item, key, unit, *fields = record
    assert (actual.item_id, actual.key, actual.unit) == (item, key, unit)
    numbers = actual.quantity, actual.performance, actual.value, actual.unit_cost
    for n, s in zip(numbers, fields, strict=True):
        if s:
            assert isinstance(n, Decimal) and n == Decimal(s)
        else:
            assert n is None


def conflict(folder, version):
    raw = (folder / f"{version}-80-keys.xml").read_bytes()
    bill = gaeb.Document(raw)
    costs = gaeb.Document((folder / f"{version}-52-keys.xml").read_bytes())
    assert not bill.check_calculation(costs)
    try:
        bill.import_calculation(costs, DATE, PROGRAM)
    except ValueError as exc:
        assert "cost.conflict" in str(exc)
    else:
        raise AssertionError("different markups on the same cost key")
    assert bill.to_bytes() == raw


def check(root):
    schemas = cache(gaeb.Schema)
    cases = list(rows(root / "cost_approaches/cases.tsv"))
    assert len(cases) == 69
    for x, path, valid, rule, expected in cases:
        raw = Path(path).read_bytes()
        doc = gaeb.Document(raw)
        assert bool(schemas(Path(x)).validate(doc)) == (valid == "0"), path
        codes = [d.code for d in doc.check_rules() if d.code.startswith("cost.")]
        assert (",".join(codes) or "-") == rule, path
        if expected == "-":
            try:
                doc.cost_approaches()
            except ValueError as exc:
                assert "cost.unit" in str(exc)
            else:
                raise AssertionError(path)
        else:
            found = doc.cost_approaches()
            assert found, path
            for actual, record in zip(found, rows(Path(expected)), strict=True):
                compare(actual, record)
        assert doc.to_bytes() == raw
    for version in ("3.2", "3.3", "3.4"):
        conflict(root / "cost_approaches", version)
