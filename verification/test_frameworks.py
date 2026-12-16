"""K7: framework contracts and their call-offs from schema-valid sources.

X83Z -> X84Z -> X86ZR (GAEB 3.2-3.4 §§5.1-5.2) and X86ZR or X86 -> X86ZE
(§5.3) with caller content. Sources are drawn from the official XSD and
confirmed by the reference validator. Results must be valid for their phase,
pass the pair check of K6 and carry what the caller ordered: §5.3 and the
published example 01 (2014-03) give each call-off position the framework
OZ in Description/WICNo and the ordered quantity.
"""

import re
from collections import Counter
from collections.abc import Iterator
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
import transitions as T
from check import Reference, Source, located, reference
from generate import present
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import entries
from test_transitions import (
    APIS,
    PARSER,
    Inputs,
    Starts,
    answer,
    bidders,
    dates,
    draw_source,
    programs,
    provided,
    published,
    supply,
    texts,
    times,
)

PROP = "framework"
REQUIRED = {
    PROP: [
        "complete X84Z",
        "complete X86ZR",
        "time award confirmed",
        "complete X86ZE from X86ZR",
        "call-off confirmed",
        "ordered positions and quantities",
    ],
}
SOURCES = ("83Z", "86ZR", "86")


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "framework" not in metafunc.fixturenames:
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    # Rendering draws its vocabulary from the publisher files.
    published(files)
    metafunc.parametrize(
        "framework",
        [
            pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}")
            for r in entries(files)
            if r.phase in SOURCES
        ],
        scope="module",
    )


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


def valid(oracle: Reference, framework: Source, raw: bytes, phase: str) -> bool:
    row = T.schema_of(framework.xsd.parent.parent, raw, framework.version, phase)
    return oracle.validate(row.xsd, raw) is not None


def later(raw: bytes) -> st.SearchStrategy[str]:
    """The date of an export run of its own (GAEB 3.2 §11.2.3, 3.3 §11.2.2,
    3.4 §12.2.2): an answer does not repeat its source's GAEBInfo."""
    exported = ET.fromstring(raw, PARSER).findtext("{*}GAEBInfo/{*}Date")
    return dates.filter(lambda d: d != exported)


def award_model(raw: bytes) -> gaeb.Award:
    model = gaeb.Document(raw).model()
    assert isinstance(model, gaeb.Award)
    return model


def time_bid(
    oracle: Reference, framework: Source, raw: bytes, data: st.DataObject
) -> bytes | None:
    """X83Z -> X84Z with every open entry answered by the caller."""
    if "84Z" not in provided(framework, raw):
        oracle.record(PROP, "no X84Z in this edition")
        return None
    model = award_model(raw)
    tree = Starts(raw)
    day, program = data.draw(dates), data.draw(programs)
    inputs: Inputs = {}
    try:
        result = supply(model, "84Z", day, program, inputs)
        for _ in range(4):
            fillable = [o for o in result.open if o.code in APIS["84Z"].codes]
            if not fillable:
                break
            while fillable:
                chosen = answer(tree, "84Z", fillable, inputs, data)
                fillable = [o for o in fillable if o not in chosen]
            result = supply(model, "84Z", day, program, inputs)
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        located([exc])
        oracle.record(PROP, f"time bid refused {exc.code}")
        return None
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(PROP, f"X84Z left open: {codes}")
        return None
    out = result.document.to_bytes()
    assert valid(oracle, framework, out, "84Z")
    oracle.record(PROP, "complete X84Z")
    return out


def time_award(
    oracle: Reference, framework: Source, raw: bytes, data: st.DataObject
) -> bytes | None:
    """X83Z + X84Z -> X86ZR (§5.2): valid and confirmed by check_time_award."""
    offer = time_bid(oracle, framework, raw, data)
    if offer is None:
        return None
    model = award_model(raw)
    bid = gaeb.Document(offer)
    try:
        result = model.award_time_bid(
            bid,
            data.draw(later(offer)),
            data.draw(programs),
            time=data.draw(times),
            program_name=data.draw(texts),
            agreement_date=data.draw(dates),
        )
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        located([exc])
        oracle.record(PROP, f"time award refused {exc.code}")
        return None
    assert result.document.phase == "86ZR"
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(PROP, f"X86ZR left open: {codes}")
        return None
    out = result.document.to_bytes()
    assert valid(oracle, framework, out, "86ZR")
    oracle.record(PROP, "complete X86ZR")
    findings = model.check_time_award(bid, result.document)
    assert not findings, [(f.code, f.line, f.message) for f in findings[:3]]
    oracle.record(PROP, "time award confirmed")
    return out


