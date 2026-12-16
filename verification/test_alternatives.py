"""K6: X85 alternative and difference bids against their X83.

The X83 is drawn from the official XSD and confirmed by the reference
validator, or taken from a publisher. The X85 is built with lxml from the
transfer rule (alternatives.py) and must itself be schema-valid; the library
must accept it, then find every rule a mutation breaks at the changed position.
"""

from collections import Counter
from collections.abc import Iterator
from copy import deepcopy
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
import transitions as T
from alternatives import DIFFERENCE, NAME, Answer, applicable, build
from check import Reference, Source, located, reference
from generate import Draw
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import by_number, positions
from profiles import entries
from test_pairs import steps
from test_profiles import published, reported
from test_transitions import (
    Starts,
    bidders,
    dates,
    draw_source,
    owner_id,
    programs,
    texts,
)

PROP = "alternative"
POSITIONS = ("{*}Item", "{*}MarkupItem")
REQUIRED = {
    PROP: [
        "confirmed complete X85",
        "confirmed difference X85",
        *(
            f"detected {name}"
            for name in (
                "full identical position",
                "valued omission",
                "requested position as new",
                "unknown OZ",
                "duplicate OZ",
                "missing position",
                "empty difference bid",
                "unnamed base offer",
                "other base offer",
                "ambiguous base offer",
                "named complete offer",
            )
        ),
        "permitted changed modified position",
        "permitted omitted position in a difference bid",
    ],
    "alternative limit": [
        "refused amounts beyond 11 digits",
        "complete X85 within 11 digits",
    ],
}
LIMIT = Decimal(10) ** 11


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "request_bill" not in metafunc.fixturenames:
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X83")
        for r in entries(files)
        if r.phase == "83"
    ]
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.path.name}")
        for r in published(files)
        if r.phase == "83"
    ]
    metafunc.parametrize("request_bill", generated + originals)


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


def checked(request: gaeb.Award, answer: Answer, raw: bytes) -> list[gaeb.Diagnostic]:
    bid = gaeb.Document(raw)
    if answer.difference:
        return request.check_difference_bid(bid, NAME)
    return request.check_alternative(bid)


def kind(answer: Answer) -> str:
    return "difference" if answer.difference else "complete"


@given(st.data())
def test_alternative(
    oracle: Reference, root: Path, request_bill: Source, data: st.DataObject
) -> None:
    """X83 -> X85: a rule-conform answer passes, every broken rule is located."""
    raw = draw_source(oracle, request_bill, data, PROP)
    source = ET.fromstring(raw).getroottree()
    if len(by_number(source)) < len(positions(source)):
        # GAEB 3.1 §2.7.2.1, 3.2-3.4 §4.2.1: an OZ names one position.
        with pytest.raises(gaeb.GaebError) as refused:
            gaeb.Document(raw).model()
        assert refused.value.code == "gaeb.duplicate", refused.value.message
        oracle.record(PROP, "refused ambiguous OZ in the request")
        return
    request = gaeb.Document(raw).model()
    assert isinstance(request, gaeb.Award)
    difference = request_bill.version in DIFFERENCE and data.draw(st.booleans())
    answer = build(
        root / "files", request_bill.version, source, data.draw, difference=difference
    )
    if answer is None:
        oracle.record(PROP, "no positions to answer")
        return
    built = ET.tostring(answer.tree)
    if oracle.validate(answer.xsd, built) is None:
        oracle.record(PROP, f"X85 {kind(answer)} rejected by System.Xml")
        return
    findings = checked(request, answer, built)
    located(findings)
    assert not findings, [(e.code, e.line, e.message) for e in findings]
    oracle.record(PROP, f"confirmed {kind(answer)} X85")
    for mutation in applicable(answer):
        tree = deepcopy(answer.tree)
        node = mutation.apply(answer, tree, data.draw)
        if node is None:
            continue
        changed = ET.tostring(tree)
        placed = ET.fromstring(changed)
        for index in reversed(steps(node)):
            placed = placed[index]
        lines = {
            reported(n.sourceline) for n in (placed, *placed.iterancestors(*POSITIONS))
        }
        findings = checked(request, answer, changed)
        located(findings)
        found = Counter(e.code for e in findings)
        detail = (
            mutation.name,
            mutation.rule,
            lines,
            [(e.code, e.line) for e in findings],
        )
        if not mutation.codes:
            assert not found, detail
            oracle.record(PROP, f"permitted {mutation.name}")
            continue
        assert set(mutation.codes) <= set(found), detail
        if mutation.anchored:
            code = mutation.codes[0]
            assert any(reported(e.line) in lines for e in findings if e.code == code), (
                detail
            )
        oracle.record(PROP, f"detected {mutation.name}")


