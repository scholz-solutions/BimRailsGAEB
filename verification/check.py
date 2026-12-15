"""Integration properties on the installed Python binding and its Rust core."""

import argparse
import base64
import json
import subprocess
from collections import Counter
from contextlib import contextmanager
from decimal import Decimal
from functools import cache, lru_cache
from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
import branches
import reach
import xmlschema
from foreign import foreign
from generate import Builder, collect, plans, values
from hypothesis import given, settings
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import entries


class Reference:
    def __init__(self, process):
        self.process = process
        self.count = Counter()

    def validate(self, xsd, raw):
        request = [str(xsd), base64.b64encode(raw).decode("ascii")]
        print(json.dumps(request), file=self.process.stdin, flush=True)
        result = json.loads(self.process.stdout.readline())
        self.count[result is not None] += 1
        return result


schema = lru_cache(maxsize=8)(gaeb.Schema)


def located(errors):
    assert all(e.line > 0 and e.column > 0 and e.code for e in errors), errors


def check(oracle, path, raw, expected=None):
    fields = oracle.validate(path, raw)
    doc = gaeb.Document(raw)
    assert doc.to_bytes() == raw
    errors = schema(path).validate(doc)
    assert (not errors) == (fields is not None), (path, errors[:1])
    located(errors)
    if expected:
        assert (doc.version, doc.phase, doc.family) == expected
        assert not doc.differences(doc)
        located(doc.check_rules())
    if fields is not None and not doc.diagnostics:
        for field, (name, lexical) in zip(doc.decimals, fields, strict=True):
            assert (field.name, field.lexical) == (name, lexical)
            assert isinstance(field.value, Decimal)
            assert field.value.as_tuple() == Decimal(lexical).as_tuple()
    return doc, fields is not None


def render(row, entry, sample, pick):
    plan, overrides = sample
    builder = Builder(row, pick)
    builder.overrides = overrides
    return branches.node(builder, plan, (entry,))


def explore(oracle, row, entry, samples, attempts):
    x, v, h, ns, family = row
    catalog = list(entries(x.parent.parent))
    versions = {r[1] for r in catalog} - {v}
    phases = {r[2] for r in catalog} - {r[2] for r in catalog if r[3] == ns}

    @settings(max_examples=attempts, deadline=None, print_blob=True)
    @given(st.data())
    def property_test(data):
        @cache
        def pick(xs):
            return data.draw(st.sampled_from(xs)) if len(xs) > 1 else xs[0]

        tree = render(row, entry, data.draw(st.sampled_from(samples)), pick)
        check(oracle, x, ET.tostring(tree), (v, h, family))
        for path, options in (("GAEBInfo/Version", versions), (f"{family}/DP", phases)):
            field = tree.find(path, namespaces={None: ns})
            original = field.text
            field.text = pick(tuple(sorted(options)))
            bad, _ = check(oracle, x, ET.tostring(tree))
            assert bad.diagnostics
            located(bad.diagnostics)
            field.text = original
        node = data.draw(st.sampled_from(list(tree.iterdescendants())))
        node.getparent().remove(node)
        check(oracle, x, ET.tostring(tree))
        tree.set("unknown" + data.draw(st.uuids()).hex, "")
        assert not check(oracle, x, ET.tostring(tree))[1]

    property_test()


def coverage(oracle, row, model, root):
    entry = model.elements[root]
    samples = list(plans(model, entry))
    documents = []
    for sample in samples:
        raw = ET.tostring(render(row, entry, sample, lambda xs: xs[0]))
        expected = (row[1], row[2], row[4]) if root == "GAEB" else None
        assert check(oracle, row[0], raw, expected)[1], row
        documents.append(raw)
    seen, used = reach.observe(model, documents)
    elements, attrs = reach.declarations(entry)
    assert elements | attrs <= seen, (row, (elements | attrs) - seen)
    assert {d.type for d in elements | attrs} <= used
    return samples, seen, used


def profile(oracle, folder, model, row, attempts):
    source, v, h, ns, _ = row
    samples, seen, used = coverage(oracle, row, model, "GAEB")
    elements, attrs, static, dynamic = reach.components(model)
    assert elements | attrs <= seen
    named = set(model.types.values())
    reachable = named & {b for t in static | dynamic for b in reach.types(t)}
    assert reachable <= used, (row, reachable - used)
    extra = sorted(t.local_name for t in named - reachable)
    if extra:
        target = folder / f"{source.parent.name}-{v}-{h}.xsd"
        reach.wrapper(source, target, ns, extra)
        probes = xmlschema.XMLSchema10(target, validation="lax", allow="local")
        _, _, tested = coverage(oracle, (target, *row[1:]), probes, "TypeTests")
        assert {probes.types[name] for name in extra} <= tested
    explore(oracle, row, model.elements["GAEB"], samples, attempts)
    counts = len(elements), len(attrs), len(reachable), len(extra)
    return source.parent.name, v, h, *counts


def amounts(oracle, xsd, tree):
    expected = {}
    for item in tree.iter("{*}Item"):
        total = item.find("{*}IT")
        if total is not None and item.findtext("{*}Qty") and item.findtext("{*}UP"):
            expected[item.attrib["ID"]] = Decimal(total.text)
            item.remove(total)
    if expected:
        doc, _ = check(oracle, xsd, ET.tostring(tree, encoding="utf-8"))
        actual = dict(doc.item_amounts())
        for key, value in expected.items():
            assert isinstance(actual[key], Decimal) and actual[key] == value, key
    return len(expected)


def run(oracle, root, attempts, match):
    files = root / "files"
    inputs = list(foreign(files))
    assert inputs
    collect(r[-1] for r in inputs)
    prices = 0
    for x, p, v, h, family, tree in inputs:
        if match not in x.name:
            continue
        doc, _ = check(oracle, x, p.read_bytes(), (v, h, family))
        assert not doc.diagnostics, p
        parser = ET.XMLParser(no_network=True, resolve_entities=False)
        saved = ET.fromstring(doc.to_bytes(), parser)
        assert ET.canonicalize(tree) == ET.canonicalize(saved.getroottree())
        prices += amounts(oracle, x, tree)
    print(f"{prices} item totals from source files")
    folder = root / "types"
    folder.mkdir(exist_ok=True)
    visited = 0
    with (root / "coverage.tsv").open("w", encoding="utf-8", newline="") as out:
        fields = (
            "archive version phase elements attributes reachable_named isolated_named"
        )
        print(*fields.split(), sep="\t", file=out)
        for x, group in groupby(entries(files), lambda r: r[0]):
            if match not in x.name:
                continue
            print(x.name, flush=True)
            model = xmlschema.XMLSchema10(x, validation="lax", allow="local")
            for row in group:
                result = profile(oracle, folder, model, row, attempts)
                print(*result, sep="\t", file=out, flush=True)
                visited += 1
            values.cache_clear()
    assert visited
    print(
        f"{visited} profiles, {oracle.count[True]} valid, {oracle.count[False]} invalid"
    )


@contextmanager
def reference(root):
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    out = root / "oracle"
    src = Path(__file__).with_name("Oracle.cs")
    subprocess.run(["dotnet", "build", src, "-o", out, "--nologo"], check=True)
    with subprocess.Popen(
        ["dotnet", out / "Oracle.dll"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    ) as proc:
        yield Reference(proc)
    if proc.returncode:
        raise RuntimeError("reference validator failed")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("--examples", type=int, default=5)
    parser.add_argument("--match", default="")
    args = parser.parse_args()
    root = args.directory.resolve()
    with reference(root) as oracle:
        run(oracle, root, args.examples, args.match)


if __name__ == "__main__":
    main()
