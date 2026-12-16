"""K5: BVBS certification criteria on the BVBS sample files.

bvbs.tsv maps every criterion of the four BVBS 3.3 Prüfkriterien (AVA,
Bauausführung, Mengenermittlung, Texterstellung) to a test here, to another
property, or to N/A with a reason. Expectations come from the sample files
themselves (read with lxml), from REB-VB 23.003 arithmetic recomputed here,
or from relations between two runs; never from the library under test.
"""

import csv
from decimal import Decimal
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import prices
import pytest
from check import Reference
from foreign import select
from generate import Draw, present
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from rule_violations import Context
from test_profiles import oracle, root  # noqa: F401

HERE = Path(__file__).parent


def sample_path(files: Path, source: int) -> Path:
    (path,) = (files / str(source)).iterdir()
    return path


def sample(files: Path, source: int) -> gaeb.Document:
    return gaeb.Document(sample_path(files, source).read_bytes())


def sample_tree(files: Path, source: int) -> ET._Element:
    parser = ET.XMLParser(no_network=True, resolve_entities=False)
    return ET.parse(sample_path(files, source), parser).getroot()


def award(files: Path, source: int) -> gaeb.Award:
    model = sample(files, source).model()
    assert isinstance(model, gaeb.Award)
    return model


def oz(line: gaeb.Line) -> str:
    return ".".join(
        [*line.categories, line.item or "", *([line.index] if line.index else [])]
    )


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
            path, _, test = target.partition("::")
            name = test.partition("[")[0]
            assert f"def {name}(" in (HERE.parent / path).read_text(), row
        else:
            assert target.startswith("n/a: "), row


BREAKDOWN = ("1.10.25.10", "1.10.25.20", "1.10.25.30")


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
    """AVA 4.7: the unit price breakdown of 1.10.25.10, 20 and 30 adds up to
    the unit price (3.3 §4.6.5), passes the rule check, and a changed
    component is reported at its position."""
    path = sample_path(root / "files", 49)
    tree = ET.fromstring(path.read_bytes(), ET.XMLParser(remove_blank_text=True))
    raw = ET.tostring(tree, pretty_print=True)
    tree = ET.fromstring(raw)
    findings = gaeb.Document(raw).check_rules()
    assert not [f for f in findings if f.code == "item.price-components"]
    for number in BREAKDOWN:
        item = item_at(tree, number)
        parts = components(item)
        assert any(parts), number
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
            line is not None
            and item.sourceline is not None
            and item.sourceline <= line <= last
            for line in reported
        ), (number, reported)


def test_ava_unit_price_decimals(root: Path) -> None:  # noqa: F811
    """AVA 4.12: the unit price of 2.1.1.10 keeps the sample's three decimals."""
    stated = item_at(sample_tree(root / "files", 49), "2.1.1.10").findtext("{*}UP")
    assert stated is not None
    lines = {oz(line): line for line in award(root / "files", 49).lines}
    unit = lines["2.1.1.10"].unit_price
    assert unit == Decimal(stated)
    assert unit is not None
    assert unit.as_tuple().exponent == Decimal(stated).as_tuple().exponent == -3


def test_ava_currency(root: Path) -> None:  # noqa: F811
    """AVA, Bauausführung 2.7: the currency the samples state."""
    for source in (47, 48, 49, 52, 53):
        stated = sample_tree(root / "files", source).findtext(
            "{*}Award/{*}AwardInfo/{*}Cur"
        )
        assert stated
        assert award(root / "files", source).currency == stated


@pytest.mark.parametrize("source", [47, 48, 49, 52, 53, 57, 58, 62, 63])
def test_samples_are_version_3_3(root: Path, source: int) -> None:  # noqa: F811
    """Each certified sample is GAEB DA XML 3.3 and is read as its version."""
    stated = sample_tree(root / "files", source).findtext("{*}GAEBInfo/{*}Version")
    assert stated == "3.3"
    assert sample(root / "files", source).version == stated


def number_of(item: ET._Element) -> str:
    parts = [c.get("RNoPart") for c in item.iterancestors("{*}BoQCtgy")][::-1]
    index = [item.get("RNoIndex")] if item.get("RNoIndex") else []
    return ".".join(map(str, [*parts, item.get("RNoPart"), *index]))


# Free takeoff rows of REB-VB 23.003 formula 91: summands of a decimal and an
# integer factor, so that the exact value has at most three decimals and a
# rounding to three decimals changes nothing.
SUMMAND = st.tuples(
    st.decimals(Decimal(0), Decimal("999.999"), places=3), st.integers(1, 9)
)


