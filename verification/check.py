"""Cross-check Rust and Python against independent XSD and canonical XML implementations."""

import os
import subprocess
import sys
from collections import Counter
from decimal import Decimal
from itertools import groupby
from pathlib import Path

import bids
import bimrails_gaeb as gaeb
import lexical
import lump
import numbering
import prices
import scaling
import threads
from generate import generate
from lxml import etree as ET
from profiles import entries
from robustness import UNPARSABLE


def entry(catalog, source, version, phase):
    candidates = [row for row in catalog if row[1:3] == (version, phase)]
    if version == "3.1":
        old = source == "42"
        archive = ("40" if old else "33") if phase == "84" else ("39" if old else "32")
        candidates = [row for row in candidates if row[0].parent.name == archive]
    elif phase == "31" and version == "3.3":
        candidates = [row for row in candidates if row[0].parent.name == "20"]
    ((schema, _, _, _, family),) = candidates
    return schema, family


def foreign(files):
    catalog = list(entries(files))
    versions = {
        **dict.fromkeys(["34", "42", "86", "87", "88", "91", "92"], "3.1"),
        **dict.fromkeys(
            ["28", "66", "67", "68", "71", "72", "76", "77", "82", "83"], "3.2"
        ),
        **dict.fromkeys(["47", "48", "49", "52", "53", "57", "58", "62", "63"], "3.3"),
    }
    for doc in sorted(files.glob("*/*")):
        ext = doc.suffix.upper()
        if doc.name.startswith("._") or not ext.startswith(".X") or ext == ".XSD":
            continue
        source = doc.parent.name
        version = versions[source]
        phase = ext[2:]
        schema, family = entry(catalog, source, version, phase)
        yield schema, doc, version, phase, family, "foreign"


def oracle(root, cases):
    manifest = root / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)
    result = subprocess.run(
        [
            "java",
            Path(__file__).with_name("Oracle.java"),
            root / "downloads/catalog.xml",
            manifest,
        ],
        check=True,
        capture_output=False,
        stdout=subprocess.PIPE,
        text=True,
    )
    rows = []
    for case, verdict in zip(cases, result.stdout.splitlines(), strict=True):
        kind = case[-1]
        valid = verdict == "valid"
        if (
            kind != "foreign"
            and (
                kind in numbering.CASES
                or kind in lump.EXPECTED
                or kind in bids.EXPECTED
                or kind in bids.Q_CASES
                or kind
                in {
                    "branch",
                    "scale",
                    "rounding",
                    "valid",
                    "hint",
                    "components",
                    "components-legacy",
                    "not-offered",
                }
            )
            != valid
        ):
            raise ValueError(f"{case[1]}: {verdict}")
        rows.append((*case, valid))
    with manifest.open("w", encoding="utf-8") as stream:
        for row in rows:
            print(*row, sep="\t", file=stream)
    return rows


def canonical(data):
    parser = ET.XMLParser(no_network=True, resolve_entities=False)
    return ET.tostring(
        ET.fromstring(data, parser).getroottree(), method="c14n2", with_comments=True
    )


def check_identity(doc, path, version, phase, family, kind):
    if (
        kind in prices.EXPECTATIONS
        or kind in bids.EXPECTED
        or kind in bids.Q_CASES
        or kind
        in (
            "scale",
            "rounding",
            "lexical",
            "branch",
            "valid",
            "foreign",
            "date",
            "hint",
            "invalid-id",
        )
    ):
        assert not doc.diagnostics, (path, [d.message for d in doc.diagnostics])
        assert (doc.version, doc.phase, doc.family) == (
            version,
            phase,
            family,
        ), path
    else:
        assert doc.diagnostics, path
        try:
            _ = doc.phase
        except ValueError:
            pass
        else:
            raise AssertionError(path)


def check_locations(kind, data, errors, path):
    tags = {
        "version": ("Version",),
        "phase": ("DP",),
        "date": ("Date",),
        "multiple": ("Version", "Date", "DP"),
    }
    positions = {(e.line, e.column) for e in errors}
    if kind in {"utf8", "invalid-id"}:
        token = b"\xff" if kind == "utf8" else b'ID="bad id"'
        prefix = data[: data.index(token)].decode("utf-8")
        assert (
            prefix.count("\n") + 1,
            len(prefix.rsplit("\n", 1)[-1]) + 1,
        ) in positions
    for name in tags.get(kind, ()):
        token = f"<{name}>".encode()
        offset = data.index(token)
        expected = (
            data[:offset].count(b"\n") + 1,
            offset - data.rfind(b"\n", 0, offset),
        )
        assert expected in positions, (path, name, expected, positions)


def check_decimals(doc, source):
    fields = doc.decimals
    expected = source.read_text(encoding="utf-8").splitlines()
    for field, row in zip(fields, expected, strict=True):
        name, lexical, numeric = row.split("\t")
        assert field.name == name
        assert field.lexical == lexical.encode("ascii").decode("unicode_escape")
        assert isinstance(field.value, Decimal)
        assert field.value == Decimal(numeric)
        assert field.value.as_tuple() == Decimal(field.lexical).as_tuple()
    return len(fields)


def check_python(rows, root):
    indices = iter(range(len(rows)))
    compared = 0
    located = 0
    for xsd, group in groupby(rows, lambda row: row[0]):
        schema = gaeb.Schema(xsd)
        for _, path, version, phase, family, kind, valid in group:
            data = path.read_bytes()
            doc = gaeb.Document(data)
            if kind not in UNPARSABLE:
                assert canonical(doc.to_bytes()) == canonical(data), path
            assert doc.to_bytes() == data, path
            check_identity(doc, path, version, phase, family, kind)
            errors = schema.validate(doc)
            assert (not errors) == valid, (path, valid, [e.message for e in errors[:3]])
            assert all(e.line > 0 and e.column > 0 and e.code for e in errors), path
            check_locations(kind, data, errors, path)
            index = next(indices)
            if kind == "lexical":
                located += lexical.check(errors, root, index)
            prices.check(doc, kind, phase, root, index)
            if valid:
                compared += check_decimals(doc, root / "decimals" / f"{index}.tsv")
    prices.check_rates()
    bids.check(root)
    threads.check(rows)
    if located == 0:
        raise AssertionError("no individual datatype violations checked")
    print(located, "datatype violations located independently by Xerces")
    if compared == 0:
        raise AssertionError("no XSD-typed decimal fields compared")
    print(f"{compared} decimal fields checked against Xerces and java.math.BigDecimal")


def run(root):
    if not __debug__:
        raise RuntimeError("conformance checks require Python assertions")
    samples = list(foreign(root / "files"))
    cases = sorted(
        [
            *samples,
            *generate(root),
            *prices.variants(samples, root),
            *prices.rounding_cases(samples, root),
            *bids.variants(samples, root),
            *scaling.inputs(samples, root),
        ]
    )
    cases = sorted([*cases, *lump.variants(cases, root)])
    cases = sorted([*cases, *numbering.variants(cases, root)])
    rows = oracle(root, cases)
    prices.references(root, rows)
    bids.references(root, rows)
    print("XSD verdicts", Counter((row[-2], row[-1]) for row in rows), flush=True)
    check_python(rows, root)
    subprocess.run(
        [
            "cargo",
            "test",
            "--release",
            "-p",
            "bimrails-gaeb",
            "--test",
            "corpus",
            "--",
            "--ignored",
        ],
        check=True,
        env={**os.environ, "GAEB_CASES": str(root / "cases.tsv")},
    )


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
