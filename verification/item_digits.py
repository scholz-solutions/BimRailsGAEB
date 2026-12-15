"""GAEB 3.1–3.4 §2.1.2, tgItem. GAEB 42 X83/X84 and Sortsys X89/B."""

from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from invoices import originals
from lxml import etree as ET
from tender import xml

# XSD 1.0 §4.3.11–12 allows unused fractional digits in the integer part.
QUANTITY = "item.quantity-digits", "99999999.999", "100000000"
PRICE = "item.price-digits", "9999999999.999", "10000000000"
TOTAL = "item.total-digits", "99999999999.99", "100000000000"


def sources(root):
    for x, y, request, bid, version, *_ in rows(root / "components/cases.tsv"):
        if "-gaps" in Path(request).stem:
            fields = {"UPComp6": PRICE}
        else:
            yield (
                x,
                Path(request).read_bytes(),
                version,
                "83",
                "Award",
                {"Qty": QUANTITY},
            )
            fields = {"UP": PRICE, "UPComp1": PRICE, "UPComp4": PRICE, "IT": TOTAL}
        yield y, Path(bid).read_bytes(), version, "84", "Award", fields
    for _, xsd, version, phase, _, bill in originals(root):
        yield xsd, bill, version, phase, "Invoice", {"BillQty": QUANTITY}


def variants(code, inside, outside):
    yield "+000" + inside, "-"
    yield "-00" + inside, "-"
    yield outside, code
    yield "-0" + outside + ".0", code


def run(root, verdicts):
    out = root / "item_digits"
    out.mkdir(exist_ok=True)
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for i, (xsd, raw, v, phase, family, fields) in enumerate(sources(root)):
            for field, limits in fields.items():
                tree = xml(raw)
                node = tree.find(".//{*}Item/{*}" + field)
                for n, (value, code) in enumerate(variants(*limits)):
                    node.text = value
                    data = ET.tostring(tree, encoding="utf-8")
                    path = out / f"{i}-{field}-{n}.X{phase}"
                    path.write_bytes(data)
                    site = "-" if code == "-" else locations(data, tree)[node]
                    print(
                        xsd, path, v, phase, family, code, site, sep="\t", file=stream
                    )
    assert verdicts(root, manifest) == ["valid"] * 128


def check(root):
    cases = list(rows(root / "item_digits/cases.tsv"))
    assert len(cases) == 128
    for xsd, group in groupby(cases, lambda r: r[0]):
        schema = gaeb.Schema(Path(xsd))
        for _, path, _, _, _, code, site in group:
            doc = gaeb.Document(Path(path).read_bytes())
            assert not schema.validate(doc), path
            found = [
                (d.code, f"{d.line}:{d.column}")
                for d in doc.check_rules()
                if d.code.startswith("item.") and d.code.endswith("-digits")
            ]
            expected = [] if code == "-" else [(code, site)]
            assert found == expected, (path, found, expected)