def number(item: ET._Element) -> str | None:
    """The framework OZ as the published X86ZE gives it in WICNo."""
    if item.get("RNoIndex"):
        return None
    parts = [a.get("RNoPart") for a in item.iterancestors("{*}BoQCtgy")]
    return ".".join(str(p) for p in (*reversed(parts), item.get("RNoPart")))


WICNO = re.compile(r"\d+(\.\d+)*")


def framework_rows(raw: bytes) -> list[ET._Element]:
    """Every service of the framework bill: positions and MastAgrItems."""
    tree = ET.fromstring(raw, PARSER)
    return [
        n
        for n in tree.iter("*")
        if n.get("RNoPart") is not None and ET.QName(n).localname != "BoQCtgy"
    ]


def normal(oz: str) -> tuple[int, ...]:
    return tuple(int(p) for p in oz.split("."))


def nameable(item: ET._Element, rows: list[ET._Element]) -> bool:
    """X86ZE tgItem/WICNo (pattern \\d+(\\.\\d+)*, 40 characters) names
    exactly one framework service (GAEB 3.2-3.4 §§4.2.1, 5.3)."""
    oz = number(item)
    if oz is None or len(oz) > 40 or not WICNO.fullmatch(oz):
        return False
    numbers = [number(r) for r in rows]
    same = [n for n in numbers if n and WICNO.fullmatch(n) and normal(n) == normal(oz)]
    return len(same) == 1


# Services a call-off orders by quantity or material value (GAEB 3.2-3.4
# §5.3, X86ZE tgItem/Qty, tgHourItem/Qty, tgMaterialItem/PredIT).
VALUES = {
    "Item": ("Qty", st.decimals(Decimal("0.001"), Decimal(9999), places=3)),
    "HourItem": ("Qty", st.decimals(Decimal("0.001"), Decimal(9999), places=3)),
    "MaterialItem": ("PredIT", st.decimals(Decimal("0.01"), Decimal(99999), places=2)),
}


def services(raw: bytes) -> list[ET._Element]:
    """Positions and framework services of the bill (§5.3), by ID."""
    return [
        n
        for n in framework_rows(raw)
        if n.get("ID")
        and ET.QName(n).localname in VALUES
        and ET.QName(present(n.getparent())).localname in {"Itemlist", "MastAgrItems"}
    ]


def line(node: ET._Element, value: Decimal) -> gaeb.CallOffLine:
    if ET.QName(node).localname == "MaterialItem":
        return gaeb.CallOffLine(str(node.get("ID")), material=value)
    return gaeb.CallOffLine(str(node.get("ID")), quantity=value)


