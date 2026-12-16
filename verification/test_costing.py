"""K7, K10: calculation data (X52) on a bill of quantities (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).

No publisher X52 exists. The bill is an X80 drawn from the official XSD or a
publisher bill moved into the X80 namespace, accepted by the reference
validator. The X52 is built by rule (``costing.py``) on a document drawn
from the X52 XSD and must itself be accepted. Expected approaches, the
imported X80 and item amounts are computed with lxml and Python's decimal
from the two documents; the library's output is never the expectation.
"""

from collections import Counter
from collections.abc import Iterator
from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import costing as C
import pytest
from check import Reference, Source, located, reference
from foreign import Original, select
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry, entries
from rule_violations import Context
from test_invoices import detail_pool
from test_transitions import dates, draw_source, issued, programs, published

PROP = "calculation"
REQUIRED = {
    PROP: [
        "consistent X52",
        "compared X52 approaches",
        "imported",
        "transferred",
        "compared imported approaches",
        "answered additions",
        "reconciled amounts",
        *(f"detected {name}" for name in C.MUTATIONS),
    ],
    "elemental": [
        "consistent X50 and X51",
        "reconciled elements with the bill",
        "reconciled X50 with X51",
        "compared embedded approaches",
        "reconciled embedded bill",
        "checked X52 against embedded bill",
    ],
}
ELEMENTAL = ("50.1", "50.2", "51.1", "51.2")


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "bill" not in metafunc.fixturenames:
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}")
        for r in entries(files)
        if r.phase == "80"
    ]
    # Publisher bills of versions with an X52 (GAEB 3.2-3.4).
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.path.name}")
        for r in published(files)
        if r.version != "3.1" and r.phase in {"83", "86"}
    ]
    metafunc.parametrize("bill", generated + originals, scope="module")


@pytest.fixture(scope="session")
def root(pytestconfig: pytest.Config) -> Path:
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve()


@pytest.fixture(scope="session")
def oracle(root: Path, pytestconfig: pytest.Config) -> Iterator[Reference]:
    timeout: float = pytestconfig.getoption("oracle_timeout")
    with reference(root, timeout) as validator:
        yield validator
    terminal = pytestconfig.pluginmanager.get_plugin("terminalreporter")
    if terminal is not None:
        terminal.write_line("\n" + validator.summary())
    problems = validator.shortfalls()
    for prop, wanted in REQUIRED.items():
        missing = [o for o in wanted if not validator.outcomes[prop, o]]
        if missing:
            problems.append(f"{prop}: never {', '.join(missing)}")
    if problems:
        pytest.fail("Properties without effect:\n" + "\n".join(problems))


class Headers(tuple[bytes, ...]):
    """X52 documents drawn from the XSD, one per branch plan; a short repr."""

    def __repr__(self) -> str:
        return f"Headers({len(self)})"


@pytest.fixture(scope="module")
def headers(bill: Source) -> Headers:
    """Rendered outside the property: values come from a nested search."""
    if bill.version == "3.1":
        return Headers()
    _, x52 = rows(bill.xsd.parent.parent, bill.version)
    return Headers(detail_pool(x52))


class Costings(dict[str, tuple[Entry, tuple[bytes, ...]]]):
    """X50 and X51 documents drawn from the XSD per phase; a short repr."""

    def __repr__(self) -> str:
        return f"Costings({sorted(self)})"


@pytest.fixture(scope="module")
def costings(bill: Source) -> Costings:
    """Rendered outside the property: values come from a nested search."""
    files = bill.xsd.parent.parent
    found = Costings()
    for phase in ELEMENTAL:
        row = select(files, bill.version, phase)
        if row is not None:
            found[phase] = (row, detail_pool(row))
    return found


@cache
def rows(files: Path, version: str) -> tuple[Entry, Entry]:
    """The X80 and X52 entry schemas of a version (latest edition)."""
    x80 = select(files, version, "80")
    x52 = select(files, version, "52")
    assert x80, version
    assert x52, version
    return x80, x52


