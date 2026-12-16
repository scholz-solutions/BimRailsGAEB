"""K5: BVBS certification criteria with expectations from the pinned PDFs.

bvbs.tsv maps every criterion of the four BVBS 3.3 Prüfkriterien (AVA,
Bauausführung, Mengenermittlung, Texterstellung) to a test here, to another
property, or to N/A with a reason. The expected values are read from the
pinned printouts of the BVBS sample data (sources.tsv 46, 55) and criteria
documents (45, 50, 54, 60), never from the library under test.
"""

import csv
import re
from collections import defaultdict
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import printouts
import pytest
from check import Reference
from foreign import select
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from rule_violations import Context
from test_profiles import oracle, root  # noqa: F401

HERE = Path(__file__).parent
NUMBER = r"[\d.]+(?:,\d+)?"
amount = printouts.amount


def pdf(files: Path, source: int) -> list[str]:
    """The text lines of a pinned PDF record (printouts.lines)."""
    path = files / str(source) / f"{source}.pdf"
    if not path.is_file():
        pytest.skip(f"missing {path}; run fetch.py")
    return list(printouts.lines(path))


def sample(files: Path, source: int) -> gaeb.Document:
    (path,) = (files / str(source)).iterdir()
    return gaeb.Document(path.read_bytes())


def award(files: Path, source: int) -> gaeb.Award:
    model = sample(files, source).model()
    assert isinstance(model, gaeb.Award)
    return model


def oz(line: gaeb.Line) -> str:
    return ".".join(
        [*line.categories, line.item or "", *([line.index] if line.index else [])]
    )


def labelled(lines: list[str], label: str) -> Decimal:
    (value,) = [
        amount(m.group(1))
        for line in lines
        if (m := re.fullmatch(rf"{label}\s+({NUMBER})", line))
    ]
    return value


def positions(lines: list[str]) -> dict[str, tuple[Decimal, str, str]]:
    """OZ -> (quantity, unit price, total or x...) of the printed positions."""
    body = lines[
        lines.index(
            "Ordnungszahl Leistungsbeschreibung Menge ME Einheitspreis Gesamtbetrag"
        ) :
    ]
    found: dict[str, tuple[Decimal, str, str]] = {}
    current = None
    for line in body:
        if heading := re.match(r"(\d+(?:\.\d+)+(?:\.[A-Za-z0-9]+)?) ", line):
            current = heading.group(1)
        elif current and (
            row := re.fullmatch(rf"({NUMBER}) (\S+) ({NUMBER}) ({NUMBER}|x+)", line)
        ):
            found[current] = (amount(row.group(1)), row.group(3), row.group(4))
            current = None
    return found


def test_matrix_names_every_criterion() -> None:
    """bvbs.tsv lists each criterion once with a test or a reason."""
    with (HERE / "bvbs.tsv").open(encoding="utf-8", newline="") as source:
        rows = [
            r
            for r in csv.DictReader(source, delimiter="\t")
            if not r["document"].startswith("#")
        ]
    keys = [(r["document"], r["criterion"]) for r in rows]
    assert len(keys) == len(set(keys))
    tests = {name for name in globals() if name.startswith("test_")}
    for row in rows:
        target = row["evidence"]
        if target.startswith("test_bvbs.py::"):
            assert target.removeprefix("test_bvbs.py::") in tests, row
        elif target.startswith("verification/"):
            assert (HERE.parent / target.split("::")[0]).is_file(), row
        else:
            assert target.startswith("n/a: "), row


def test_ava_position_totals(root: Path) -> None:  # noqa: F811
    """AVA 4.4 to 4.11: every printed position total (GB) is the X86 amount;
    alternatives (4.5) print no GB and carry none."""
    printed = positions(pdf(root / "files", 46))
    lines = {oz(line): line for line in award(root / "files", 49).lines}
    assert len(printed) > 50
    for number, (_, _, total) in printed.items():
        assert number in lines, number
        expected = None if total.startswith("x") else amount(total)
        assert lines[number].total == expected, number


BREAKDOWN = ("1.10.25.10", "1.10.25.20", "1.10.25.30")


