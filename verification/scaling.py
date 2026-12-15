"""Measure public operations on 1x and 100x bills from the same BVBS template."""

import csv
import os
import subprocess
import sys
from contextlib import ExitStack
from copy import deepcopy
from fractions import Fraction
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory, TemporaryFile
from time import perf_counter_ns

import bimrails_gaeb as gaeb
from foreign import foreign
from lxml import etree as ET
from prices import rates

SIZES = (28, 2800)
OPERATIONS = (
    "read",
    "schema",
    "rules",
    "check_bid",
    "differences",
    "to_bytes",
    "write",
    "save",
    "copy",
)
ROUNDS = 9
TARGET_NS = 40_000_000


def quantity_path(count):
    return (
        "/GAEB[1]/Award[1]/BoQ[1]/BoQBody[1]/BoQCtgy[1]/BoQBody[1]"
        f"/BoQCtgy[1]/BoQBody[1]/Itemlist[1]/Item[{count}]/Qty[1]"
    )


def build(path, phase, count):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    first = tree.find(".//{*}Itemlist/{*}Item")
    items = first.getparent()
    for category in list(first.iterancestors("{*}BoQCtgy")):
        category.getparent()[:] = [category]
        category.set("RNoPart", "1")
    items[:] = []
    terms = rates()
    # DuckDB SUM(net) and ROUND(SUM(net) * 0.19, 2) over rounding.tsv
    # plus rows 5–8 to end each block on the original quantity of 1.000.
    block = terms + terms[4:8]
    amounts = {
        28: ("2058677.60", "391148.74", "2449826.34"),
        2800: ("205867760.00", "39114874.40", "244982634.40"),
    }
    if phase == "84":
        totals = ("Total", "VATAmount", "TotalGross")
        for name, value in zip(totals, amounts[count], strict=True):
            for node in tree.findall(".//{*}Totals/{*}" + name):
                node.text = value
    for number in range(1, count + 1):
        item = deepcopy(first)
        item.set("ID", f"item{phase}_{number:04d}")
        item.set("RNoPart", str(number))
        qty, price, pct, _, _, net = block[(number - 1) % len(block)]
        if phase == "83":
            item.find("{*}Qty").text = qty
        else:
            up = item.find("{*}UP")
            up.text = price
            discount = ET.Element(f"{{{ET.QName(item).namespace}}}DiscountPcnt")
            discount.text = pct
            up.addnext(discount)
            item.find("{*}IT").text = net
        items.append(item)
    yield "scale", ET.tostring(tree, encoding="utf-8")
    if phase == "83":
        xpath = quantity_path(count).replace("/", "/g:")
        (qty,) = tree.xpath(xpath, namespaces={"g": ET.QName(first).namespace})
        if qty.getparent() != items[-1] or qty.text != "1.000":
            raise ValueError("unexpected BVBS quantity or position")
        qty.text = "2.000"
        yield "scale-change", ET.tostring(tree, encoding="utf-8")


def fixtures(samples, root):
    for xsd, path, version, phase, family, _ in samples:
        if (path.parent.name, phase) in {("71", "83"), ("72", "84")}:
            for n in SIZES:
                for kind, data in build(path, phase, n):
                    target = root / "generated" / f"{kind}-{phase}-{n}.xml"
                    yield (xsd, target, version, phase, family, kind), data


def inputs(samples, root):
    for row, data in fixtures(samples, root):
        row[1].write_bytes(data)
        yield row


def verified_schemas(root):
    with (root / "cases.tsv").open(encoding="utf-8") as file:
        rows = [
            row
            for row in csv.reader(file, delimiter="\t")
            if row[5] in {"scale", "scale-change"}
        ]
    expected = []
    schemas = {}
    for row, data in fixtures(foreign(root / "files"), root):
        xsd, path, _, phase, _, _ = row
        if path.read_bytes() != data:
            raise ValueError(f"changed scale fixture: {path}")
        expected.append([*map(str, row), "True"])
        schemas[phase] = xsd
    if (
        len(rows) != 3 * len(SIZES)
        or set(schemas) != {"83", "84"}
        or sorted(rows) != sorted(expected)
    ):
        raise ValueError(
            "expected XSD verdicts for both sizes of X83, modified X83 and X84"
        )
    return schemas


def batch(op, calls):
    start = perf_counter_ns()
    for _ in range(calls):
        op()
    return perf_counter_ns() - start


