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
import edits
import prices
import reach
import xmlschema
from foreign import edition, foreign, select
from generate import Builder, collect, plans, values
from hypothesis import given, settings
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import entries


class Reference:
    def __init__(self, process):
        self.process = process
        self.count = Counter()
        self.edits = Counter()

    def validate(self, xsd, raw):
        request = [str(xsd), base64.b64encode(raw).decode("ascii")]
        print(json.dumps(request), file=self.process.stdin, flush=True)
        result = json.loads(self.process.stdout.readline())
        self.count[result is not None] += 1
        return result


schema = lru_cache(maxsize=8)(gaeb.Schema)


def located(errors):
    assert all(e.line > 0 and e.column > 0 and e.code for e in errors), errors


def fuzz(oracle, path, doc, draw):
    raw = doc.to_bytes()
    start = draw(st.integers(0, len(raw)))
    noise = draw(st.binary(min_size=1))
    changed = raw[:start] + noise + raw[start + len(noise) :]
    parsed, _ = check(oracle, path, changed)
    located(parsed.diagnostics)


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
        findings = doc.check_rules()
        located(findings)
        assert all(e.rule_source and e.message for e in findings)
    if fields is not None and not doc.diagnostics:
        for field, (name, lexical) in zip(doc.decimals, fields, strict=True):
            assert (field.name, field.lexical) == (name, lexical)
            assert isinstance(field.value, Decimal)
            assert field.value.as_tuple() == Decimal(lexical).as_tuple()
    return doc, fields is not None


def translated(oracle, source, result, xsd, expected):
    located(result.open)
    for loss in result.losses:
        assert loss.original and loss.reason and loss.path
        assert source[loss.offset : loss.offset + len(loss.original)] == loss.original
    raw = result.document.to_bytes()
    doc, valid = check(oracle, xsd, raw, expected)
    assert valid or result.open, (xsd, schema(xsd).validate(doc)[0].message)
    return doc


def content(raw, losses=()):
    kept = bytearray(raw)
    for loss in reversed(losses):
        del kept[loss.offset : loss.offset + len(loss.original)]
    root = ET.fromstring(bytes(kept))
    ns = f"{{{ET.QName(root).namespace}}}"
    fields = Counter()
    for node in root.iter("*"):
        path = tuple(n.tag.removeprefix(ns) for n in (node, *node.iterancestors()))[
            ::-1
        ]
        fields[path] += 1
        fields.update((path, key, value) for key, value in node.items())
        texts = (node.text, *(child.tail for child in node))
        fields.update((path, text) for text in texts if text and text.strip())
    return fields


def round_trip(oracle, xsd, doc, tree, version):
    original = doc.to_bytes()
    phase = doc.phase
    files = xsd.parent.parent
    target = select(files, version, phase)
    try:
        forward = doc.convert(version)
    except gaeb.GaebError as exc:
        located([exc])
        assert target is None and exc.message, exc
        assert doc.to_bytes() == original
        return
    assert target
    other = translated(
        oracle, original, forward, target[0], (version, phase, target[4])
    )
    release = edition(xsd)
    source = select(files, doc.version, phase, release)
    assert source
    back = other.convert_release(doc.version, release)
    expected = doc.version, phase, doc.family
    restored = translated(oracle, other.to_bytes(), back, source[0], expected)
    if forward.losses or back.losses:
        missing = content(original, forward.losses) - content(restored.to_bytes())
        if missing:
            # Return losses refer to offsets in the intermediate document.
            raw = other.to_bytes()
            reported = content(raw) - content(raw, back.losses)
            assert missing <= reported, (xsd, version, missing - reported)
    else:
        root = ET.fromstring(restored.to_bytes())
        assert ET.canonicalize(tree) == ET.canonicalize(root.getroottree())
    assert doc.to_bytes() == original


def render(row, entry, sample, pick):
    plan, overrides = sample
    builder = Builder(row, pick)
    builder.overrides = overrides
    return branches.node(builder, plan, (entry,))


def editing(oracle, xsd, doc, data):
    oracle.edits.update(
        edits.sequence(
            doc, data.draw, schema(xsd), lambda raw: check(oracle, xsd, raw)[1]
        )
    )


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
        doc, valid = check(oracle, x, ET.tostring(tree), (v, h, family))
        fuzz(oracle, x, doc, data.draw)
        if valid:
            round_trip(
                oracle, x, doc, tree, data.draw(st.sampled_from(sorted(versions)))
            )
            editing(oracle, x, doc, data)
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


def originals(oracle, files, match, attempts):
    @settings(max_examples=attempts, deadline=None, print_blob=True)
    @given(data=st.data())
    def exercise(row, doc, valid, data):
        x, path, _, _, _, tree = row
        fuzz(oracle, x, doc, data.draw)
        if valid:
            editing(oracle, x, doc, data)
        if tree.find(".//{*}IT") is not None:
            masked, ok = check(oracle, x, prices.masked(tree, data.draw))
            assert ok == valid, path
            counts[path] = prices.verify(doc, masked, tree, requests)

    inputs = list(foreign(files))
    assert inputs
    collect(r[-1] for r in inputs)
    counts = {}
    requests = {
        prices.identity(t): (gaeb.Document(p.read_bytes()), t)
        for _, p, _, phase, _, t in inputs
        if phase == "83"
    }
    for row in inputs:
        x, p, v, h, family, tree = row
        if match not in x.name:
            continue
        doc, valid = check(oracle, x, p.read_bytes(), (v, h, family))
        assert not doc.diagnostics, p
        parser = ET.XMLParser(no_network=True, resolve_entities=False)
        saved = ET.fromstring(doc.to_bytes(), parser)
        assert ET.canonicalize(tree) == ET.canonicalize(saved.getroottree())
        for version in sorted({r[1] for r in entries(files)} - {v}):
            round_trip(oracle, x, doc, tree, version)
        exercise(row, doc, valid)
    print("Published amounts by source file", dict(sum(counts.values(), Counter())))


def run(oracle, root, attempts, match):
    files = root / "files"
    originals(oracle, files, match, attempts)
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
    print("Edit outcomes", dict(oracle.edits))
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