def printed_components(lines: list[str], number: str) -> list[Decimal]:
    """The unit price components 46.pdf prints for a position: labelled
    values between its heading and its quantity line."""
    start = next(i for i, line in enumerate(lines) if line.startswith(f"{number} "))
    found = []
    for line in lines[start + 1 :]:
        if re.fullmatch(rf"{NUMBER} \S+ {NUMBER} {NUMBER}", line):
            break
        if m := re.fullmatch(
            rf"(?:Material|Lohn|Geräte|Nachunterneh)\s+({NUMBER})", line
        ):
            found.append(amount(m.group(1)))
    return found


def item_at(tree: ET._Element, number: str) -> ET._Element:
    *groups, part = number.split(".")
    (item,) = [
        i
        for i in tree.iter("{*}Item")
        if i.get("RNoPart") == part
        and [a.get("RNoPart") for a in i.iterancestors("{*}BoQCtgy")][::-1] == groups
    ]
    return item


def components(item: ET._Element) -> list[Decimal]:
    return [
        Decimal(str(item.findtext(f"{{*}}UPComp{i}")))
        for i in range(1, 7)
        if item.find(f"{{*}}UPComp{i}") is not None
    ]


def test_ava_price_breakdown(root: Path) -> None:  # noqa: F811
    """AVA 4.7: the unit price breakdown of 1.10.25.10, 20 and 30 is the
    printed one, adds up to the unit price (3.3 §4.6.5), passes the rule
    check, and a changed component is reported at its position."""
    lines = pdf(root / "files", 46)
    (path,) = (root / "files" / "49").iterdir()
    tree = ET.fromstring(path.read_bytes(), ET.XMLParser(remove_blank_text=True))
    raw = ET.tostring(tree, pretty_print=True)
    tree = ET.fromstring(raw)
    findings = gaeb.Document(raw).check_rules()
    assert not [f for f in findings if f.code == "item.price-components"]
    for number in BREAKDOWN:
        item = item_at(tree, number)
        parts = components(item)
        assert [p for p in parts if p] == printed_components(lines, number), number
        assert sum(parts, Decimal(0)) == Decimal(str(item.findtext("{*}UP"))), number
        changed = ET.fromstring(raw)
        part = next(
            n
            for n in item_at(changed, number)
            if ET.QName(n).localname.startswith("UPComp") and Decimal(str(n.text))
        )
        part.text = str(Decimal(str(part.text)) + Decimal("0.001"))
        last = max(n.sourceline or 0 for n in item.iter())
        reported = [
            f.line
            for f in gaeb.Document(ET.tostring(changed)).check_rules()
            if f.code == "item.price-components"
        ]
        assert any(
            line is not None and item.sourceline <= line <= last  # type: ignore[operator]
            for line in reported
        ), (number, reported)


def test_ava_unit_price_decimals(root: Path) -> None:  # noqa: F811
    """AVA 4.12: the unit price of 2.1.1.10 keeps three decimals."""
    assert any(
        "2.1.1.10" in line and "3 Nachkommastellen" in line
        for line in pdf(root / "files", 45)
    ) or any("3 Nachkommastellen" in line for line in pdf(root / "files", 45))
    _, price, _ = positions(pdf(root / "files", 46))["2.1.1.10"]
    lines = {oz(line): line for line in award(root / "files", 49).lines}
    unit = lines["2.1.1.10"].unit_price
    assert unit == amount(price)
    assert unit is not None
    assert unit.as_tuple().exponent == -3


def test_ava_currency(root: Path) -> None:  # noqa: F811
    """AVA printout: all amounts in EUR; Bauausführung 2.7: currency EUR."""
    assert any(line.endswith("in EUR") for line in pdf(root / "files", 46))
    assert "Währung „EUR“" in criteria(root / "files", 50)
    for source in (47, 48, 49, 52, 53):
        assert award(root / "files", source).currency == "EUR"


@pytest.mark.parametrize(
    ("criteria", "sources"),
    [(45, (47, 48, 49)), (50, (52, 53)), (54, (57, 58)), (60, (62, 63))],
)
def test_samples_are_version_3_3(
    root: Path,  # noqa: F811
    criteria: int,
    sources: tuple[int, ...],
) -> None:
    """Each criteria document certifies GAEB DA XML 3.3 with its sample files."""
    assert any(
        re.search(r"GAEB DA XML (Version:? )?3\.3", line)
        for line in pdf(root / "files", criteria)
    )
    for source in sources:
        assert sample(root / "files", source).version == "3.3"


