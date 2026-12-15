"""GAEB 3.2 §8.4, 3.3/3.4 §§8.1.3, 8.2.2. Sortsys X86/X89 and gaebboss-core."""

import subprocess
from copy import deepcopy
from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import invoices
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml


def pairs(root):
    seen = set()
    for x, y, v, h, source, reply, *_ in invoices.pairs(root):
        if (v, h) not in seen:
            seen.add((v, h))
            # 3.2 §4.2.1 requires numeric OZ without leading zeroes.
            if v == "3.2":
                source = source.replace(b'RNoPart="01"', b'RNoPart="1"')
                reply = reply.replace(b'RNoPart="01"', b'RNoPart="1"')
            yield x, y, v, h, source, reply


def split(tree, amounts):
    section = tree.find(".//{*}BoQCtgy")
    other = deepcopy(section)
    other.set("ID", "section_2")
    other.set("RNoPart", "02" if section.get("RNoPart") == "01" else "2")
    section.addnext(other)
    del section.find(".//{*}Itemlist")[5:]
    del other.find(".//{*}Itemlist")[:5]
    for node, value in zip((section, other), amounts, strict=True):
        node.find("{*}Totals/{*}Total").text = value


def changes(tree):
    controls = [
        [("NotAppl", "Yes")],
        [("COStatus", "Rejected"), ("CONo", "1")],
        [("COStatus", "Approved"), ("CONo", "2")],
    ]
    for item, fields in zip(list(tree.iter("{*}Item"))[:3], controls, strict=True):
        for key, value in fields:
            item.insert(0, ET.Element(f"{{{ET.QName(item).namespace}}}" + key))
            item[0].text = value


def modified(mode, path, source, reply):
    contract, bill = xml(source), xml(reply)
    head, *rows = path.read_text(encoding="utf-8").splitlines()
    net, gross, left, right, first, second = head.split("\t")
    if mode == "split":
        split(contract, (first, second))
        split(bill, (left, right))
    else:
        changes(contract)
        changes(bill)
        items = bill.find(".//{*}Itemlist")
        del items[:2]
        bill.find(".//{*}BoQCtgy/{*}Totals/{*}Total").text = net
    for item, line in zip(bill.iter("{*}Item"), rows, strict=True):
        key, qty, total = line.split("\t")
        assert item.attrib["ID"] == key
        item.find("{*}BillQty").text = qty
        item.find("{*}IT").text = total
    bill.find(".//{*}BoQInfo/{*}Totals/{*}Total").text = net
    for n in bill.findall(".//{*}InvoiceShare/{*}Total"):
        n.text = net
    for n in bill.findall(".//{*}TotalGross"):
        n.text = gross
    return ET.tostring(contract, encoding="utf-8"), ET.tostring(bill, encoding="utf-8")


def inputs(root):
    out = root / "billing"
    for x, y, v, h, a, b in pairs(root):
        for mode in ("original", "split", "approved"):
            case = out / f"{v}-{h}-{mode}"
            case.mkdir(exist_ok=True)
            source, expected = (
                (a, b)
                if mode == "original"
                else modified(mode, out / f"{mode}.tsv", a, b)
            )
            (case / "source.X86").write_bytes(source)
            (case / "expected.xml").write_bytes(expected)
            tree = xml(expected)
            with (case / "amounts.tsv").open("w", encoding="utf-8") as stream:
                for item in tree.iter("{*}Item"):
                    print(
                        item.attrib["ID"],
                        item.findtext("{*}BillQty"),
                        sep="\t",
                        file=stream,
                    )
            boq = tree.find(".//{*}BoQ")
            boq.getparent().remove(boq)
            (case / "details.xml").write_bytes(ET.tostring(tree, encoding="utf-8"))
            yield x, y, v, h, case


