"""GAEB 3.1 §§2.7.5.2–3, 4.3 and 3.2–3.4 §§3.3, 4.5.2–3. X83 + X84 → X86."""

from decimal import Decimal
from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
from awards import decisions, rows
from foreign import entry
from lxml import etree as ET
from profiles import entries
from tender import DATE, PROGRAM, snapshot, xml

BASIC = (
    ("owner", "OWN/Address/Name1", "Baubüro"),
    ("contractor", "CTR/Address/Name1", "Betrieb B"),
    ("position", "Item", "98"),
    ("quantity", "Item/Qty", "179.676"),
    ("unit", "Item/QU", "kg"),
    ("description", "Item/Description", "Zusatzleistung"),
    ("price", "Item/UP", "72.718"),
    ("amount", "Item/IT", "13138.23"),
    ("total", "BoQInfo/Totals/Total", "48626.74"),
    ("total", "BoQCtgy/Totals/Total", "48626.74"),
    ("equal", "Item/UP", "072.717"),
)
BVBS = (
    ("project", "PrjInfo/NamePrj", "Projekt B"),
    ("description", "SubDescr/Description", "Zusatzleistung"),
    ("complement", "TextComplement[@Kind='Bidder']", "56"),
    ("price", "MarkupItem/Markup", "11.00"),
    ("amount", "MarkupItem/ITMarkup", "850000.01"),
    ("provisional", "Item/ProvisAccpt", "No"),
)
GAEB = (
    ("components", "Item/UPComp1", "100.511"),
    ("quantity", "Item/QtySplit/Qty", "10.002"),
    ("quantity", "Item[{*}QtyTBD]/Qty", "10.001"),
)


def locations(raw, tree):
    parser = expat.ParserCreate()
    points = []

    def start(_tag, _attributes):
        points.append(f"{parser.CurrentLineNumber}:{parser.CurrentColumnNumber + 1}")

    parser.StartElementHandler = start
    parser.Parse(raw, True)
    return dict(zip(tree.iter("*"), points, strict=True))


def mutations(key):
    if key in {"native", "12", "2", "22", "32", "39"}:
        yield from BASIC
    elif key.startswith("gaeb-"):
        yield from GAEB
    elif key == "bvbs52-alt":
        yield "alternative", "Item/Accepted", "AltAccept"
    elif key.endswith("-0"):
        yield from BVBS


def change(raw, code, path, value):
    tree = xml(raw)
    node = tree.find(".//{*}" + path.replace("/", "/{*}"))
    if code == "position":
        assert node.get("RNoPart") != value
        node.set("RNoPart", value)
    else:
        text = node
        if code == "description":
            text = node.find(".//{*}span")
        elif code == "complement":
            text = node.find("{*}ComplBody/{*}span")
        assert text.text != value, (code, path)
        text.text = value
    data = ET.tostring(tree, encoding="utf-8")
    return data, locations(data, tree)[node]


def bvbs(key, original, contract, out):
    raw = original.read_bytes()
    offer = xml(raw)
    if key == "bvbs52-0":
        # The 2021 offer answers two labels removed from the April 2024 X83.
        points = locations(raw, offer)
        sites = [
            points[offer.find(f".//{{*}}TextComplement[@MarkLbl='{label}']")]
            for label in ("62", "63")
        ]
        yield contract, "bid.complement", " ".join(sites)
        return
    # Carry over the published X84 address and the exact discount and tax terms.
    order = xml(contract.read_bytes())
    for name in ("CTR/{*}Address", "BoQInfo/{*}Totals"):
        node = order.find(".//{*}" + name)
        selected = offer.find(".//{*}" + name)
        for part in selected.iter("*"):
            part.tag = ET.QName(
                ET.QName(order).namespace, ET.QName(part).localname
            ).text
        node.getparent().replace(node, selected)
    raw = ET.tostring(order, encoding="utf-8")
    path = out / f"{key}-published.X86"
    path.write_bytes(raw)
    yield path, "-", "-"
    terms = (
        {"DiscountAmt": "0.01"}
        if key == "bvbs91-0"
        else {"VAT": "20", "VATAmount": "380000.01", "TotalGross": "2380000.01"}
    )
    for field, value in terms.items():
        data, point = change(raw, "total", f"BoQInfo/Totals/{field}", value)
        path = out / f"{key}-{field}.X86"
        path.write_bytes(data)
        yield path, "award.total", point


def alternatives(files, out):
    for archive in ("34", "42"):
        source = files / archive / "Musterdatei_3.1_2008-001.X83"
        yield source, source.with_suffix(".X84"), source.with_suffix(".X86")
    # The BVBS 2008-001 offer omits GAEB's extra PerfNo 1003 bidder field.
    source = out.parent / "bvbs-tender/3.1.X83"
    bid = files / "87/2008-001.X84"
    contract = files / "88/2008-001.X86"
    yield source, bid, contract
    # XML 1.0 §2.11. The published BVBS file uses CR alone.
    raw = contract.read_bytes()
    assert b"\n" not in raw and b"\r" in raw
    for name, end in (("lf", b"\n"), ("crlf", b"\r\n")):
        path = out / f"88-{name}.X86"
        path.write_bytes(raw.replace(b"\r", end))
        yield source, bid, path