def test_takeoff_sums(root: Path) -> None:  # noqa: F811
    """Mengenermittlung: the takeoff total of every position equals the
    'Summe Position' of the printout of the unedited sample (55.pdf)."""
    printed = {
        m.group(1): amount(m.group(2))
        for line in pdf(root / "files", 55)
        if (m := re.fullmatch(rf"Summe Position (\S+) \S+ ({NUMBER})", line))
    }
    model = sample(root / "files", 57).model()
    assert isinstance(model, gaeb.QtyDeterm)
    sums: dict[str, Decimal] = defaultdict(Decimal)
    for measurement in model.measurements():
        number = ".".join(
            [
                *measurement.categories,
                measurement.item,
                *([measurement.index] if measurement.index else []),
            ]
        )
        if measurement.total is not None:
            sums[number] += measurement.total
    assert len(printed) > 10
    assert {number: sums.get(number) for number in printed} == printed


def summed(files: Path) -> dict[str, Decimal]:
    """OZ -> 'Summe Position' of the printout of the unedited x31 (55.pdf)."""
    return {
        m.group(1): amount(m.group(2))
        for line in pdf(files, 55)
        if (m := re.fullmatch(rf"Summe Position (\S+) \S+ ({NUMBER})", line))
    }


def number_of(item: ET._Element) -> str:
    parts = [c.get("RNoPart") for c in item.iterancestors("{*}BoQCtgy")][::-1]
    index = [item.get("RNoIndex")] if item.get("RNoIndex") else []
    return ".".join(map(str, [*parts, item.get("RNoPart"), *index]))


def renamed(node: ET._Element, namespace: str) -> ET._Element:
    """A copy of an X31 element in the namespace of the X86."""
    copy = ET.fromstring(ET.tostring(node))
    for element in copy.iter("*"):
        element.tag = f"{{{namespace}}}{ET.QName(element).localname}"
    ET.cleanup_namespaces(copy)
    return copy


def measured_contract(files: Path) -> tuple[ET._Element, dict[str, Decimal]]:
    """The certified X86 (58) with the takeoff rows of its x31 (57) embedded
    per item (GAEB 3.3 tgItem/QtyDeterm) and the printed sums as Qty."""
    printed = summed(files)
    (contract_path,) = (files / "58").iterdir()
    (takeoff_path,) = (files / "57").iterdir()
    parser = ET.XMLParser(remove_blank_text=True, resolve_entities=False)
    contract = ET.parse(contract_path, parser).getroot()
    takeoff = ET.parse(takeoff_path, parser).getroot()
    row = select(files, "3.3", "86", contract.findtext("{*}GAEBInfo/{*}VersDate"))
    assert row is not None
    ns = ET.QName(contract).namespace or ""
    ctx = Context(row, lambda _: None)  # type: ignore[arg-type]
    info = contract.find("{*}Award/{*}BoQ/{*}BoQInfo")
    method = takeoff.find("{*}QtyDeterm/{*}QtyDetermInfo")
    assert info is not None
    assert method is not None
    ctx.insert(info, renamed(method, ns))
    items = {number_of(i): i for i in contract.iter("{*}Item")}
    embedded = {}
    for source in takeoff.iter("{*}Item"):
        number = number_of(source)
        rows = source.find("{*}QtyDeterm")
        if rows is None or number not in printed:
            continue
        determination = renamed(rows, ns)
        quantity = ET.Element(f"{{{ns}}}Qty")
        quantity.text = str(printed[number].quantize(Decimal("0.001")))
        determination.insert(0, quantity)
        ctx.insert(items[number], determination)
        embedded[number] = printed[number]
    return contract, embedded


