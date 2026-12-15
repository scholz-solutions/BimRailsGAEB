"""GAEB 3.2/3.3 §4.5.1 S. 34, 3.4 §4.5.1 S. 35. Sortsys X86/X89."""

from decimal import Decimal
from functools import cache
from pathlib import Path

import billing
import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import DATE, PROGRAM, xml
from valuation import amounts

# X86 LumpSumItem, X89/B LumpSumItem, BillQty, omit UP.
CASES = (
    (True, False, "-0.500", False),
    (True, False, "0.500", False),
    (True, True, "1.000", False),
    (True, False, "1.001", False),
    (True, True, "1.001", False),
    (True, False, "1.001", True),
    (False, False, "1.001", False),
)


def totals():
    quantities = sorted({"1.000", "2.000"} | {q for _, _, q, _ in CASES})
    net = amounts([("Item", q, "1000.000", "0") for q in quantities])
    gross = amounts([("MarkupItem", str(n), "119.00", "0") for n in net.values()])
    return dict(
        zip(quantities, zip(net.values(), gross.values(), strict=True), strict=True)
    )


def single(raw, marked, tag, qty, sums, omit=False):
    tree = xml(raw)
    items = tree.find(".//{*}Itemlist")
    del items[1:]
    item = items[0]
    if marked:
        marker = ET.Element(f"{{{ET.QName(item).namespace}}}LumpSumItem")
        marker.text = "Yes"
        item.insert(0, marker)
    field = item.find("{*}" + tag)
    field.text = qty
    price = item.find("{*}UP")
    price.text = "1000.000"
    if omit:
        item.remove(price)
    net, gross = sums[qty]
    item.find("{*}IT").text = str(net)
    for node in tree.iter("{*}Total"):
        node.text = str(net)
    for node in tree.iter("{*}TotalGross"):
        node.text = str(gross)
    data = ET.tostring(tree, encoding="utf-8")
    points = locations(data, tree)
    return data, item.attrib["ID"], points[item if tag == "Qty" else field]


def prepare(source, phase, header, key, qty):
    result = source.prepare_invoice(
        phase, DATE, PROGRAM, quantities={key: Decimal(qty)}, details=header
    )
    assert not result.open
    assert not source.check_invoice(result.document)
    assert xml(result.document.to_bytes()).findtext(".//{*}BillQty") == qty
    return result.document


def inputs(root, out):
    sums = totals()
    for x, y, v, h, a, b in billing.pairs(root):
        for i, (lump, marked, qty, omit) in enumerate(CASES):
            case = out / f"{v}-{h}-{i}"
            case.mkdir(exist_ok=True)
            contract, key, order = single(
                a, lump, "Qty", "1.000" if lump else "2.000", sums
            )
            bill, _, billed = single(b, marked, "BillQty", qty, sums, omit)
            tree = xml(bill)
            boq = tree.find(".//{*}BoQ")
            boq.getparent().remove(boq)
            details = ET.tostring(tree, encoding="utf-8")
            (case / "contract.xml").write_bytes(contract)
            (case / "bill.xml").write_bytes(bill)
            (case / "details.xml").write_bytes(details)
            excess = Decimal(qty) > 1
            invalid = lump and excess
            if not invalid:
                issued = prepare(
                    gaeb.Document(contract), h, gaeb.Document(details), key, qty
                )
                (case / "issued.xml").write_bytes(issued.to_bytes())
            yield (
                x,
                y,
                v,
                h,
                case,
                key,
                qty,
                billed if invalid else "-",
                order,
                int(marked and excess),
            )


def run(root, verdicts):
    out = root / "invoice_lump"
    out.mkdir(exist_ok=True)
    cases = list(inputs(root, out))
    assert len(cases) == 5 * len(CASES)
    probe = out / "probe.tsv"
    with (
        probe.open("w", encoding="utf-8") as manifest,
        (out / "cases.tsv").open("w", encoding="utf-8") as table,
    ):
        for row in cases:
            x, y, v, h, case, _, _, billed, *_ = row
            print(*row, sep="\t", file=table)
            print(
                x,
                case / "contract.xml",
                v,
                "86",
                "Award",
                "invoice_lump",
                sep="\t",
                file=manifest,
            )
            files = ["bill.xml", "details.xml"]
            if billed == "-":
                files.append("issued.xml")
            for file in files:
                print(
                    y,
                    case / file,
                    v,
                    h,
                    "Invoice",
                    "invoice_lump",
                    sep="\t",
                    file=manifest,
                )
    assert verdicts(root, probe) == ["valid"] * sum(
        3 + (row[7] == "-") for row in cases
    )


def check(root):
    schema = cache(gaeb.Schema)
    cases = list(rows(root / "invoice_lump/cases.tsv"))
    assert len(cases) == 5 * len(CASES)
    for x, y, _, h, folder, key, qty, billed, order, local in cases:
        case = Path(folder)
        raw = (case / "contract.xml").read_bytes()
        source = gaeb.Document(raw)
        bill = gaeb.Document((case / "bill.xml").read_bytes())
        header = gaeb.Document((case / "details.xml").read_bytes())
        assert not schema(Path(x)).validate(source)
        assert not schema(Path(y)).validate(bill)
        assert not schema(Path(y)).validate(header)
        assert [d.code for d in bill.check_rules()].count("item.lump-invoice") == int(
            local
        )
        issues = [(d.code, f"{d.line}:{d.column}") for d in source.check_invoice(bill)]
        if billed == "-":
            assert not issues
            issued = prepare(source, h, header, key, qty)
            assert not schema(Path(y)).validate(issued)
            assert issued.to_bytes() == (case / "issued.xml").read_bytes()
        else:
            assert issues == [("invoice.lump-quantity", billed)], (case, issues)
            try:
                prepare(source, h, header, key, qty)
            except ValueError as error:
                assert f"phase.quantity at {order}:" in str(error)
            else:
                raise AssertionError(case)
        assert source.to_bytes() == raw
