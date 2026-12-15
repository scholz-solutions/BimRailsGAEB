"""Cross-check Rust and Python against independent XSD and canonical XML implementations."""

import argparse
import os
import subprocess
from collections import Counter
from decimal import Decimal
from functools import cache
from itertools import groupby
from pathlib import Path

import allocations
import alternative_awards
import alternatives
import award_pairs
import awards
import bid_comments
import bid_discounts
import bid_headers
import bid_intent
import bids
import bill_numbering
import bill_summary
import billing
import bimrails_gaeb as gaeb
import bvbs_ava
import bvbs_import
import bvbs_offer
import bvbs_tender
import bvbs_text
import calculations
import complement_keys
import components
import confirmation
import conversion
import conversion_headers
import cost_approaches
import costs
import descriptions
import difference_awards
import differences
import embedded
import encoding
import encoding_edits
import estimates
import extraction
import fuzz
import handles
import inquiry
import invoice_lump
import invoice_markup
import invoice_totals
import invoices
import item_digits
import lexical
import lot_edits
import lump
import markup
import markup_changes
import measurement_print
import measurements
import moving
import numbering
import order_reply
import order_rules
import orders
import preparation
import price_breakdown
import prices
import purchase
import purchase_calls
import reb_editions
import reconcile
import relations
import remark_answers
import renumber
import requirements
import scaling
import section_bids
import sequences
import sub_alternatives
import sub_offers
import sub_texts
import subnumbers
import supplement_awards
import supplements
import surcharges
import sustainability
import takeoff_rules
import tender
import threads
import time_bid
import time_contract
import tree_edits
import type_probes
import vat
from corpus import fingerprint, verify_corpus
from foreign import foreign, other_edition, reference_exports
from generate import generate
from lxml import etree as ET
from robustness import UNPARSABLE, duplicate_headers

OPERATIONS = {
    module.__name__: module
    for module in (
        invoice_markup,
        bid_comments,
        bid_discounts,
        bid_intent,
        bid_headers,
        bids,
        orders,
        inquiry,
        order_reply,
        purchase_calls,
        purchase,
        confirmation,
        order_rules,
        reb_editions,
        reconcile,
        difference_awards,
        differences,
        conversion_headers,
        conversion,
        supplements,
        tender,
        time_bid,
        time_contract,
        preparation,
        remark_answers,
        subnumbers,
        sustainability,
        alternatives,
        encoding,
        encoding_edits,
        estimates,
        cost_approaches,
        sub_offers,
        sub_alternatives,
        sub_texts,
        billing,
        bill_numbering,
        invoice_totals,
        bill_summary,
        bvbs_ava,
        bvbs_import,
        bvbs_offer,
        bvbs_tender,
        bvbs_text,
        markup,
        markup_changes,
        measurements,
        embedded,
        extraction,
        calculations,
        components,
        item_digits,
        section_bids,
        awards,
        supplement_awards,
        price_breakdown,
        complement_keys,
        award_pairs,
        alternative_awards,
        renumber,
        tree_edits,
        moving,
        lot_edits,
        sequences,
        fuzz,
        handles,
        invoice_lump,
        invoices,
        type_probes,
        relations,
    )
}


@cache
def validator(root):
    source = Path(__file__).with_name("Oracle.cs")
    output = root / "oracle"
    subprocess.run(
        ["dotnet", "build", source, "-c", "Release", "-o", output, "--nologo"],
        check=True,
    )
    return output / "Oracle.dll"


def verdicts(root, manifest):
    result = subprocess.run(
        ["dotnet", validator(root), manifest],
        check=True,
        stdout=subprocess.PIPE,
        encoding="utf-8",
    )
    return result.stdout.removesuffix("\n").split("\n")