@given(st.data())
def test_takeoff_total_rule(
    oracle: Reference,  # noqa: F811
    root: Path,  # noqa: F811
    data: st.DataObject,
) -> None:
    """GAEB 3.3 §7.3 (measurement.total): with the x31 rows in the X86 and
    the printed sums of 55.pdf as Qty, no position is reported; a stated
    Qty changed with lxml is reported at its position and nowhere else."""
    files = root / "files"
    contract, embedded = measured_contract(files)
    assert len(embedded) > 10
    xsd = files / "12" / "GAEB_DA_XML_86_3.3_2021-05.xsd"
    raw = ET.tostring(
        contract, pretty_print=True, xml_declaration=True, encoding="utf-8"
    )
    assert oracle.validate(xsd, raw) is not None
    before = gaeb.Document(raw).check_rules()
    assert not [d for d in before if d.code == "measurement.total"], before[:3]
    number = data.draw(st.sampled_from(sorted(embedded)))
    change = data.draw(st.decimals(Decimal(-999), Decimal(999), places=3).filter(bool))
    tree = ET.fromstring(raw)
    (item,) = [i for i in tree.iter("{*}Item") if number_of(i) == number]
    quantity = item.find("{*}QtyDeterm/{*}Qty")
    assert quantity is not None
    quantity.text = str(embedded[number] + change)
    path = tree.getroottree().getpath(item)
    mutated = ET.tostring(
        tree, pretty_print=True, xml_declaration=True, encoding="utf-8"
    )
    assert oracle.validate(xsd, mutated) is not None
    found = [
        d for d in gaeb.Document(mutated).check_rules() if d.code == "measurement.total"
    ]
    node = ET.fromstring(mutated).getroottree().xpath(path)[0]
    lines = [n.sourceline for n in node.iter() if n.sourceline]
    assert [d.line in range(min(lines), max(lines) + 1) for d in found] == [True]
    oracle.record("takeoff total", "detected changed Qty")


def criteria(files: Path, source: int) -> str:
    """A criteria document as one line of text."""
    return " ".join(pdf(files, source))


def test_contract_sample(root: Path) -> None:  # noqa: F811
    """Mengenermittlung 1.2, 1.5, 1.6: contract sum, the widest quantity and
    the largest title of the X86 as the criteria state."""
    text = criteria(root / "files", 54)
    model = award(root / "files", 58)
    (total,) = model.bill_totals()
    contract = re.search(rf"Vertragssumme beträgt: ({NUMBER}) EUR", text)
    assert contract is not None
    assert total.net == amount(contract.group(1))
    lines = {oz(line): line for line in model.lines}
    quantity = re.search(
        rf"Position (\S+)\. Hier ist eine Menge mit maximaler Stellenanzahl von ({NUMBER})",
        text,
    )
    assert quantity is not None
    assert lines[quantity.group(1)].quantity == amount(quantity.group(2))
    title = re.search(r"Überprüfen Titel (\d+\.\d+)\.", text)
    assert title is not None
    assert any(".".join(line.categories) == title.group(1) for line in model.lines)


def reb_row(
    template: str,
    explanation: str,
    formula: str,
    fields: list[str],
    address: str,
    marker: str = " ",
) -> str:
    """An 80-column REB-VB 23.003 row: the marker (H auxiliary value, Z
    subtotal, * comment) in column 12, explanation from column 13, formula
    number in columns 29 and 30, fixed fields with three implied decimals, the
    address in columns 69 to 74 (0-based), laid out as the template row."""
    data = [" "] * 38
    for (start, end), value in zip(
        [(0, 9), (10, 16), (17, 23), (24, 30), (31, 37)], fields, strict=False
    ):
        digits = value.replace(".", "").replace(",", "")
        data[start:end] = list(digits.rjust(end - start))
    return free_row(
        template, marker, explanation.ljust(16)[:16] + formula + "".join(data), address
    )


def free_row(template: str, marker: str, body: str, address: str) -> str:
    """A row whose columns 13 to 68 carry free text: a comment or a formula
    91 call of another row's address."""
    row = template[:12] + marker + body.ljust(56)[:56] + address + template[75:]
    assert len(row) == 80
    return row


def test_takeoff_entry(root: Path) -> None:  # noqa: F811
    """Mengenermittlung 2.4: the row entered for 001.002.0010 (printed in
    56.pdf) yields its printed result and the printed position sum."""
    edited = pdf(root / "files", 56)
    (entry,) = [
        m
        for line in edited
        if (
            m := re.fullmatch(
                rf"(0003D0) (\S+) (\d\d) ((?:{NUMBER} ?)+) ({NUMBER})", line
            )
        )
    ]
    fields: list[str] = entry.group(4).split()
    result: str = entry.group(5)
    position = labelled(edited, r"Summe Position 001\.002\.0010 m3")
    document = sample(root / "files", 57)
    model = document.model()
    assert isinstance(model, gaeb.QtyDeterm)
    (target,) = [
        m
        for m in model.measurements()
        if m.categories == ["001", "002"] and m.item == "0010"
    ]
    template = target.rows[0].row
    row = reb_row(template, entry.group(2), entry.group(3), fields, entry.group(1))
    schema = gaeb.Schema(root / "files" / "20" / "GAEB_DA_XML_31_3.3_2021-05.xsd")
    changed = model.add_takeoffs(
        schema, "2021-07-13", "verification", {target.id: [row]}
    ).model()
    assert isinstance(changed, gaeb.QtyDeterm)
    (after,) = [m for m in changed.measurements() if m.id == target.id]
    assert [r.value for r in after.rows if r.address.strip() == entry.group(1)] == [
        amount(result)
    ]
    assert after.total == position