def draw_bill(oracle: Reference, bill: Source, data: st.DataObject) -> bytes | None:
    """An X80 accepted by the reference validator."""
    if isinstance(bill, Entry):
        return draw_source(oracle, bill, data, PROP)
    assert isinstance(bill, Original)
    x80, _ = rows(bill.xsd.parent.parent, bill.version)
    raw = ET.tostring(C.as_bill(bill.tree.getroot(), x80, data.draw), pretty_print=True)
    if oracle.validate(x80.xsd, raw) is None:
        oracle.record(PROP, "publisher bill is no valid X80")
        return None
    return raw


def draw_calculation(
    oracle: Reference, row: Entry, pool: Headers, x80: ET._Element, data: st.DataObject
) -> bytes | None:
    """An X52 on the bill, built by rule and accepted by the reference validator."""
    header = ET.fromstring(pool[data.draw(st.integers(0, len(pool) - 1))], C.PARSER)
    built = C.calculation(Context(row, data.draw), header, x80)
    raw = ET.tostring(built, pretty_print=True)
    if oracle.validate(row.xsd, raw) is None:
        oracle.record(PROP, "X52 rejected by System.Xml")
        return None
    oracle.record(PROP, "consistent X52")
    return raw


def same_approaches(found: list[gaeb.CostApproach], wanted: list[C.Approach]) -> None:
    assert C.observed(iter(found)) == wanted, (C.observed(iter(found))[:3], wanted[:3])


def checked(model: gaeb.Award, x80: ET._Element, raw52: bytes) -> None:
    """check_calculation reports exactly the costed lines without one bill position."""
    x52 = ET.fromstring(raw52)
    findings = model.check_calculation(gaeb.Document(raw52))
    located(findings)
    wanted = Counter(("cost.position", n.sourceline) for n in C.misplaced(x80, x52))
    assert Counter((f.code, f.line) for f in findings) == wanted, [
        (f.code, f.line, f.message) for f in findings[:3]
    ]


def transferred(
    oracle: Reference,
    x80: Entry,
    raw80: bytes,
    raw52: bytes,
    result: gaeb.Derivation,
    ctx: Context,
) -> None:
    """§10.3.2: the X80 takes the calculation's types, approaches and additions."""
    out = result.document.to_bytes()
    assert oracle.validate(x80.xsd, out) is not None, x80.xsd
    bill = ET.fromstring(raw80, C.PARSER)
    calc = ET.fromstring(raw52, C.PARSER)
    wanted = C.imported(ctx, bill, calc)
    got = ET.fromstring(out, C.PARSER)
    assert C.without_header(got) == C.without_header(wanted)
    oracle.record(PROP, "transferred")
    if any(C.answers(line) for line in C.positions(calc)):
        oracle.record(PROP, "answered additions")
    expected = C.approaches(wanted)
    assert not isinstance(expected, str), expected
    model = result.document.model()
    assert isinstance(model, gaeb.Award)
    same_approaches(model.cost_approaches(), expected)
    oracle.record(PROP, "compared imported approaches")


def importing(
    oracle: Reference,
    model: gaeb.Award,
    x80: Entry,
    raw80: bytes,
    raw52: bytes,
    data: st.DataObject,
) -> None:
    day, program = data.draw(dates), data.draw(programs)
    refused = C.refusal(ET.fromstring(raw80), ET.fromstring(raw52))
    try:
        result = model.import_calculation(gaeb.Document(raw52), day, program)
    except gaeb.GaebError as exc:
        located([exc])
        assert exc.code == refused, (exc.code, exc.message, refused)
        oracle.record(PROP, f"refused {exc.code}")
        return
    assert refused is None, refused
    assert not result.open, [(o.code, o.message) for o in result.open[:3]]
    issued(result.document, day, program)
    oracle.record(PROP, "imported")
    transferred(oracle, x80, raw80, raw52, result, Context(x80, data.draw))


