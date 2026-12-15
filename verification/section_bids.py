"""GAEB 3.1 §§2.8.2.3, 5.4, 3.2 §§4.6.6, 4.6.16, 3.3/3.4 §§4.6.7, 4.6.17."""

from copy import deepcopy
from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from awards import rows
from bid_discounts import schema_cases
from lxml import etree as ET
from preparation import reference
from tender import DATE, PROGRAM, name, xml


def split(path, version):
    tree = xml(path.read_bytes())
    first = tree.find(".//{*}BoQCtgy")
    second = deepcopy(first)
    second.set("ID", "section_2")
    second.set("RNoPart", "2" if version == "3.2" else "02")
    first.addnext(second)
    del first.find(".//{*}Itemlist")[5:]
    del second.find(".//{*}Itemlist")[:5]
    return tree


def controls(version, mode):
    # DuckDB 1.4.4: SUM(IT::DECIMAL(18,2)) by Sortsys items 1–5 / 6–11,
    # ROUND(total * (1 - pct * 0.01), 2) at each level, then ROUND(net * 0.19, 2).
    if mode == "fixed":
        first = ("DiscountAmt", "-0.01", "17468.07")
        second = ("DiscountPcnt", "50.00", "15579.34")
        bill = ("33047.41", "DiscountAmt", "123.45", "32923.96")
        tax, gross = "6255.55", "39179.51"
    else:
        first = ("DiscountPcnt", "-1.50", "17730.08")
        second = ("DiscountAmt", "100.00", "31058.67")
        if version == "3.1":
            bill = ("48788.75", "DiscountPcnt", "3.25", "47203.12")
            tax, gross = "8968.59", "56171.71"
        else:
            bill = ("48788.75", "DiscountPcnt", "3.123456", "47264.85")
            tax, gross = "8980.32", "56245.17"
    for key, fields in [
        ("boq", bill),
        ("section_1", ("17468.06", *first)),
        ("section_2", ("31158.67", *second)),
    ]:
        total, tag, value, net = fields
        yield key, "Total", total
        yield key, tag, value
        yield key, "TotAfterDisc", net
        if key == "boq":
            yield key, "VAT", "19.00"
            if version != "3.1":
                yield key, "VATAmount", tax
            yield key, "TotalGross", gross


def arguments(root, phase, table):
    address, lines = reference(root)
    values = {
        "bidder": gaeb.Bidder(*address),
        "prices": {key: Decimal(up) for key, (up, _) in lines.items()},
        "vat": Decimal("19.00"),
    }
    for field, tag in [
        ("section_discounts", "DiscountPcnt"),
        ("section_amounts", "DiscountAmt"),
    ]:
        values[field] = {key: Decimal(v) for key, t, v in table if t == tag}
    if phase == "85":
        values.update(permitted=True, statuses=dict.fromkeys(lines, "Modified"))
    return values


def reject(prepare, values, version, phase):
    rate = "1.001" if version == "3.1" else "1.0000001"
    bad = [
        ({"section_discounts": {"unknown": "2"}}, "phase.id"),
        ({"section_amounts": {"position_1_0": "2"}}, "phase.id"),
        ({"section_discounts": {"boq": rate}}, "phase.discount"),
        ({"section_amounts": {"section_2": "2.001"}}, "phase.discount"),
        ({"section_amounts": {"boq": "2"}}, "phase.input"),
    ]
    for fields, code in bad:
        variant = {
            k: {key: Decimal(value) for key, value in control.items()}
            for k, control in fields.items()
        }
        rejected(prepare, values | variant, code)
    partial = values["prices"].copy()
    del partial["position_1_5"]
    rejected(
        prepare,
        values
        | {"prices": partial, "section_amounts": {"section_2": Decimal("2.001")}},
        "phase.discount",
    )
    if phase == "85" and version in ("3.1", "3.2"):
        rejected(
            prepare, values | {"reference_name": "Basis", "vat": None}, "phase.input"
        )


