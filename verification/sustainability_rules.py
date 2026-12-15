"""GAEB 3.4 §§11.3.1–2 and X84 tgSustainabilityIndicator/Source."""

import re
from copy import deepcopy
from decimal import Decimal, InvalidOperation
from pathlib import Path
from urllib.parse import urlsplit

import bimrails_gaeb as gaeb
from award_pairs import locations
from foreign import entry
from lxml import etree as ET
from profiles import entries
from tender import xml


def url(value):
    try:
        parts = urlsplit(value)
        _ = parts.port
    except ValueError:
        return False
    if not parts.scheme or re.search(r"\s|%(?![\da-fA-F]{2})", value):
        return False
    return bool(
        parts.hostname or parts.scheme not in {"https", "http", "ftp"} and parts.path
    )


def duplicates(group, name):
    known = set()
    for element in group.iterchildren(name):
        key = element.get("Key")
        if key is not None:
            value = re.sub(r"[\r\n\t]", " ", key)
            if value in known:
                yield element
            known.add(value)


def negative(value):
    try:
        n = Decimal(value)
    except InvalidOperation:
        return False
    return not n.is_nan() and n < 0


def indicators(group, ns, phase):
    repeated = set(duplicates(group, ns + "Indicator"))
    for indicator in group.iterchildren(ns + "Indicator"):
        if indicator in repeated:
            yield "indicator", indicator
        if negative(indicator.get("Value", "0")):
            yield "value", indicator
        source = indicator.find(ns + "Source")
        if phase == "84" and source is not None and not url(source.text or ""):
            yield "source", source
        for stage in duplicates(indicator, ns + "Stage"):
            yield "stage", stage


def findings(tree, phase):
    ns = "{" + ET.QName(tree).namespace + "}"
    for group in tree.iter(ns + "BoQInfo"):
        for key in duplicates(group, ns + "CtlgSustainability"):
            yield "catalog", key
    for group in tree.findall(".//" + ns + "Item/" + ns + "Sustainability"):
        yield from indicators(group, ns, phase)


def additional(path, version, phase):
    if version != "3.4":
        return
    data = path.read_bytes()
    if b"Sustainability" in data:
        for code, _ in findings(xml(data), phase):
            yield "sustainability." + code


def duplicate_samples(tree, phase):
    for tag, code in (
        ("CtlgSustainability", "catalog"),
        ("Indicator", "indicator"),
        ("Stage", "stage"),
    ):
        trial = deepcopy(tree)
        node = trial.find(".//{*}" + tag)
        if node is not None:
            node.addnext(deepcopy(node))
            yield phase, trial, code


def variants(out):
    for phase in ("83", "84", "85"):
        tree = xml(
            (out / ("request.X83" if phase == "83" else "full.X" + phase)).read_bytes()
        )
        yield from duplicate_samples(tree, phase)
        for value, want in (("-1.25E-3", "value"), ("-0.000", "")):
            trial = deepcopy(tree)
            trial.find(".//{*}Indicator").set("Value", value)
            trial.find(".//{*}Stage").set("Value", "-1.0")
            yield phase, trial, want
        if phase == "83":
            first, second, *_ = tree.iter("{*}Item")
            second.append(deepcopy(first.find("{*}Sustainability")))
            yield phase, tree, ""
        else:
            tree.find(".//{*}Source").text = "AVA Local"
            yield phase, tree, "source" if phase == "84" else ""
    for value, code in (
        ("https://", "source"),
        ("https://u[abc]@example.org/x", "source"),
        ("https://u%5Babc%5D@example.org/x", ""),
        ("https://u:p@[::1]:8080/x", ""),
        ("https://[::1]:443/api?a=1#s", ""),
        ("https://example.org/%zz", "source"),
        ("file:///p/q", ""),
    ):
        tree = xml((out / "full.X84").read_bytes())
        tree.find(".//{*}Source").text = value
        yield "84", tree, code


def run(root, verdicts):
    out = root / "sustainability"
    manifest = out / "rules.tsv"
    catalog = list(entries(root / "files"))
    with manifest.open("w", encoding="utf-8") as stream:
        for index, (phase, tree, expected) in enumerate(variants(out)):
            xsd, _ = entry(catalog, None, "3.4", phase)
            raw = ET.tostring(tree, encoding="utf-8")
            path = out / f"rule-{index}.X{phase}"
            path.write_bytes(raw)
            issues = list(findings(tree, phase))
            assert [k for k, _ in issues] == expected.split()
            point = locations(raw, tree)
            code = ",".join(f"sustainability.{k}@{point[n]}" for k, n in issues)
            print(
                xsd,
                path,
                "3.4",
                phase,
                "Award",
                "indicator",
                code or "-",
                sep="\t",
                file=stream,
            )
    got = verdicts(root, manifest)
    assert got == ["valid"] * 24, got


def check(root):
    schemas = {}
    rows = (root / "sustainability/rules.tsv").read_text(encoding="utf-8").splitlines()
    assert len(rows) == 24
    for row in rows:
        xsd, path, *_, expected = row.split("\t")
        doc = gaeb.Document(Path(path).read_bytes())
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        assert not schemas[xsd].validate(doc)
        got = [f"{d.code}@{d.line}:{d.column}" for d in doc.check_rules()]
        assert (",".join(got) or "-") == expected, (path, got, expected)