def printed(lines: list[str], pattern: str) -> re.Match[str]:
    (found,) = [m for line in lines if (m := re.fullmatch(pattern, line))]
    return found


def test_takeoff_auxiliary(root: Path) -> None:  # noqa: F811
    """Mengenermittlung 2.5 and 2.6: in 001.002.0030 a comment, a formula 91
    call and the auxiliary row it calls (printed in 56.pdf) give the printed
    values; the auxiliary value counts only through its call (REB-VB 23.003
    marker H) and the position keeps its printed sum."""
    edited = pdf(root / "files", 56)
    comment = printed(edited, r"(0004O0) \* (.+)")
    call = printed(edited, rf"(0004O5) 91 (\w{{6}})= ({NUMBER})")
    auxiliary = printed(
        edited, rf"(0004P0) H (\S+) (\d\d) ((?:{NUMBER} ?)+) \(({NUMBER})\)"
    )
    position = labelled(edited, r"Summe Position 001\.002\.0030 m2")
    model = sample(root / "files", 57).model()
    assert isinstance(model, gaeb.QtyDeterm)
    (target,) = [
        m
        for m in model.measurements()
        if m.categories == ["001", "002"] and m.item == "0030"
    ]
    template = target.rows[0].row
    rows = [
        free_row(template, "*", comment.group(2), comment.group(1)),
        free_row(template, " ", " " * 16 + "91" + f"{call.group(2)}=", call.group(1)),
        reb_row(
            template,
            auxiliary.group(2),
            auxiliary.group(3),
            auxiliary.group(4).split(),
            auxiliary.group(1),
            marker="H",
        ),
    ]
    schema = gaeb.Schema(root / "files" / "20" / "GAEB_DA_XML_31_3.3_2021-05.xsd")
    changed = model.add_takeoffs(
        schema, "2021-07-13", "verification", {target.id: rows}
    ).model()
    assert isinstance(changed, gaeb.QtyDeterm)
    (after,) = [m for m in changed.measurements() if m.id == target.id]
    values = {r.address.strip(): r.value for r in after.rows}
    assert values[call.group(1)] == amount(call.group(3))
    assert values[auxiliary.group(1)] == amount(auxiliary.group(5))
    assert after.total == position


# OZ spellings in the criteria that name no position of their own sample
# (DECISIONS.md, K5).
MISPRINTS = {
    60: {
        "01.04.010": "title of 1.5; its action names 01.04.0010",
        "001.003.0020": "action of 2.11; criterion 1.11 names 01.03.0020",
        "02.01.040": "1.7 and 2.7; the sample's 02.01 holds 0010–0030 only",
    },
}
NAMED = r"(?:Positionen|Position|Indexposition|Bedarfsposition|Normalpositionen) (\d+(?:\.\d+)+(?:\.[A-Za-z0-9])?)\b"


@pytest.mark.parametrize(
    ("criteria_source", "source"), [(45, 47), (50, 52), (54, 58), (60, 62)]
)
def test_named_positions_exist(root: Path, criteria_source: int, source: int) -> None:  # noqa: F811
    """AVA 1.x, Bauausführung 1.2 to 1.20, Mengenermittlung 1.3 to 1.8,
    Texterstellung 1.4 to 1.11: every position and title the criteria name is in
    the sample they certify."""
    text = criteria(root / "files", criteria_source)
    model = award(root / "files", source)
    numbers = {oz(line) for line in model.lines}
    titles = {
        ".".join(line.categories[:depth])
        for line in model.lines
        for depth in range(1, len(line.categories) + 1)
    }
    named = set(re.findall(NAMED, text)) - set(MISPRINTS.get(criteria_source, {}))
    assert named
    assert sorted(named - numbers) == []
    for title in re.findall(r"Titels? (\d+\.\d+)\b", text):
        assert title in titles, title
