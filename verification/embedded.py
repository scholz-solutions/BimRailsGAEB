"""GAEB 3.2–3.4 §§7.1–2, 7.5.2. Embed Sortsys X31 data in every ordinary LV phase."""

import re
from pathlib import Path

import bimrails_gaeb as gaeb
import invoices
import measurements
from profiles import entries


def attached(files, phase):
    source = (files / "sortsys/sortsys.x31").read_bytes()
    path = files / "sortsys" / ("sortsys.x" + phase.removesuffix("B"))
    data = path.read_bytes()
    if phase == "89B":
        data = invoices.supporting(data)
    descriptor = re.search(b"<QtyDetermInfo>.*?</QtyDetermInfo>", source)[0]
    data = data.replace(b"</BoQInfo>", descriptor + b"</BoQInfo>")
    for match in re.finditer(
        rb'<Item ID="([^"]+)"[^>]*>(<QtyDeterm>.*?</QtyDeterm>)</Item>', source
    ):
        start = data.index(b'<Item ID="' + match[1] + b'"')
        end = data.index(b"</Item>", start)
        data = data[:end] + match[2] + data[end:]
    assert data.count(b"<QtyDeterm>") == 6
    return data


def variants(data, phase):
    yield "ok", data
    if phase == "86":
        # XSD accepts two rows at the same address. REB 23.003 §2.2.5 does not.
        yield "row", data.replace(b'0001A1     "', b'0001A0     "', 1)
    if phase == "89":
        yield "method", data.replace(b"REB23003-2009", b"REB23003-2012", 1)


def run(root, verdicts):
    out = root / "embedded"
    out.mkdir(exist_ok=True)
    probe = out / "cases.tsv"
    expected = []
    with probe.open("w", encoding="utf-8") as stream:
        for x, v, h, _, family in entries(root / "files"):
            if v == "3.1" or h not in {*map(str, range(80, 88)), "89", "89B"}:
                continue
            data = invoices.adapt(attached(root / "files", h), x, v)
            for mode, body in variants(data, h):
                path = out / f"{v}-{mode}.X{h}"
                path.write_bytes(body)
                print(x, path, v, h, family, mode, sep="\t", file=stream)
                expected.append(mode != "method")
    decisions = verdicts(root, probe)
    assert len(expected) == 35
    assert [v == "valid" for v in decisions] == expected, decisions


def check(root):
    table = (
        (root / "measurements/sortsys.expected")
        .read_text(encoding="utf-8")
        .splitlines()
    )
    cases = (root / "embedded/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 35
    for line in cases:
        xsd, path, v, h, _, mode = line.split("\t")
        raw = Path(path).read_bytes()
        doc = gaeb.Document(raw)
        assert (doc.version, doc.phase) == (v, h)
        assert bool(gaeb.Schema(Path(xsd)).validate(doc)) == (mode == "method")
        if mode == "ok":
            rows = iter(table)
            values = doc.measurements()
            assert len(values) == 6
            for measure in values:
                measurements.verify(rows, measure)
            assert next(rows, None) is None
        else:
            try:
                doc.measurements()
            except ValueError as exc:
                assert str(exc).startswith(f"measurement.{mode} at "), exc
            else:
                raise AssertionError(path)
        assert doc.to_bytes() == raw
    print(len(cases), "embedded REB cases across X80–X89B")