def calibrate(op):
    op()
    calls = 1
    while (elapsed := batch(op, calls)) < 2_000_000:
        calls *= 2
    return max(3, (TARGET_NS * calls + elapsed - 1) // elapsed)


def write(doc, output):
    output.seek(0)
    data = doc.to_bytes()
    while data:
        written = output.write(data)
        if not written:
            raise OSError("incomplete GAEB write")
        data = data[written:]


def operations(root, count, request, response, output, saved):
    data = (root / "generated" / f"scale-83-{count}.xml").read_bytes()
    reply = (root / "generated" / f"scale-84-{count}.xml").read_bytes()
    edited = (root / "generated" / f"scale-change-83-{count}.xml").read_bytes()
    saved.write_bytes(data + b"stale tail")
    changed = gaeb.Document(edited)
    doc = gaeb.Document(data)
    bid = gaeb.Document(reply)
    assert not request.validate(doc) and not response.validate(bid)
    assert not doc.check_rules() and not bid.check_rules()
    assert not request.validate(changed) and not changed.check_rules()
    assert changed.to_bytes() == edited
    assert [(d.path, d.before, d.after) for d in doc.differences(changed)] == [
        (quantity_path(count) + "/text()[1]", "1.000", "2.000")
    ]
    assert not doc.check_bid(bid)
    assert len(doc.compare_bids([bid])) == count
    assert doc.to_bytes() == data and bid.to_bytes() == reply
    return {
        "read": lambda: gaeb.Document(data),
        "schema": lambda: request.validate(doc),
        "rules": doc.check_rules,
        "check_bid": lambda: doc.check_bid(bid),
        "differences": lambda: doc.differences(changed),
        "to_bytes": doc.to_bytes,
        "write": lambda: write(doc, output),
        "save": lambda: saved.write_bytes(doc.to_bytes()),
        "copy": lambda: memoryview(doc.to_bytes()).tobytes(),
    }


def rounds():
    for index in range(ROUNDS):
        for size in SIZES if index % 2 == 0 else reversed(SIZES):
            yield size, index


def measure_python(root, schemas):
    request = gaeb.Schema(schemas["83"])
    response = gaeb.Schema(schemas["84"])
    with ExitStack() as stack:
        outputs = {
            n: stack.enter_context(TemporaryFile(dir=root, buffering=0)) for n in SIZES
        }
        directory = Path(stack.enter_context(TemporaryDirectory(dir=root)))
        saved = {n: directory / f"save-{n}.xml" for n in SIZES}
        cases = {
            n: operations(root, n, request, response, outputs[n], saved[n])
            for n in SIZES
        }
        for name in OPERATIONS:
            calls = {n: calibrate(cases[n][name]) for n in SIZES}
            for n, index in rounds():
                yield name, n, index, calls[n], batch(cases[n][name], calls[n])
        for n, output in outputs.items():
            output.seek(0)
            expected = root / "generated" / f"scale-83-{n}.xml"
            assert output.read() == expected.read_bytes(), expected
            assert saved[n].read_bytes() == expected.read_bytes(), expected


def measure_rust(root, schemas):
    with TemporaryDirectory(dir=root) as tmp:
        timings = Path(tmp) / "rust-times.tsv"
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "--release",
                "-p",
                "bimrails-gaeb",
                "--test",
                "scaling",
                "--",
                "--ignored",
                "--exact",
                "scaling",
            ],
            env={
                **os.environ,
                "GAEB_SCALE": str(root),
                "GAEB_SCHEMA": str(schemas["83"]),
                "GAEB_BID_SCHEMA": str(schemas["84"]),
                "GAEB_TIMINGS": str(timings),
            },
            check=True,
        )
        with timings.open(encoding="utf-8") as file:
            for name, *values in csv.reader(file, delimiter="\t"):
                yield name, *map(int, values)


def matrix(rows):
    expected = ((name, n, i) for name in OPERATIONS for n, i in rounds())
    times = {}
    calls = {}
    for row, key in zip(rows, expected, strict=True):
        name, size, index, count, elapsed = row
        if (name, size, index) != key or count < 3 or elapsed <= 0:
            raise ValueError(f"invalid measurement {row}, expected {key}")
        if calls.setdefault((name, size), count) != count:
            raise ValueError(f"batch size changed for {name} at {size}")
        times.setdefault((name, size), []).append(Fraction(elapsed, count))
    return times


def summary(name, rust, python):
    samples = [times[name, n] for times in (rust, python) for n in SIZES]
    centers = [median(values) for values in samples]
    deviations = [
        median(abs(value - center) for value in values) / 1000
        for values, center in zip(samples, centers, strict=True)
    ]
    a, b, c, d = (value / 1000 for value in centers)
    return a, b, c, d, b / a, d / c, c - a, d - b, *deviations


def run(root):
    if not __debug__:
        raise RuntimeError("benchmark correctness checks require assertions")
    schemas = verified_schemas(root)
    stem = f"timing-{sys.platform}-{sys.version_info.major}.{sys.version_info.minor}"
    measurements = []
    with (root / f"{stem}-samples.tsv").open("w", encoding="utf-8") as file:
        print(
            "api",
            "operation",
            "items",
            "round",
            "calls",
            "elapsed_ns",
            sep="\t",
            file=file,
        )
        for api, measure in (("rust", measure_rust), ("python", measure_python)):
            rows = list(measure(root, schemas))
            measurements.append(matrix(rows))
            for row in rows:
                print(api, *row, sep="\t", file=file)
    failures = []
    with (root / f"{stem}.tsv").open("w", encoding="utf-8") as file:
        for output in (sys.stdout, file):
            print(
                "operation",
                "rust_us_1",
                "rust_us_100",
                "python_us_1",
                "python_us_100",
                "rust_ratio",
                "python_ratio",
                "python_minus_rust_us_1",
                "python_minus_rust_us_100",
                "rust_mad_us_1",
                "rust_mad_us_100",
                "python_mad_us_1",
                "python_mad_us_100",
                sep="\t",
                file=output,
            )
        for name in OPERATIONS:
            figures = summary(name, *measurements)
            for output in (sys.stdout, file):
                print(
                    name, *(f"{float(v):.6f}" for v in figures), sep="\t", file=output
                )
            if name != "copy" and max(figures[4:6]) > 100:
                failures.append(name)
    if failures:
        raise SystemExit(f"K14: scaling exceeded 100x for {', '.join(failures)}")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