def rejected(prepare, values, code):
    try:
        prepare(DATE, PROGRAM, **values)
    except ValueError as exc:
        assert code in str(exc), exc
    else:
        raise AssertionError(code)


def totals(doc):
    for group in xml(doc.to_bytes()).iter("{*}Totals"):
        node = group.getparent()
        if name(node) == "BoQInfo":
            node = node.getparent()
        for field in group:
            yield node.attrib["ID"], name(field), field.text


def verify(doc, expected):
    for actual, control in zip(totals(doc), expected, strict=True):
        assert actual[:2] == tuple(control[:2]), (actual, control)
        if actual[1].startswith("Discount"):
            assert actual[2] == control[2]
        else:
            assert Decimal(actual[2]) == Decimal(control[2])


def prepare(root, source, phase, version, mode):
    raw = source.read_bytes()
    doc = gaeb.Document(raw)
    offer = doc.prepare_bid if phase == "84" else doc.prepare_alternative
    pair = doc.check_bid if phase == "84" else doc.check_alternative
    table = list(controls(version, mode))
    values = arguments(root, phase, table)
    result = offer(DATE, PROGRAM, **values)
    assert not result.open and not pair(result.document)
    verify(result.document, table)
    if mode == "percent":
        reject(offer, values, version, phase)
    del values["prices"]["position_1_0"]
    draft = offer(DATE, PROGRAM, **values)
    assert [d.code for d in draft.open] == ["phase.price"]
    verify(draft.document, [row for row in table if row[0] == "section_2"])
    assert doc.to_bytes() == raw
    return result.document, draft.document


def generate(root, out):
    for key, v, x, y, z, path, _, _ in schema_cases(root):
        source = out / f"{key}.X83"
        source.write_bytes(ET.tostring(split(path, v), encoding="utf-8"))
        for phase, schema in [("84", y), ("85", z)]:
            for mode in ("fixed", "percent"):
                table = out / f"{v}-{mode}.tsv"
                with table.open("w", encoding="utf-8") as file:
                    for row in controls(v, mode):
                        print(*row, sep="\t", file=file)
                stem = out / f"{key}-{mode}-{phase}"
                full, draft = prepare(root, source, phase, v, mode)
                stem.with_suffix(".xml").write_bytes(full.to_bytes())
                stem.with_suffix(".draft").write_bytes(draft.to_bytes())
                yield x, schema, source, v, phase, mode, table, stem


def run(root, verdicts):
    out = root / "section_bids"
    out.mkdir(exist_ok=True)
    records = list(generate(root, out))
    assert len(records) == 20
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as file:
        for x, y, source, v, h, _, _, stem in records:
            print(x, source, v, "83", "Award", "section", sep="\t", file=file)
            for ext in (".xml", ".draft"):
                print(
                    y,
                    stem.with_suffix(ext),
                    v,
                    h,
                    "Award",
                    "section",
                    sep="\t",
                    file=file,
                )
    answers = verdicts(root, manifest)
    assert len(answers) == 3 * len(records)
    with (out / "cases.tsv").open("w", encoding="utf-8") as file:
        for i, row in enumerate(records):
            valid, full, draft = answers[3 * i : 3 * i + 3]
            assert valid == full == "valid", (row, valid, full)
            print(*row, int(draft == "valid"), sep="\t", file=file)


def check(root):
    schemas = cache(gaeb.Schema)
    records = list(rows(root / "section_bids/cases.tsv"))
    assert len(records) == 20
    for x, y, source, v, h, mode, table, stem, draft in records:
        assert list(rows(Path(table))) == [list(r) for r in controls(v, mode)]
        assert not schemas(Path(x)).validate(gaeb.Document(Path(source).read_bytes()))
        docs = prepare(root, Path(source), h, v, mode)
        for doc, ext, valid in zip(docs, (".xml", ".draft"), ("1", draft), strict=True):
            assert doc.to_bytes() == Path(stem).with_suffix(ext).read_bytes()
            assert (not schemas(Path(y)).validate(doc)) == (valid == "1")
