"""Ordnungszahlen in tender replies, takeoffs and invoices."""

from itertools import chain, groupby
from pathlib import Path

import bid_depth
import bimrails_gaeb as gaeb
import invoice_oz
import measurement_oz
from awards import rows


def run(root, verdicts):
    out = root / "numbering"
    out.mkdir(exist_ok=True)
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for case in chain(
            bid_depth.variants(root),
            measurement_oz.variants(root),
            invoice_oz.variants(root),
        ):
            print(*case, sep="\t", file=stream)
    assert verdicts(root, manifest) == ["valid"] * 153


def check(root):
    cases = list(rows(root / "numbering/cases.tsv"))
    assert len(cases) == 153
    for xsd, group in groupby(cases, lambda r: r[0]):
        schema = gaeb.Schema(Path(xsd))
        for _, path, version, phase, _, _, expected in group:
            doc = gaeb.Document(Path(path).read_bytes())
            assert (doc.version, doc.phase) == (version, phase) and not doc.diagnostics
            assert not schema.validate(doc), path
            errors = [
                f"{d.code}@{d.line}:{d.column}"
                for d in doc.check_rules()
                if d.code.startswith("oz.")
            ]
            assert errors == expected.lstrip("-").split(), (path, errors, expected)