def prepare(case, phase):
    raw = (case / "source.X86").read_bytes()
    source = gaeb.Document(raw)
    details = (case / "details.xml").read_bytes()
    header = gaeb.Document(details)
    rows = (case / "amounts.tsv").read_text(encoding="utf-8").splitlines()
    quantities = {k: Decimal(q) for k, q in (line.split("\t") for line in rows)}
    args = (phase, DATE, PROGRAM)
    result = source.prepare_invoice(*args, quantities=quantities, details=header)
    assert not result.open, [(d.code, d.message) for d in result.open]
    assert not source.check_rules()
    assert not source.check_invoice(result.document)
    assert not result.document.check_rules()
    empty = source.derive(*args)
    assert sum(d.code == "phase.quantity" for d in empty.open) == len(quantities)
    assert not xml(empty.document.to_bytes()).findall(".//{*}BillQty")
    missing = next(iter(quantities))
    partial = quantities.copy()
    del partial[missing]
    pending = source.prepare_invoice(*args, quantities=partial, details=header)
    assert [d.code for d in pending.open].count("phase.quantity") == 1
    item = xml(pending.document.to_bytes()).find(f".//{{*}}Item[@ID='{missing}']")
    assert item.find("{*}BillQty") is None and item.find("{*}IT") is None
    reject(source, args, quantities, header, case)
    assert source.to_bytes() == raw and header.to_bytes() == details
    return result.document, pending.document, empty.document


def reject(source, args, quantities, header, case):
    ids = ["unknown", "section_1"]
    if case.name.endswith("approved"):
        ids.extend(("position_1_0", "position_1_1"))
    invalid = [(quantities | {k: Decimal(1)}, header) for k in ids]
    invalid.append((quantities | {next(iter(quantities)): Decimal("0.0001")}, header))
    invalid.extend(
        (
            (quantities, source),
            (quantities, gaeb.Document((case / "expected.xml").read_bytes())),
        )
    )
    for amounts, details in invalid:
        try:
            source.prepare_invoice(*args, quantities=amounts, details=details)
        except ValueError:
            continue
        raise AssertionError("invalid quantities or details")


FILES = ("full.xml", "partial.xml", "empty.xml")


def run(root, verdicts):
    out = root / "billing"
    out.mkdir(exist_ok=True)
    cargo = Path(__file__).with_name("ava") / "Cargo.toml"
    subprocess.run(
        ["cargo", "run", "--locked", "--manifest-path", cargo, "--", root, "billing"],
        check=True,
    )
    cases = list(inputs(root))
    probe = out / "probe.tsv"
    with probe.open("w", encoding="utf-8") as stream:
        for x, y, v, h, case in cases:
            for file, doc in zip(FILES, prepare(case, h), strict=True):
                (case / file).write_bytes(doc.to_bytes())
            print(
                x,
                case / "source.X86",
                v,
                "86",
                "Award",
                "billing",
                sep="\t",
                file=stream,
            )
            for file in ("expected.xml", "details.xml", *FILES):
                print(y, case / file, v, h, "Invoice", "billing", sep="\t", file=stream)
    answers = verdicts(root, probe)
    assert len(answers) == 90
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for i, row in enumerate(cases):
            results = answers[6 * i : 6 * i + 6]
            assert results[:4] == ["valid"] * 4, (row, results)
            print(
                *row, *[int(s == "valid") for s in results[-2:]], sep="\t", file=stream
            )


def content(node):
    return name(node), node.attrib, node.text or "", [content(c) for c in node]


def compare(case, actual):
    expected = xml((case / "expected.xml").read_bytes())
    original = xml((case / "source.X86").read_bytes())
    invoice = actual.find("{*}Invoice")
    # Sortsys omits the optional contract parties (tgInvoice/OWN and CTR).
    for tag in ("OWN", "CTR"):
        party = invoice.find("{*}" + tag)
        assert content(party) == content(original.find("{*}Award/{*}" + tag))
        invoice.remove(party)
    assert content(invoice) == content(expected.find("{*}Invoice")), case
    info = actual.find("{*}GAEBInfo")
    assert (
        info.findtext("{*}Date") == DATE and info.findtext("{*}ProgSystem") == PROGRAM
    )
    assert info.findtext("{*}VersDate") == expected.findtext("{*}GAEBInfo/{*}VersDate")


def check(root):
    schema = cache(gaeb.Schema)
    cases = (root / "billing/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 15
    for row in cases:
        x, y, v, h, folder, partial, empty = row.split("\t")
        case = Path(folder)
        assert not schema(Path(x)).validate(
            gaeb.Document((case / "source.X86").read_bytes())
        )
        outputs = prepare(case, h)
        for file, doc, valid in zip(FILES, outputs, ("1", partial, empty), strict=True):
            assert doc.to_bytes() == (case / file).read_bytes()
            assert (doc.version, doc.phase) == (v, h)
            assert bool(schema(Path(y)).validate(doc)) == (valid == "0")
        compare(case, xml(outputs[0].to_bytes()))
    print(len(cases), "Sortsys X86 to X89/X89B cases checked against gaebboss-core")
