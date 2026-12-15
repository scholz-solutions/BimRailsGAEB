"""X83 identity fields. XML 1.0 §§2.5, 2.7, 4.1 and XSD 1.0 Part 2 §3.2.10."""

import re
from pathlib import Path

import bimrails_gaeb as gaeb
from conversion import header, rebase


def variants(data, identity, other):
    # The unused alias already points to the destination on the outward trip.
    alias = f'xmlns:old="{other}" '.encode()
    labeled = data.replace(b"<GAEB ", b"<GAEB " + alias, 1)
    yield "alias", labeled
    prefixed = labeled.replace(b'xmlns="', b'xmlns:g="', 1)
    yield "prefix", re.sub(rb"<(/?)([A-Za-z])", rb"<\1g:\2", prefixed)
    digit = identity.version[-1]
    field = f"<Version>{identity.version}</Version>".encode()
    for name, value in (
        ("comment", f"3.<!--verify-->{digit}"),
        ("cdata", f"3.<![CDATA[{digit}]]>"),
        ("reference", f"3.&#x{ord(digit):x};"),
    ):
        yield name, data.replace(field, f"<Version>{value}</Version>".encode())
    month = identity.release.encode()
    yield "spaces", data.replace(month, b" " + month + b" ", 1)


def flexible(out, inputs):
    # The 2007-06 tgVersDate accepts any xs:gYearMonth. 2008-05 is not an edition.
    schema, doc = inputs["3.1"]
    target, seed = inputs["3.2"]
    initial = doc.read_bytes()
    assert header(doc).release == "2007-06"
    for xsd, version, name, data in (
        (schema, "3.1", "flexible", initial.replace(b"2007-06", b"2008-05", 1)),
        (target, "3.2", "mapped", rebase(initial, header(doc), header(seed))),
        (schema, "3.1", "restored", initial),
    ):
        path = out / f"{name}.X83"
        path.write_bytes(data)
        yield xsd, path, version, "83", "Award", name


def run(root, rows, verdicts):
    out = root / "conversion_headers"
    out.mkdir(exist_ok=True)
    inputs = {
        v: (xsd, path)
        for xsd, path, v, h, _, kind, valid in rows
        if h == "83" and kind == "valid" and valid
    }
    xsd, seed = inputs["3.3"]
    old_xsd, old_seed = inputs["3.2"]
    current, old = header(seed), header(old_seed)
    raw = seed.read_bytes()
    probes = []
    for schema, identity, body in (
        (xsd, current, raw),
        (old_xsd, old, rebase(raw, current, old)),
    ):
        for name, sample in variants(body, identity, old.namespace):
            assert sample != body, name
            path = out / f"{name}-{identity.version}.X83"
            path.write_bytes(sample)
            probes.append((schema, path, identity.version, "83", "Award", name))
    probes.extend(flexible(out, inputs))
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for probe in probes:
            print(*probe, sep="\t", file=stream)
    assert verdicts(root, manifest) == ["valid"] * 15


def check(root):
    out = root / "conversion_headers"
    rows = (out / "probe.tsv").read_text(encoding="utf-8").splitlines()
    assert len(rows) == 15
    current, old = (gaeb.Schema(Path(rows[i].split("\t")[0])) for i in (0, 6))
    for line in rows[:6]:
        name = line.split("\t")[-1]
        raw = (out / f"{name}-3.3.X83").read_bytes()
        doc = gaeb.Document(raw)
        assert not current.validate(doc), name
        change = doc.convert("3.2")
        assert not change.losses and not change.open, name
        mapped = (out / f"{name}-3.2.X83").read_bytes()
        assert change.document.to_bytes() == mapped, name
        assert not old.validate(change.document), name
        restored = change.document.convert_release("3.3", "2021-05")
        assert not restored.losses and not restored.open, name
        assert restored.document.to_bytes() == raw == doc.to_bytes(), name
        assert not current.validate(restored.document), name
    check_flexible(out, gaeb.Schema(Path(rows[12].split("\t")[0])), old)
    print("Six lossless X83 headers and one reported 3.1 release change")


def check_flexible(out, legacy, target):
    raw = (out / "flexible.X83").read_bytes()
    doc = gaeb.Document(raw)
    assert not legacy.validate(doc)
    result = doc.convert("3.2")
    assert result.document.to_bytes() == (out / "mapped.X83").read_bytes()
    assert not result.open and not target.validate(result.document)
    (loss,) = result.losses
    assert loss.path == "/GAEB/GAEBInfo/VersDate"
    assert loss.original == b"<VersDate>2008-05</VersDate>"
    assert loss.offset == raw.index(loss.original)
    back = result.document.convert_release("3.1", "2007-06")
    assert not back.open and not back.losses and not legacy.validate(back.document)
    assert back.document.to_bytes() == (out / "restored.X83").read_bytes()
    assert doc.to_bytes() == raw