def reconciled(
    oracle: Reference,
    model: gaeb.Award | gaeb.ElementalCosting,
    raw80: bytes,
    raw52: bytes,
) -> None:
    """Rows by complete OZ; amounts of plain positions are Qty x UP (§4.6.17)."""
    bill, calc = ET.fromstring(raw80), ET.fromstring(raw52)
    left, right = C.by_number(bill), C.by_number(calc)
    if any(len(v) > 1 for v in (*left.values(), *right.values())):
        with pytest.raises(gaeb.GaebError) as refused:
            model.reconcile_items(gaeb.Document(raw52))
        assert refused.value.code == "bill.duplicate", refused.value.message
        oracle.record(PROP, "refused duplicate OZ")
        return
    rows_ = model.reconcile_items(gaeb.Document(raw52))
    numbers = [(*r.categories, r.item, r.index or "") for r in rows_]
    order = [*left, *(n for n in right if n not in left)]
    assert numbers == order, (numbers[:3], order[:3])
    for row, number in zip(rows_, numbers, strict=True):
        sides = [
            nodes[0] if (nodes := side.get(number)) else None for side in (left, right)
        ]
        amounts = [C.amount(n) if n is not None and C.plain(n) else None for n in sides]
        if compared(row, number, amounts):
            oracle.record(PROP, "reconciled amounts")


def compared(
    row: gaeb.Reconciliation, number: object, amounts: list[Decimal | None]
) -> bool:
    """Both amounts of a row as recalculated; the difference when both exist."""
    for got, wanted in zip((row.left, row.right), amounts, strict=True):
        if wanted is not None:
            assert got == wanted, (number, got, wanted)
    before, after = amounts
    if before is None or after is None:
        return False
    assert row.difference == after - before
    return True


def codes(model: gaeb.Award, raw: bytes) -> Counter[str]:
    return Counter(f.code for f in model.check_calculation(gaeb.Document(raw)))


def mutated(
    oracle: Reference,
    model: gaeb.Award,
    x52: Entry,
    bill: ET._Element,
    raw52: bytes,
    data: st.DataObject,
) -> None:
    """(K6) Each rule of §10.3.2 a mutation breaks is reported at the changed node."""
    before = codes(model, raw52)
    for name, (apply, code) in C.MUTATIONS.items():
        tree = ET.fromstring(raw52, C.PARSER)
        anchor = apply(Context(x52, data.draw), tree, bill)
        if anchor is None:
            continue
        path = tree.getroottree().getpath(anchor)
        raw = ET.tostring(tree, pretty_print=True)
        if oracle.validate(x52.xsd, raw) is None:
            oracle.record(PROP, f"{name} rejected by System.Xml")
            continue
        line = ET.fromstring(raw).getroottree().xpath(path)[0].sourceline
        findings = model.check_calculation(gaeb.Document(raw))
        located(findings)
        new = Counter(f.code for f in findings) - before
        assert set(new) == {code}, (name, new)
        assert any(f.code == code and f.line == line for f in findings), (
            name,
            line,
            [(f.code, f.line) for f in findings],
        )
        if not before:
            with pytest.raises(gaeb.GaebError) as refused:
                model.import_calculation(
                    gaeb.Document(raw), "2026-12-16", "verification"
                )
            assert refused.value.code == code, (name, refused.value.code)
        oracle.record(PROP, f"detected {name}")


@given(st.data())
def test_calculation(
    oracle: Reference, bill: Source, headers: Headers, data: st.DataObject
) -> None:
    """X80 + X52 by rule: approaches, check, import and reconciliation per §10.3.2."""
    raw80 = draw_bill(oracle, bill, data)
    if raw80 is None:
        return
    x80, x52 = rows(bill.xsd.parent.parent, bill.version)
    tree = ET.fromstring(raw80, C.PARSER)
    if tree.find("{*}Award/{*}BoQ/{*}BoQInfo") is None:
        oracle.record(PROP, "no bill")
        return
    raw52 = draw_calculation(oracle, x52, headers, tree, data)
    if raw52 is None:
        return
    try:
        model = gaeb.Document(raw80).model()
    except gaeb.GaebError as exc:
        located([exc])
        oracle.record(PROP, f"bill refused {exc.code}")
        return
    assert isinstance(model, gaeb.Award)
    expected = C.approaches(ET.fromstring(raw52))
    calculation = gaeb.Document(raw52).model()
    assert isinstance(calculation, gaeb.Award)
    if isinstance(expected, str):
        with pytest.raises(gaeb.GaebError) as gap:
            calculation.cost_approaches()
        assert gap.value.code == expected
    else:
        same_approaches(calculation.cost_approaches(), expected)
        oracle.record(PROP, "compared X52 approaches")
    checked(model, tree, raw52)
    importing(oracle, model, x80, raw80, raw52, data)
    reconciled(oracle, model, raw80, raw52)
    mutated(oracle, model, x52, tree, raw52, data)