def ordered(
    oracle: Reference,
    framework: Source,
    raw: bytes,
    origin: str,
    data: st.DataObject,
) -> None:
    """X86ZR or X86 -> X86ZE with drawn services, quantities and header."""
    candidates = services(raw)
    if not candidates:
        oracle.record(PROP, f"X{origin} without positions")
        return
    chosen = data.draw(
        st.lists(st.sampled_from(candidates), min_size=1, max_size=5, unique_by=id)
    )
    quantities = [data.draw(VALUES[ET.QName(n).localname][1]) for n in chosen]
    start = data.draw(dates)
    rows = framework_rows(raw)
    # Without RNoIndex the OZ is the dotted RNoPart chain of the example.
    strict = origin == "86ZR" and all(r.get("RNoIndex") is None for r in rows)
    refused = any(not nameable(n, rows) for n in chosen)
    model = award_model(raw)
    try:
        result = model.prepare_call_off(
            data.draw(later(raw)),
            data.draw(programs),
            time=data.draw(times),
            program_name=data.draw(texts),
            contract_number=data.draw(texts),
            contract_date=data.draw(dates),
            bill_date=data.draw(dates),
            start=start,
            end=data.draw(dates.filter(lambda d: d >= start)),
            sites=[data.draw(bidders)],
            lines=[line(n, q) for n, q in zip(chosen, quantities, strict=True)],
        )
    except gaeb.GaebError as exc:
        # E.g. an X86 without MastAgrInfo authorizes no call-off (§5.1).
        located([exc])
        if strict:
            assert refused, exc.message
            assert exc.code == "phase.reference", exc.message
        oracle.record(PROP, f"call-off from X{origin} refused {exc.code}")
        return
    assert not (strict and refused), "accepted a framework OZ WICNo cannot name"
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(PROP, f"X86ZE from X{origin} left open: {codes}")
        return
    out = result.document.to_bytes()
    assert valid(oracle, framework, out, "86ZE")
    oracle.record(PROP, f"complete X86ZE from X{origin}")
    findings = model.check_call_off(result.document)
    assert not findings, [(f.code, f.line, f.message) for f in findings[:3]]
    oracle.record(PROP, "call-off confirmed")
    called = [
        (
            ET.QName(n).localname,
            n.findtext("{*}Description/{*}WICNo"),
            Decimal(n.findtext(f"{{*}}{VALUES[ET.QName(n).localname][0]}") or "NaN"),
        )
        for n in ET.fromstring(out, PARSER).iter(*(f"{{*}}{k}" for k in VALUES))
    ]
    expected = [
        (ET.QName(n).localname, number(n), q)
        for n, q in zip(chosen, quantities, strict=True)
    ]
    assert len(called) == len(expected), (called, expected)
    for (kind, wic, qty), (wanted_kind, oz, wanted) in zip(
        called, expected, strict=True
    ):
        assert (kind, qty) == (wanted_kind, wanted), (called, expected)
        assert oz is None or wic == oz, (called, expected)
    oracle.record(PROP, "ordered positions and quantities")


def widths(tree: ET._Element, kinds: set[str], default: int) -> list[int]:
    return [
        int(b.findtext("{*}Length") or default)
        for b in tree.iter("{*}BoQBkdn")
        if b.findtext("{*}Type") in kinds
    ]


def width(node: ET._Element, levels: list[int], items: list[int]) -> int:
    """The digits BoQBkdn gives the node's level."""
    if ET.QName(node).localname != "BoQCtgy":
        return items[0] if items else 4
    depth = len(list(node.iterancestors("{*}BoQCtgy")))
    return levels[depth] if depth < len(levels) else 2


def distinct(raw: bytes) -> bytes:
    """Give every category and service its own OZ in the widths of
    BoQBkdn (GAEB 3.2-3.4 §4.2.1); drawn values often repeat one number."""
    tree = ET.fromstring(raw, PARSER)
    levels = widths(tree, {"BoQLevel", "Lot"}, 2)
    items = widths(tree, {"Item"}, 4)
    counters: Counter[tuple[object, int]] = Counter()
    for node in [n for n in tree.iter("*") if n.get("RNoPart") is not None]:
        scope = next(node.iterancestors("{*}BoQCtgy"), None)
        digits = width(node, levels, items)
        counters[scope, digits] += 1
        node.set("RNoPart", str(counters[scope, digits]).zfill(digits)[-digits:])
        node.attrib.pop("RNoIndex", None)
    return ET.tostring(tree)


@given(st.data())
def test_framework(oracle: Reference, framework: Source, data: st.DataObject) -> None:
    """Framework bid, award and call-off from drawn sources with caller content."""
    raw = draw_source(oracle, framework, data, PROP)
    if framework.phase != "86":
        numbered = distinct(raw)
        if oracle.validate(framework.xsd, numbered) is not None:
            raw = numbered
            oracle.record(PROP, "distinct OZ")
    if framework.phase == "83Z":
        contract = time_award(oracle, framework, raw, data)
        if contract is not None:
            ordered(oracle, framework, contract, "86ZR", data)
        return
    if "86ZE" not in provided(framework, raw):
        oracle.record(PROP, f"no X86ZE from this X{framework.phase}")
        return
    ordered(oracle, framework, raw, framework.phase, data)