class Free(NamedTuple):
    """The text after formula number 91 and its value."""

    text: str
    value: Decimal


@st.composite
def free(draw: st.DrawFn) -> Free:
    terms = draw(st.lists(SUMMAND, min_size=1, max_size=3))
    signs = [draw(st.sampled_from("+-")) for _ in terms[1:]]
    text, value = "", Decimal(0)
    for index, (number, factor) in enumerate(terms):
        sign = "+" if index == 0 else signs[index - 1]
        part = f"{number:f}".replace(".", ",") + ("" if factor == 1 else f"*{factor}")
        text += ("" if index == 0 else sign) + part
        value += number * factor if sign == "+" else -number * factor
    return Free(text + "=", value)


def address(page: int, line: int) -> str:
    """A REB address: four digits of the page, a line letter and a digit."""
    return f"{page:04d}{chr(ord('A') + line)}0"


def free_row(template: str, marker: str, body: str, at: str) -> str:
    """A row whose columns 13 to 68 carry free text: a comment, a formula 91
    expression or a formula 91 call of another row's address (REB-VB 23.003)."""
    row = template[:12] + marker + body.ljust(56)[:56] + at + template[75:]
    assert len(row) == 80
    return row


class Planned(NamedTuple):
    """Takeoff rows and the value each row and the position total must take."""

    rows: list[str]
    values: dict[str, Decimal]
    added: Decimal
    kinds: list[str]


@st.composite
def planned(draw: st.DrawFn, template: str, page: int) -> Planned:
    """Comments, free formulas and auxiliary values (marker H) with or without
    their formula 91 call (Mengenermittlung 2.4 to 2.6). A comment adds
    nothing; an auxiliary value counts only through its call."""
    rows: list[str] = []
    values: dict[str, Decimal] = {}
    added = Decimal(0)
    kinds = draw(
        st.lists(st.sampled_from(("comment", "free", "auxiliary", "call")), max_size=6)
    )
    for kind in [*kinds, "free"]:
        at = address(page, len(rows))
        if kind == "comment":
            rows.append(
                free_row(
                    template,
                    "*",
                    draw(st.from_regex(r"[A-Za-z ]{1,30}", fullmatch=True)),
                    at,
                )
            )
            continue
        row = draw(free())
        marker = " " if kind == "free" else "H"
        rows.append(free_row(template, marker, " " * 16 + "91" + row.text, at))
        values[at] = row.value
        if kind == "free":
            added += row.value
        elif kind == "call":
            caller = address(page, len(rows))
            rows.append(free_row(template, " ", " " * 16 + "91" + at + "=", caller))
            values[caller] = row.value
            added += row.value
    return Planned(rows, values, added, kinds)


@given(st.data())
def test_takeoff_rows(
    oracle: Reference,  # noqa: F811
    root: Path,  # noqa: F811
    data: st.DataObject,
) -> None:
    """Mengenermittlung 2.4 to 2.6 on the BVBS x31: rows added to a position
    take their recomputed values, and the position total grows by exactly the
    free rows and the called auxiliary values (REB-VB 23.003)."""
    model = sample(root / "files", 57).model()
    assert isinstance(model, gaeb.QtyDeterm)
    targets = [m for m in model.measurements() if m.total is not None and m.rows]
    assert targets
    target = data.draw(st.sampled_from(targets))
    plan = data.draw(planned(target.rows[0].row, 200))
    schema = gaeb.Schema(root / "files" / "20" / "GAEB_DA_XML_31_3.3_2021-05.xsd")
    changed = model.add_takeoffs(
        schema, "2021-07-13", "verification", {target.id: plan.rows}
    ).model()
    assert isinstance(changed, gaeb.QtyDeterm)
    (after,) = [m for m in changed.measurements() if m.id == target.id]
    found = {r.address: r.value for r in after.rows}
    assert {a: found.get(a) for a in plan.values} == plan.values
    assert target.total is not None
    assert after.total == target.total + plan.added
    for kind in set(plan.kinds):
        oracle.record("takeoff rows", f"added {kind}")


def renamed(node: ET._Element, namespace: str) -> ET._Element:
    """A copy of an X31 element in the namespace of the X86."""
    copy = ET.fromstring(ET.tostring(node))
    for element in copy.iter("*"):
        element.tag = f"{{{namespace}}}{ET.QName(element).localname}"
    ET.cleanup_namespaces(copy)
    return copy