def oracle(root, cases):
    manifest = root / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)
    rows = []
    for case, verdict in zip(cases, verdicts(root, manifest), strict=True):
        kind = case[-1]
        valid = verdict == "valid"
        if (
            kind != "foreign"
            and (
                kind in allocations.EXPECTED
                or kind in takeoff_rules.VALID
                or kind in requirements.VALID
                or kind in surcharges.EXPECTED
                or kind in numbering.CASES
                or kind in orders.CASES
                or kind in descriptions.EXPECTED
                or kind in costs.EXPECTED
                or kind in lump.EXPECTED
                or kind in bids.EXPECTED
                or kind in bids.KEYS
                or kind in bids.Q_CASES
                or kind in reconcile.CASES
                or kind
                in {
                    "catalogue-flat",
                    "project-nested",
                    "branch",
                    "scale",
                    "scale-change",
                    "reconcile",
                    "embedded",
                    "rounding",
                    "vat",
                    "wrong-discount",
                    "valid",
                    "hint",
                    "hint-odd",
                    "hint-late",
                    "split-dp",
                    "dp-token",
                    "no-invoice",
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


def canonical(data, *, deep=False):
    parser = ET.XMLParser(no_network=True, resolve_entities=False, huge_tree=deep)
    return ET.tostring(
        ET.fromstring(data, parser).getroottree(), method="c14n2", with_comments=True
    )


def check_identity(doc, path, version, phase, family, kind):
    if (
        kind in prices.EXPECTATIONS
        or kind in reconcile.CASES
        or kind in orders.CASES
        or kind in bids.EXPECTED
        or kind in bids.KEYS
        or kind in bids.Q_CASES
        or kind
        in (
            "scale",
            "scale-change",
            "reconcile",
            "embedded",
            "rounding",
            "vat",
            "wrong-discount",
            "lexical",
            "catalogue-flat",
            "catalogue-nested",
            "catalogue-no-part",
            "project-nested",
            "branch",
            "valid",
            "foreign",
            "wrong-edition",
            "date",
            "hint",
            "hint-odd",
            "hint-late",
            "hint-uri",
            "hint-date",
            "hint-no-ns",
            "split-dp",
            "dp-token",
            "no-invoice",
            "mixed-text",
            "extra-attributes",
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
        "dp-space": ("DP",),
        "release": ("VersDate",),
        "duplicate-release": ("VersDate",),
        "catalogue-dp": ("DP",),
        "date": ("Date",),
        "hint-date": ("Date",),
        "nested-dp": ("DP",),
        "duplicate-dp": ("DP",),
        "duplicate-header": ("GAEBInfo",),
        "multiple": ("Version", "Date", "DP"),
    }
    positions = {(e.line, e.column) for e in errors}
    token = {
        "utf8": b"\xff",
        "invalid-id": b'ID="bad id"',
        "catalogue-nested": b'<CostElement ID="part"',
        "catalogue-no-part": b'<CostElement ID="group"',
        "hint-uri": b"xsi:schemaLocation=",
        "hint-no-ns": b"xsi:noNamespaceSchemaLocation=",
    }.get(kind)
    if token:
        prefix = data[: data.index(token)].decode("utf-8")
        assert (
            prefix.count("\n") + 1,
            len(prefix.rsplit("\n", 1)[-1]) + 1,
        ) in positions
    for name in tags.get(kind, ()):
        token = f"<{name}>".encode()
        offset = (
            data.rindex(token) if kind.startswith("duplicate-") else data.index(token)
        )
        prefix = data[:offset].decode("utf-8")
        expected = (prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1)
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


def check_operations(root, names):
    for name in names:
        OPERATIONS[name].check(root)


def check_profiles(rows):
    expected = set()
    for xsd, path, version, phase, family, kind, valid in rows:
        if kind == "valid":
            namespace = ET.parse(xsd).getroot().attrib["targetNamespace"]
            assert valid and gaeb.Document(path.read_bytes()).namespace == namespace
            expected.add((version, phase, namespace, family))
    actual = gaeb.profiles()
    assert len(actual) == len(expected)
    assert {(p.version, p.phase, p.namespace, p.family) for p in actual} == expected


def check_python(rows, root, *, archive_print=False):
    check_profiles(rows)
    indices = iter(range(len(rows)))
    compared = 0
    located = Counter()
    for xsd, group in groupby(rows, lambda row: row[0]):
        schema = gaeb.Schema(xsd)
        for _, path, version, phase, family, kind, valid in group:
            data = path.read_bytes()
            doc = gaeb.Document(data)
            if kind not in UNPARSABLE:
                deep = kind == "nested-dp"
                assert canonical(doc.to_bytes(), deep=deep) == canonical(
                    data, deep=deep
                ), path
            assert doc.to_bytes() == data, path
            check_identity(doc, path, version, phase, family, kind)
            errors = schema.validate(doc)
            assert (not errors) == valid, (path, valid, [e.message for e in errors[:3]])
            assert all(e.line > 0 and e.column > 0 and e.code for e in errors), path
            check_locations(kind, data, errors, path)
            index = next(indices)
            if kind in {"lexical", "mixed-text", "extra-attributes"}:
                located[kind] += lexical.check(errors, root, index)
            prices.check(doc, kind, phase, root, index)
            if valid:
                compared += check_decimals(
                    doc, root / "cases.tsv.data/decimals" / f"{index}.tsv"
                )
    prices.check_rates()
    check_operations(root, OPERATIONS)
    measurement_print.check(root, archive=archive_print)
    threads.check(rows, root)
    if set(located) != {"lexical", "mixed-text", "extra-attributes"}:
        raise AssertionError("missing System.Xml locations")
    print(located["lexical"], "datatype violations located independently by System.Xml")
    print(located["mixed-text"], "text violations located independently by System.Xml")
    print(
        located["extra-attributes"],
        "attribute violations located independently by System.Xml",
    )
    if compared == 0:
        raise AssertionError("no XSD-typed decimal fields compared")
    print(f"{compared} decimal fields checked against XSD declarations and BigInteger")


def prepare(root):
    if not __debug__:
        raise RuntimeError("conformance checks require Python assertions")
    samples = list(foreign(root / "files"))
    cases = sorted(
        [
            *samples,
            *duplicate_headers(samples, root),
            *reference_exports(root),
            *generate(root),
            *prices.variants(samples, root),
            *prices.rounding_cases(samples, root),
            *vat.variants(samples, root),
            *bids.variants(samples, root),
            *orders.variants(samples, root),
            *scaling.inputs(samples, root),
        ]
    )
    cases = sorted(
        [
            *cases,
            *takeoff_rules.variants(cases, root),
            *allocations.variants(cases, root),
            *costs.variants(cases, root),
            *requirements.variants(cases, root),
            *surcharges.variants(cases, root),
            *reconcile.variants(cases, root),
        ]
    )
    cases = sorted([*cases, *lump.variants(cases, root)])
    cases = sorted([*cases, *numbering.variants(cases, root)])
    cases = sorted([*cases, *descriptions.variants(cases, root)])
    rows = oracle(root, sorted([*cases, *other_edition(samples, root / "files")]))
    prices.references(root, rows)
    bids.references(root, rows)
    orders.references(root, rows)
    reconcile.references(root, rows, verdicts)
    differences.references(root, rows)
    print("XSD verdicts", Counter((row[-2], row[-1]) for row in rows), flush=True)
    conversion_headers.run(root, rows, verdicts)
    conversion.run(root, rows, verdicts)
    return rows


def run(root):
    rows = prepare(root)
    type_probes.run(root, verdicts)
    conversion.audit(root, verdicts)
    supplements.run(root, rows, verdicts)
    tender.run(root, rows, verdicts)
    time_bid.run(root, rows, verdicts)
    time_contract.run(root, rows, verdicts)
    preparation.run(root, rows, verdicts)
    subnumbers.run(root, verdicts)
    sustainability.run(root, verdicts)
    encoding.run(root, rows, verdicts)
    encoding_edits.run(root, rows, verdicts)
    estimates.run(root, rows, verdicts)
    inquiry.run(root, rows, verdicts)
    order_reply.run(root, rows, verdicts)
    purchase_calls.run(root, rows, verdicts)
    purchase.run(root, rows, verdicts)
    confirmation.run(root, rows, verdicts)
    invoice_lump.run(root, verdicts)
    invoices.run(root, verdicts)
    calculations.run(root, rows, verdicts)
    cost_approaches.run(root, verdicts)
    billing.run(root, verdicts)
    order_rules.run(root, rows, verdicts)
    bill_numbering.run(root, verdicts)
    invoice_totals.run(root, verdicts)
    bill_summary.run(root, verdicts)
    bvbs_ava.run(root, rows, verdicts)
    bvbs_import.run(root, rows, verdicts)
    bvbs_offer.run(root, rows, verdicts)
    alternatives.run(root, verdicts)
    bvbs_tender.run(root, rows, verdicts)
    bvbs_text.run(root, rows, verdicts)
    markup.run(root, rows, verdicts)
    invoice_markup.run(root, verdicts)
    bid_comments.run(root, verdicts)
    bid_discounts.run(root, verdicts)
    bid_intent.run(root, verdicts)
    bid_headers.run(root, verdicts)
    markup_changes.run(root, rows, verdicts)
    measurements.run(root, rows, verdicts)
    embedded.run(root, verdicts)
    extraction.run(root, verdicts)
    reb_editions.run(root, rows, verdicts)
    components.run(root, rows, verdicts)
    item_digits.run(root, verdicts)
    section_bids.run(root, verdicts)
    awards.run(root, verdicts)
    remark_answers.run(root, verdicts)
    supplement_awards.run(root, verdicts)
    price_breakdown.run(root, verdicts)
    complement_keys.run(root, verdicts)
    sub_offers.run(root, verdicts)
    sub_alternatives.run(root, verdicts)
    sub_texts.run(root, verdicts)
    award_pairs.run(root, verdicts)
    alternative_awards.run(root, verdicts)
    difference_awards.run(root, verdicts)
    renumber.run(root, rows, verdicts)
    tree_edits.run(root, rows, verdicts)
    relations.references(root)
    moving.run(root, rows, verdicts)
    lot_edits.run(root, verdicts)
    sequences.run(root, verdicts)
    fuzz.run(root, rows, verdicts)
    check_python(rows, root, archive_print=True)
    (root / "corpus.sha256").write_text(fingerprint(root), encoding="ascii")
    check_rust(root)


def check_rust(root, selected=()):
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
            *(["--exact", *selected] if selected else []),
        ],
        check=True,
        env={**os.environ, "GAEB_CASES": str(root / "cases.tsv")},
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument(
        "--only",
        nargs="+",
        choices=sorted(OPERATIONS),
        help="Replay selected operations using existing validated inputs",
    )
    args = parser.parse_args()
    root = args.corpus.resolve()
    if not args.only:
        run(root)
        return
    if not __debug__:
        raise RuntimeError("conformance checks require Python assertions")
    verify_corpus(root)
    selected = list(dict.fromkeys(args.only))
    print("Partial replay:", *selected, flush=True)
    check_operations(root, selected)
    check_rust(root, selected)


if __name__ == "__main__":
    main()