def bound(
    request: ET._Element,
    prices: dict[str, Decimal],
    quantities: dict[str, Decimal],
    markups: dict[str, Decimal],
) -> Decimal:
    """An upper bound of every X85 amount: all items plus every markup on all of them."""
    items = Decimal(0)
    for node in request.iter("{*}Item"):
        ident = node.get("ID") or ""
        price = prices.get(ident)
        quantity = quantities.get(ident)
        if quantity is None and node.findtext("{*}Qty"):
            quantity = Decimal(str(node.findtext("{*}Qty")).strip())
        if quantity is None and node.findtext("{*}LumpSumItem") == "Yes":
            quantity = Decimal(1)
        if price is not None and quantity is not None:
            items += abs(price * quantity)
    rates = sum((abs(r) for r in markups.values()), Decimal(0))
    return items * (1 + rates / 100)


# Unit prices up to the tgDecimal_13_3 limit, so sums can pass 11 digits.
large = st.sampled_from([Decimal("9.999"), Decimal("9999999999.999")]).flatmap(
    lambda top: st.decimals(top / 10, top, places=3)
)
quantities = st.decimals(Decimal("0.001"), Decimal("99999999.999"), places=3)
rates = st.decimals(Decimal(0), Decimal(50), places=2)


class Caller:
    """Caller content for prepare_alternative, keyed like the open entries."""

    def __init__(self) -> None:
        self.prices: dict[str, Decimal] = {}
        self.quantities: dict[str, Decimal] = {}
        self.markups: dict[str, Decimal] = {}
        self.complements: dict[tuple[str, str], str] = {}

    def answer(
        self, entry: gaeb.Diagnostic, node: ET._Element | None, draw: Draw
    ) -> bool:
        ident = owner_id(node) or ""
        if entry.code == "phase.price":
            self.prices[ident] = draw(large)
        elif entry.code == "phase.quantity":
            self.quantities[ident] = draw(quantities)
        elif entry.code == "phase.markup":
            self.markups[ident] = draw(rates)
        elif entry.code == "phase.complement" and node is not None:
            self.complements[ident, str(node.get("MarkLbl"))] = draw(texts)
        else:
            return False
        return True


@given(st.data())
def test_alternative_limit(
    oracle: Reference, request_bill: Source, data: st.DataObject
) -> None:
    """GAEB 3.2-3.4 §2.1.2: an X85 total beyond 11 integer digits is refused, not written."""
    prop = "alternative limit"
    raw = draw_source(oracle, request_bill, data, prop)
    try:
        request = gaeb.Document(raw).model()
    except gaeb.GaebError as exc:
        oracle.record(prop, f"refused request {exc.code}")
        return
    assert isinstance(request, gaeb.Award)
    starts = Starts(raw)
    day, program = data.draw(dates), data.draw(programs)
    caller = Caller()
    bidder = data.draw(bidders)
    vat = data.draw(st.none() | st.decimals(Decimal(0), Decimal("99.99"), places=2))

    def derive() -> gaeb.Derivation:
        return request.prepare_alternative(
            day,
            program,
            permitted=True,
            bidder=bidder,
            vat=vat,
            prices=caller.prices,
            quantities=caller.quantities,
            markups=caller.markups,
            complements=caller.complements,
        )

    try:
        result = derive()
        for _ in range(3):
            answered = [
                caller.answer(o, starts.element(o.line, o.column), data.draw)
                for o in result.open
            ]
            if not any(answered):
                break
            result = derive()
    except gaeb.GaebError as exc:
        located([exc])
        if exc.code != "phase.input" or "11 integer digits" not in exc.message:
            oracle.record(prop, f"refused {exc.code}")
            return
        tree = ET.fromstring(raw)
        limit = bound(tree, caller.prices, caller.quantities, caller.markups)
        assert limit * (1 + (vat or Decimal(0)) / 100) >= LIMIT, (exc.message, limit)
        oracle.record(prop, "refused amounts beyond 11 digits")
        return
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(prop, f"left open: {codes}")
        return
    out = result.document.to_bytes()
    row = T.schema_of(request_bill.xsd.parent.parent, out, request_bill.version, "85")
    assert oracle.validate(row.xsd, out) is not None, row.xsd
    findings = request.check_alternative(result.document)
    assert not findings, [(f.code, f.message) for f in findings[:3]]
    oracle.record(prop, "complete X85 within 11 digits")