def measured_contract(
    files: Path, draw: Draw
) -> tuple[ET._Element, dict[str, Decimal]]:
    """The certified X86 (58) with drawn takeoff rows embedded per item
    (GAEB 3.3 tgItem/QtyDeterm), in the layout of the rows of its x31 (57),
    and their recomputed total as Qty."""
    (contract_path,) = (files / "58").iterdir()
    (takeoff_path,) = (files / "57").iterdir()
    parser = ET.XMLParser(remove_blank_text=True, resolve_entities=False)
    contract = ET.parse(contract_path, parser).getroot()
    takeoff = ET.parse(takeoff_path, parser).getroot()
    row = select(files, "3.3", "86", contract.findtext("{*}GAEBInfo/{*}VersDate"))
    assert row is not None
    ns = ET.QName(contract).namespace or ""
    ctx = Context(row, lambda _: None)
    info = contract.find("{*}Award/{*}BoQ/{*}BoQInfo")
    method = takeoff.find("{*}QtyDeterm/{*}QtyDetermInfo")
    assert info is not None
    assert method is not None
    ctx.insert(info, renamed(method, ns))
    items = {number_of(i): i for i in contract.iter("{*}Item")}
    embedded = {}
    for page, source in enumerate(takeoff.iter("{*}Item"), start=200):
        number = number_of(source)
        rows = source.find("{*}QtyDeterm")
        if rows is None or not len(rows) or number not in items:
            continue
        determination = renamed(rows, ns)
        entries = list(determination)
        template = str(present(entries[0].find("{*}QTakeoff")).get("Row"))
        for entry in entries:
            determination.remove(entry)
        plan = draw(planned(template, page))
        for row in plan.rows:
            entry = ET.SubElement(determination, f"{{{ns}}}QDetermItem")
            ET.SubElement(entry, f"{{{ns}}}QTakeoff").set("Row", row)
        quantity = ET.Element(f"{{{ns}}}Qty")
        quantity.text = str(plan.added.quantize(Decimal("0.001")))
        determination.insert(0, quantity)
        ctx.insert(items[number], determination)
        embedded[number] = plan.added
    return contract, embedded


@given(st.data())
def test_takeoff_total_rule(
    oracle: Reference,  # noqa: F811
    root: Path,  # noqa: F811
    data: st.DataObject,
) -> None:
    """GAEB 3.3 §7.3 (measurement.total): with drawn takeoff rows in the X86
    and their recomputed total as Qty, no position is reported; a stated Qty
    changed with lxml is reported at its position and nowhere else."""
    files = root / "files"
    contract, embedded = measured_contract(files, data.draw)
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


@given(st.data())
def test_contract_sample(root: Path, data: st.DataObject) -> None:  # noqa: F811
    """Mengenermittlung 1.2: the contract sum of the X86 is the sum of its
    stated top-level category totals; the library reads a copy whose results
    are masked."""
    tree = sample_tree(root / "files", 58)
    model = prices.award(gaeb.Document(prices.masked(tree.getroottree(), data.draw)))
    (total,) = model.bill_totals()
    stated = [
        Decimal(str(c.findtext("{*}Totals/{*}Total")))
        for c in tree.iterfind("{*}Award/{*}BoQ/{*}BoQBody/{*}BoQCtgy")
    ]
    assert stated
    assert total.net == sum(stated, Decimal(0))


@pytest.mark.parametrize("source", [47, 48, 49, 52, 53, 58, 62, 63])
def test_sample_positions(root: Path, source: int) -> None:  # noqa: F811
    """AVA 1.x, Bauausführung 1.2 to 1.20, Mengenermittlung 1.3 to 1.8,
    Texterstellung 1.4 to 1.11: every position, markup item and title of the
    sample the criteria name is read with its OZ."""
    tree = sample_tree(root / "files", source)
    model = award(root / "files", source)
    assert sorted(oz(line) for line in model.lines) == sorted(
        number_of(i) for i in tree.iter("{*}Item", "{*}MarkupItem")
    )
    titles = {
        ".".join(line.categories[:depth])
        for line in model.lines
        for depth in range(1, len(line.categories) + 1)
    }
    for category in tree.iter("{*}BoQCtgy"):
        if category.find("{*}BoQBody/{*}Itemlist/{*}Item") is not None:
            parts = [c.get("RNoPart") for c in category.iterancestors("{*}BoQCtgy")]
            assert (
                ".".join([*map(str, parts[::-1]), str(category.get("RNoPart"))])
                in titles
            )