def currencies(*roots: ET._Element) -> bool:
    """Two documents state different currencies (3.3/3.4 §4.6.18)."""
    found = {
        (
            r.findtext("{*}ElementalCosting/{*}ECInfo/{*}Cur")
            or r.findtext("{*}Award/{*}AwardInfo/{*}Cur")
        )
        for r in roots
    }
    return len(found - {None}) > 1


def numbered(rows_: list[gaeb.Reconciliation]) -> list[tuple[str, ...]]:
    return [(*r.categories, r.item, r.index or "") for r in rows_]


def compare_rows(
    rows_: list[gaeb.Reconciliation],
    left: list[tuple[tuple[str, ...], Decimal | None]],
    right: list[tuple[tuple[str, ...], Decimal | None]],
) -> int:
    """Left rows in order, then unmatched right rows; amounts and differences."""
    amounts = dict(right)
    order = [n for n, _ in left] + [n for n, _ in right if n not in dict(left)]
    assert numbered(rows_) == order, (numbered(rows_)[:3], order[:3])
    compared = 0
    for row in rows_:
        number = numbered([row])[0]
        wanted = (dict(left).get(number), amounts.get(number))
        for got, value in zip((row.left, row.right), wanted, strict=True):
            if value is not None:
                assert got == value, (number, got, value)
        before, after = wanted
        if before is not None and after is not None:
            assert row.difference == after - before
            compared += 1
    return compared


def bill_amounts(bill: ET._Element) -> list[tuple[tuple[str, ...], Decimal | None]]:
    return [(C.oz(n), C.amount(n) if C.plain(n) else None) for n in C.positions(bill)]


def against_bill(
    oracle: Reference, model: gaeb.ElementalCosting, raw: bytes, raw80: bytes
) -> None:
    """§§10.1-10.2: each element counts for the bill position it names."""
    costs, bill = ET.fromstring(raw), ET.fromstring(raw80)
    lookup = {C.dotted(k): k for k, v in C.by_number(bill).items() if len(v) == 1}
    left = []
    for element in C.elements(costs):
        ref = C.references(element)
        if ref is None:
            with pytest.raises(gaeb.GaebError) as gap:
                model.reconcile_items(gaeb.Document(raw80))
            assert gap.value.code == "bill.reference", gap.value.message
            return
        key = ".".join(ref)
        number = lookup.get(key, (*ref, ""))
        left.append((number, C.element_total(element)))
    if currencies(costs, bill):
        with pytest.raises(gaeb.GaebError) as other:
            model.reconcile_items(gaeb.Document(raw80))
        assert other.value.code == "bill.currency"
        return
    if any(len(v) > 1 for v in C.by_number(bill).values()) or len(dict(left)) < len(
        left
    ):
        with pytest.raises(gaeb.GaebError) as twice:
            model.reconcile_items(gaeb.Document(raw80))
        assert twice.value.code == "bill.duplicate", twice.value.message
        return
    compare_rows(model.reconcile_items(gaeb.Document(raw80)), left, bill_amounts(bill))
    oracle.record("elemental", "reconciled elements with the bill")


def catalogues(
    oracle: Reference, x50: bytes, x51: bytes, phases: tuple[str, str]
) -> None:
    """§10.1: native elements match by their complete identifier."""
    a, b = ET.fromstring(x50), ET.fromstring(x51)
    model = gaeb.Document(x50).model()
    assert isinstance(model, gaeb.ElementalCosting)
    if currencies(a, b):
        with pytest.raises(gaeb.GaebError) as other:
            model.reconcile_items(gaeb.Document(x51))
        assert other.value.code == "bill.currency"
        return
    sides = [
        [(C.element_number(e, phase), C.element_total(e)) for e in C.elements(root)]
        for root, phase in zip((a, b), phases, strict=True)
    ]
    compare_rows(model.reconcile_items(gaeb.Document(x51)), sides[0], sides[1])
    oracle.record("elemental", "reconciled X50 with X51")


