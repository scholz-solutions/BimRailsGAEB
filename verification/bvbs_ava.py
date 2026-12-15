"""BVBS AVA 3.3, 11.06.2021, §§3.1, 3.3 (X86), 3.6 and 4.1–4.12."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from foreign import entry
from lxml import etree as ET
from profiles import entries
from renumber import oz
from tender import name, xml

# BVBS 46, p. 43. The printed 1.10.40 is masked although all XML files carry 1212.00.
SECTIONS = {
    "1.10.10": "13407.23",
    "1.10.11": "29200.00",
    "1.10.15": "45000.00",
    "1.10.16": "2391.00",
    "1.10.20": "12096.00",
    "1.10.25": "1420864576.99",
    "1.10.30": "3091.00",
    "1.10": "1420959762.22",
    "1.20": "20000.00",
    "1.30.10": "1450.50",
    "1.30.20": "1790.00",
    "1.30.30": "819.10",
    "1.30": "4059.60",
    "1": "1420983821.82",
    "2.1.1": "5341.33",
    "2.1.3": "5.00",
    "2.1.4": "2100.00",
    "2.1.5": "700.00",
    "2.1": "8146.33",
    "2": "8146.33",
    "3": "12000.00",
}

# BVBS 46, pp. 29–31.
MARKUPS = {
    "1.30.10.40": "95.50",
    "1.30.20.40": "140.00",
    "1.30.20.50": "140.00",
    "1.30.20.70": "10.00",
    "1.30.30.30": "40.00",
    "1.30.30.40": "279.10",
}


# BVBS AVA 4.6/5.7, Ausdruck 46 pp. 21, 24. Section 1.10.20 carries a 5% surcharge.
def section_surcharge(totals, subtotal):
    assert subtotal == Decimal("11520.00")
    assert totals["CBNDKOKA"] - subtotal == Decimal("576.00")


def printed_prices(doc):
    items = {oz(n): n for n in doc.iter("{*}Item")}
    assert items["2.1.1.10"].findtext("{*}UP") == "30.123"
    for suffix, amounts in (
        ("10", ("100.510", "0", "0", "0")),
        ("20", ("0", "30", "0", "0")),
        ("30", ("10000000", "20000000", "30000000", "30000000")),
    ):
        item = items["1.10.25." + suffix]
        assert [Decimal(item.findtext(f"{{*}}UPComp{i}")) for i in range(1, 5)] == [
            Decimal(a) for a in amounts
        ]


# DuckDB DECIMAL, accepting the 700 EUR item variant (+5%) and the 1212 EUR section.
# The 10% cross-section surcharge now refers to the selected 1012 EUR line.
SWITCH = {
    "1.10.20": "735.00",
    "1.10.40": "1212.00",
    "1.10": "1420946522.22",
    "1.30.30.40": "101.20",
    "1.30.30": "641.20",
    "1.30": "3881.70",
    "1": "1420970403.92",
}


def active(key, switched):
    if key.startswith("1.10.20."):
        series = int(key.rsplit(".", 1)[1]) // 10
        return series == (2 if switched else 1)
    if key.startswith(("1.10.30", "1.10.40")):
        selected = "1.10.40" if switched else "1.10.30"
        return key.startswith(selected) and key != "1.10.40.30"
    return True


def expected(doc, switched):
    totals = SECTIONS | MARKUPS
    if switched:
        totals.update(SWITCH)
    tags = ("{*}BoQCtgy", "{*}Item", "{*}MarkupItem")
    for _, node in ET.iterwalk(doc, events=("end",), tag=tags):
        key = oz(node)
        if active(key, switched):
            amount = node.findtext("{*}IT") if name(node) == "Item" else totals[key]
            yield node.attrib["ID"], Decimal(amount)


def select(doc):
    for part in doc.iter("{*}ALNSerNo", "{*}ALNBSerNo"):
        if part.text in {"0", "1"}:
            state = ET.Element(f"{{{ET.QName(part).namespace}}}Accepted")
            state.text = "AltAccept" if part.text == "1" else "BasReject"
            part.addnext(state)
    items = {oz(n): n for n in doc.iter("{*}Item", "{*}MarkupItem")}
    ref = items["1.30.30.40"].find("{*}MarkupSubQty/{*}RefItem")
    ref.set("IDRef", items["1.10.40.20"].attrib["ID"])
    for n in doc.iter(
        "{*}IT", "{*}Total", "{*}TotAfterDisc", "{*}TotalGross", "{*}ITMarkup"
    ):
        n.text = "0.00"


def samples(root, rows):
    for xsd, path, version, _, _, kind, _ in rows:
        if kind != "foreign" or path.parent.name not in {"49", "68", "88"}:
            continue
        yield xsd, path, version
        if version == "3.3":
            xsd, _ = entry(list(entries(root / "files")), None, "3.4", "86")
            doc = xml(path.read_bytes())
            doc.find("{*}GAEBInfo/{*}Version").text = "3.4"
            doc.find("{*}GAEBInfo/{*}VersDate").text = xsd.stem.split("_")[-1]
            copy = root / "bvbs-ava/3.4.X86"
            data = ET.tostring(doc, encoding="utf-8")
            copy.write_bytes(data.replace(b"/DA86/3.3", b"/DA86/3.4", 1))
            yield xsd, copy, "3.4"


def cases(raw):
    exported = gaeb.Document(raw).to_bytes()
    assert exported == raw
    yield "export", exported
    doc = xml(raw)
    select(doc)
    yield "selected", ET.tostring(doc, encoding="utf-8")
    doc.find(".//{*}Item").set("ID", doc.find(".//{*}BoQCtgy").attrib["ID"])
    yield "duplicate", ET.tostring(doc, encoding="utf-8")


def run(root, rows, verdicts):
    out = root / "bvbs-ava"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as probe:
        for xsd, source, version in samples(root, rows):
            raw = source.read_bytes()
            for mode, data in cases(raw):
                target = out / f"{version}-{mode}.X86"
                target.write_bytes(data)
                print(xsd, target, version, "86", source, mode, sep="\t", file=probe)
                if mode != "duplicate":
                    with target.with_suffix(".tsv").open(
                        "w", encoding="utf-8"
                    ) as values:
                        for key, amount in expected(xml(raw), mode == "selected"):
                            print(key, amount, sep="\t", file=values)
    answers = verdicts(root, manifest)
    assert [a == "valid" for a in answers] == [True, True, False] * 4, answers


def check_case(doc, original, mode):
    if mode == "duplicate":
        try:
            doc.contract_amounts()
        except ValueError:
            return
        raise AssertionError("ambiguous section ID")
    if mode == "export":
        assert doc.to_bytes() == original and not doc.check_rules()
        printed_prices(xml(doc.to_bytes()))
    actual = doc.contract_amounts()
    assert actual == list(expected(xml(original), mode == "selected"))
    assert all(isinstance(amount, Decimal) for _, amount in actual)
    (total,) = doc.bill_totals()
    if mode == "export":
        amounts = dict(actual)
        base = ("CBNDLFJI", "CBNDLLEA", "CBNDLPPI", "CBNDMEEI")
        section_surcharge(amounts, sum(amounts[key] for key in base))
        assert (total.net, total.gross) == (
            Decimal("1421003968.15"),
            Decimal("1690994722.10"),
        )
    else:
        assert (total.net, total.gross) == (
            Decimal("1420990550.25"),
            Decimal("1690978754.80"),
        )


def check(root):
    lines = (root / "bvbs-ava/probe.tsv").read_text(encoding="utf-8").splitlines()
    assert len(lines) == 12
    for line in lines:
        xsd, path, version, phase, source, mode = line.split("\t")
        doc = gaeb.Document(Path(path).read_bytes())
        assert not doc.diagnostics and (doc.version, doc.phase) == (version, phase)
        assert bool(gaeb.Schema(Path(xsd)).validate(doc)) == (mode == "duplicate")
        check_case(doc, Path(source).read_bytes(), mode)
    print("BVBS AVA X86 bill, sections, markups and positions checked")
