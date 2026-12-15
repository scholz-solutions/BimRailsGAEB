"""Integration properties on the installed Python binding and its Rust core."""

import base64
import json
import subprocess
from collections import Counter
from contextlib import contextmanager
from decimal import Decimal
from functools import lru_cache
from pathlib import Path

import bimrails_gaeb as gaeb
import branches
import edits
import reach
import xmlschema
from foreign import edition, select
from generate import Builder, plans
from hypothesis import find, settings
from hypothesis import strategies as st
from lxml import etree as ET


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
        identity(doc, expected)
        assert not doc.differences(doc)
        rules(doc)
    decimals(doc, fields)
    return doc, fields is not None


def identity(doc, expected):
    assert (doc.version, doc.phase, doc.family) == expected


def rules(doc):
    findings = doc.check_rules()
    located(findings)
    assert all(e.rule_source and e.message for e in findings)


def decimals(doc, fields):
    if fields is not None and not doc.diagnostics:
        for field, (name, lexical) in zip(doc.decimals, fields, strict=True):
            assert (field.name, field.lexical) == (name, lexical)
            assert isinstance(field.value, Decimal)
            assert field.value.as_tuple() == Decimal(lexical).as_tuple()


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


@lru_cache(maxsize=32)
def first(options):
    if isinstance(options, st.SearchStrategy):
        config = settings(database=None, derandomize=True)
        return find(options, lambda _: True, settings=config)
    return options[0]


def coverage(oracle, row, model, root, samples=None):
    entry = model.elements[root]
    if samples is None:
        samples = list(plans(model, entry))
    documents = []
    for sample in samples:
        raw = ET.tostring(render(row, entry, sample, first))
        expected = (row[1], row[2], row[4]) if root == "GAEB" else None
        assert check(oracle, row[0], raw, expected)[1], row
        documents.append(raw)
    seen, used = reach.observe(model, documents)
    elements, attrs = reach.declarations(entry)
    assert elements | attrs <= seen, (row, (elements | attrs) - seen)
    assert {d.type for d in elements | attrs} <= used
    return seen, used


def profile(oracle, folder, model, row, samples):
    source, v, h, ns, _ = row
    seen, used = coverage(oracle, row, model, "GAEB", samples)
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
        _, tested = coverage(oracle, (target, *row[1:]), probes, "TypeTests")
        assert {probes.types[name] for name in extra} <= tested
    counts = len(elements), len(attrs), len(reachable), len(extra)
    return source.parent.name, v, h, *counts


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
