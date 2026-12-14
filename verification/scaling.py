"""Measure public operations on 1x and 100x bills from the same BVBS template."""

import csv
import os
import subprocess
import sys
from copy import deepcopy
from pathlib import Path
from statistics import median
from time import perf_counter_ns

import bimrails_gaeb as gaeb
from lxml import etree as ET

SIZES = (28, 2800)


def build(path, phase, count):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    first = tree.find(".//{*}Itemlist/{*}Item")
    items = first.getparent()
    for category in list(first.iterancestors("{*}BoQCtgy")):
        category.getparent()[:] = [category]
        category.set("RNoPart", "1")
    items[:] = []
    if phase == "84":
        first.find("{*}UP").text = "0.000"
        first.find("{*}IT").text = "0.00"
        for name in ("Total", "VATAmount", "TotalGross"):
            for node in tree.findall(".//{*}Totals/{*}" + name):
                node.text = "0.00"
    for number in range(1, count + 1):
        item = deepcopy(first)
        item.set("ID", f"item{phase}_{number:04d}")
        item.set("RNoPart", str(number))
        items.append(item)
    return ET.tostring(tree, encoding="utf-8")


def inputs(samples, root):
    for xsd, path, version, phase, family, _ in samples:
        if path.parent.name in {"71", "72"}:
            for n in SIZES:
                target = root / "generated" / f"scale-{phase}-{n}.xml"
                target.write_bytes(build(path, phase, n))
                yield xsd, target, version, phase, family, "scale"


def duration(operation):
    operation()
    samples = []
    for _ in range(7):
        iterations = 0
        start = perf_counter_ns()
        while True:
            operation()
            iterations += 1
            elapsed = perf_counter_ns() - start
            if elapsed >= 40_000_000:
                break
        samples.append(elapsed / iterations)
    return median(samples)


def measure(root, schema_file):
    schema = gaeb.Schema(schema_file)
    for count in SIZES:
        data = (root / "generated" / f"scale-83-{count}.xml").read_bytes()
        doc = gaeb.Document(data)
        bid = gaeb.Document((root / "generated" / f"scale-84-{count}.xml").read_bytes())
        assert len(doc.compare_bids([bid])) == count
        assert (
            not schema.validate(doc)
            and not doc.check_rules()
            and not doc.check_bid(bid)
        )
        assert doc.to_bytes() == data
        for name, operation in [
            ("read", lambda data=data: gaeb.Document(data)),
            ("schema", lambda doc=doc: schema.validate(doc)),
            ("rules", doc.check_rules),
            ("compare", lambda doc=doc, bid=bid: doc.check_bid(bid)),
            ("write", doc.to_bytes),
            ("copy", lambda doc=doc: memoryview(doc.to_bytes()).tobytes()),
        ]:
            yield (name, count), duration(operation)


def run(root):
    if not __debug__:
        raise RuntimeError("benchmark correctness checks require assertions")
    with (root / "cases.tsv").open(encoding="utf-8") as file:
        rows = [row for row in csv.reader(file, delimiter="\t") if row[5] == "scale"]
    if len(rows) != 4 or not all(row[6] == "True" for row in rows):
        raise ValueError("the scale fixtures require four independent XSD verdicts")
    xsd = next(row[0] for row in rows if row[3] == "83")
    subprocess.run(
        [
            "cargo",
            "test",
            "--release",
            "-p",
            "bimrails-gaeb",
            "--test",
            "scaling",
            "--",
            "--ignored",
        ],
        env={**os.environ, "GAEB_SCALE": str(root), "GAEB_SCHEMA": xsd},
        check=True,
    )
    with (root / "rust-times.tsv").open(encoding="utf-8") as file:
        rust = {
            (name, int(count)): float(ns)
            for name, count, ns in csv.reader(file, delimiter="\t")
        }
    python = dict(measure(root, xsd))
    report = (
        root
        / f"timing-{sys.platform}-{sys.version_info.major}.{sys.version_info.minor}.tsv"
    )
    failures = []
    with report.open("w", encoding="utf-8") as file:
        for output in (sys.stdout, file):
            print(
                "operation",
                "rust_us_1",
                "rust_us_100",
                "python_us_1",
                "python_us_100",
                "rust_ratio",
                "python_ratio",
                "python_extra_us_1",
                "python_extra_us_100",
                sep="\t",
                file=output,
            )
        for name in dict.fromkeys(key[0] for key in rust):
            a, b = (rust[name, n] / 1000 for n in SIZES)
            c, d = (python[name, n] / 1000 for n in SIZES)
            figures = (a, b, c, d, b / a, d / c, c - a, d - b)
            for output in (sys.stdout, file):
                print(name, *(f"{v:.3f}" for v in figures), sep="\t", file=output)
            if name != "copy" and (b / a > 100 or d / c > 100):
                failures.append(name)
    if failures:
        raise SystemExit(f"K14: scaling exceeded 100x for {', '.join(failures)}")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