def unselected(path):
    raw = path.read_bytes()
    tree = xml(raw)
    points = locations(raw, tree)
    sites = [
        points[item.find("{*}IT")]
        for item in tree.findall(".//{*}Item")
        if item.findtext("{*}ALNSerNo") in {"1", "2"}
        and item.find("{*}Accepted") is None
    ]
    assert len(sites) == 8
    return " ".join(sites)


def section(request, offer):
    options = decisions(xml(request.to_bytes()), "section")
    options["alternatives"]["100"] = "1"
    result = request.award_bid(offer, DATE, PROGRAM, **options)
    assert not result.open and not result.document.check_rules()
    tree = xml(result.document.to_bytes())
    # DBDGGIDA references DBDGLAJA, in the unselected section 1.10.30.
    markup = tree.find(".//{*}MarkupItem[@ID='DBDGGIDA']")
    assert (
        Decimal(markup.findtext("{*}ITMarkup"))
        == Decimal(markup.findtext("{*}IT"))
        == 0
    )
    # DuckDB DECIMAL on GAEB 42-001 X86: 1421003968.15 - 3091 + 1212 - 279.10.
    (total,) = result.document.bill_totals()
    assert total.net == Decimal("1421001810.05")
    assert total.gross == Decimal("1690992153.96")
    return result.document.to_bytes()


def placeholders(raw):
    return {
        (item.get("ID"), field.get("MarkLbl")): snapshot(field)
        for item in xml(raw).iter("{*}Item")
        for field in item.findall(".//{*}TextComplement[@Kind='Bidder'][@Empty='Yes']")
    }


def section_cases(files, out):
    source = files / "42/Musterdatei_3.1_2008-001.X83"
    bid = source.with_suffix(".X84")
    path = out / "section.X86"
    raw = section(gaeb.Document(source.read_bytes()), gaeb.Document(bid.read_bytes()))
    path.write_bytes(raw)
    yield source, bid, path, "-", "-"
    changed, point = change(
        raw, "amount", "MarkupItem[@ID='DBDGGIDA']/ITMarkup", "2791.00"
    )
    path = out / "markup.X86"
    path.write_bytes(changed)
    yield source, bid, path, "award.amount", point


def cases(root, out):
    files = root / "files"
    schema = entry(list(entries(files)), "42", "3.1", "86")[0]
    for row in section_cases(files, out):
        yield str(schema), *row
    for tender, offer, order in alternatives(files, out):
        yield str(schema), tender, offer, order, "award.amount", unselected(order)
    published = {row[0]: Path(row[2]) for row in rows(root / "bvbs-offer/cases.tsv")}
    for key, source, bid, xsd, *_ in rows(root / "awards/cases.tsv"):
        contract = root / f"awards/{key}-1.X86"
        yield xsd, source, bid, contract, "-", "-"
        if key == "native":
            yield xsd, source, bid, root / "files/sortsys/sortsys.x86", "-", "-"
        if key.endswith("-0"):
            original = published[key[4:6]]
            for path, code, location in bvbs(key, original, contract, out):
                yield xsd, source, original, path, code, location
        raw = contract.read_bytes()
        for i, (code, name, value) in enumerate(mutations(key)):
            path = out / f"{key}-{i}.X86"
            data, location = change(raw, code, name, value)
            path.write_bytes(data)
            expected = "-" if code == "equal" else "award." + code
            yield xsd, source, bid, path, expected, location


def run(root, verdicts):
    out = root / "award_pairs"
    out.mkdir(exist_ok=True)
    records = sorted(cases(root, out), key=lambda row: row[0])
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as log,
    ):
        for record in records:
            xsd, _, _, path, *_ = record
            version = xml(path.read_bytes()).findtext("{*}GAEBInfo/{*}Version")
            print(xsd, path, version, "86", "Award", "contract", sep="\t", file=probe)
            print(*record, sep="\t", file=log)
    for record, verdict in zip(records, verdicts(root, manifest), strict=True):
        assert verdict == "valid", (record, verdict)


def check(root):
    schemas = {}
    tests = list(rows(root / "award_pairs/cases.tsv"))
    assert len(tests) == 141
    for xsd, source, bid, contract, code, expected in tests:
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        data = [Path(p).read_bytes() for p in (source, bid, contract)]
        request, offer, order = map(gaeb.Document, data)
        assert not schemas[xsd].validate(order), contract
        if Path(contract).name == "section.X86":
            assert section(request, offer) == data[2]
            # GAEB 2008-001 retains the issuer's placeholders in the published X86.
            original = placeholders(data[0])
            confirmed = placeholders(Path(source).with_suffix(".X86").read_bytes())
            assert (len(original), len(confirmed)) == (7, 4)
            assert all(original[k] == v for k, v in confirmed.items())
            assert placeholders(data[2]) == original
        issues = request.check_award(offer, order)
        if code == "-":
            assert not issues, (contract, issues)
        else:
            found = {f"{d.line}:{d.column}" for d in issues if d.code == code}
            assert set(expected.split()) <= found, (contract, code, expected, issues)
        assert [d.to_bytes() for d in (request, offer, order)] == data
