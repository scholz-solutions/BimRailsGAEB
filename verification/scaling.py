"""K14. Measure the same public operations on a BVBS bill with 1× and 100× positions."""

import os
import subprocess
import sys
from collections import defaultdict
from copy import deepcopy
from decimal import Decimal
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import bimrails_gaeb as gaeb
from check import check, reference
from foreign import foreign
from lxml import etree as ET


def bills(path, count):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    first = tree.find(".//{*}Itemlist/{*}Item")
    items = first.getparent()
    for category in first.iterancestors("{*}BoQCtgy"):
        category.getparent()[:] = [category]
        category.set("RNoPart", "1")
    items[:] = []
    for i in range(1, count + 1):
        item = deepcopy(first)
        item.set("ID", f"item{i:04d}")
        item.set("RNoPart", str(i))
        items.append(item)
    yield ET.tostring(tree, encoding="utf-8")
    qty = items[-1].find("{*}Qty")
    qty.text = str(Decimal(qty.text) + 1)
    yield ET.tostring(tree, encoding="utf-8")


def measure(op):
    times = []
    for _ in range(9):
        calls = 0
        start = perf_counter_ns()
        while calls < 3 or perf_counter_ns() - start < 40_000_000:
            op()
            calls += 1
        times.append((perf_counter_ns() - start) / calls)
    return median(times)


def compare(xsd, docs, folder):
    doc, other = docs
    raw = doc.to_bytes()
    path = folder / "output"
    env = dict(os.environ, GAEB_SCHEMA=str(xsd), GAEB_OUTPUT=str(path))
    for key, source in zip(["GAEB_INPUT", "GAEB_OTHER"], docs, strict=True):
        (folder / key).write_bytes(source.to_bytes())
        env[key] = str(folder / key)
    lines = subprocess.check_output(
        ["cargo", "bench", "--locked", "--bench", "scaling"], env=env, text=True
    )
    native = defaultdict(list)
    for line in lines.splitlines():
        name, ns = line.split()
        native[name].append(int(ns))
    assert path.read_bytes() == raw
    schema = gaeb.Schema(xsd)
    with path.open("r+b", buffering=0) as f:

        def write():
            f.seek(0)
            written = f.write(doc.to_bytes())
            assert written == len(raw)

        ops = {
            "read": lambda: gaeb.Document(raw),
            "schema": lambda: schema.validate(doc),
            "rules": doc.check_rules,
            "differences": lambda: doc.differences(other),
            "to_bytes": doc.to_bytes,
            "write": write,
            "save": lambda: path.write_bytes(doc.to_bytes()),
        }
        assert native.keys() == ops.keys()
        return {name: (median(native[name]), measure(op)) for name, op in ops.items()}


def run(root):
    ((xsd, source, *_),) = [
        r for r in foreign(root / "files") if r[1].parent.name == "71" and r[3] == "83"
    ]
    results = []
    with reference(root) as oracle, TemporaryDirectory(dir=root) as tmp:
        for n in (28, 2800):
            pairs = [check(oracle, xsd, raw) for raw in bills(source, n)]
            assert all(valid and not doc.check_rules() for doc, valid in pairs)
            docs = [doc for doc, _ in pairs]
            assert len(docs[0].differences(docs[1])) == 1
            results.append(compare(xsd, docs, Path(tmp)))
    failures = []
    with (root / f"timing-{sys.platform}-{sys.version_info.minor}.tsv").open(
        "w"
    ) as log:
        print(
            "operation\trust_ratio\tpython_ratio\toverhead_ns_1\toverhead_ns_100",
            file=log,
        )
        for name, (r, p) in results[0].items():
            big_r, big_p = results[1][name]
            ratios = big_r / r, big_p / p
            print(name, *ratios, p - r, big_p - big_r, sep="\t", file=log)
            if max(ratios) > 100:
                failures.append(name)
    if failures:
        raise SystemExit(f"K14 exceeds 100x: {failures}")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