def draw_costing(
    oracle: Reference,
    found: tuple[Entry, tuple[bytes, ...]],
    bill: ET._Element,
    names: list[str],
    data: st.DataObject,
    *,
    embed: bool = False,
) -> bytes | None:
    row, pool = found
    header = ET.fromstring(pool[data.draw(st.integers(0, len(pool) - 1))], C.PARSER)
    built = C.elemental(Context(row, data.draw), header, bill, names, embed=embed)
    raw = ET.tostring(built, pretty_print=True)
    if oracle.validate(row.xsd, raw) is None:
        oracle.record("elemental", f"X{row.phase} rejected by System.Xml")
        return None
    return raw


def embedded(
    oracle: Reference,
    found: tuple[Entry, tuple[bytes, ...]],
    tree: ET._Element,
    raw80: bytes,
    raw52: bytes | None,
    data: st.DataObject,
) -> None:
    """An X51 that carries the bill: approaches, reconciliation and the X52 check."""
    raw = draw_costing(oracle, found, tree, ["1"], data, embed=True)
    if raw is None:
        return
    model = gaeb.Document(raw).model()
    assert isinstance(model, gaeb.ElementalCosting)
    expected = C.approaches(ET.fromstring(raw))
    if isinstance(expected, str):
        with pytest.raises(gaeb.GaebError) as gap:
            model.cost_approaches()
        assert gap.value.code == expected
    else:
        same_approaches(model.cost_approaches(), expected)
        oracle.record("elemental", "compared embedded approaches")
    if not currencies(ET.fromstring(raw), tree):
        reconciled(oracle, model, raw, raw80)
        oracle.record("elemental", "reconciled embedded bill")
    if raw52 is not None:
        findings = model.check_calculation(gaeb.Document(raw52))
        wanted = Counter(
            ("cost.position", n.sourceline)
            for n in C.misplaced(ET.fromstring(raw), ET.fromstring(raw52))
        )
        assert Counter((f.code, f.line) for f in findings) == wanted
        oracle.record("elemental", "checked X52 against embedded bill")


@given(st.data())
def test_elemental(
    oracle: Reference,
    bill: Source,
    costings: Costings,
    headers: Headers,
    data: st.DataObject,
) -> None:
    """X50 and X51 on a bill: reconciliation among each other and with the bill (K10)."""
    if not costings:
        oracle.record("elemental", "no X50 or X51 in this version")
        return
    raw80 = draw_bill(oracle, bill, data)
    if raw80 is None:
        return
    tree = ET.fromstring(raw80, C.PARSER)
    if tree.find("{*}Award/{*}BoQ/{*}BoQInfo") is None:
        return
    numbers = st.integers(1, 999).map(str)
    names = data.draw(st.lists(numbers, min_size=1, max_size=5, unique=True))
    others = data.draw(st.lists(numbers, max_size=3, unique=True))
    phases = (
        data.draw(st.sampled_from(["50.1", "50.2"])),
        data.draw(st.sampled_from(["51.1", "51.2"])),
    )
    x50 = draw_costing(oracle, costings[phases[0]], tree, [*names[:2], *others], data)
    x51 = draw_costing(oracle, costings[phases[1]], tree, names, data)
    if x50 is None or x51 is None:
        return
    oracle.record("elemental", "consistent X50 and X51")
    model = gaeb.Document(x51).model()
    assert isinstance(model, gaeb.ElementalCosting)
    against_bill(oracle, model, x51, raw80)
    if len({*names[:2], *others}) == len([*names[:2], *others]):
        catalogues(oracle, x50, x51, phases)
    x52, pool = rows(bill.xsd.parent.parent, bill.version)[1], headers
    raw52 = draw_calculation(oracle, x52, pool, tree, data)
    embedded(oracle, costings[phases[1]], tree, raw80, raw52, data)
