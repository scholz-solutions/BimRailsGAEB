"""K6: X85 alternative and difference bids against their X83.

The X83 is drawn from the official XSD and confirmed by the reference
validator, or taken from a publisher. The X85 is built with lxml from the
transfer rule (alternatives.py) and must itself be schema-valid; the library
must accept it, then find every rule a mutation breaks at the changed position.
"""

from collections import Counter
from collections.abc import Iterator
from copy import deepcopy
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
from alternatives import DIFFERENCE, NAME, Answer, applicable, build
from check import Reference, Source, located, reference
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import by_number, positions
from profiles import entries
from test_pairs import steps
from test_profiles import published, reported
from test_transitions import draw_source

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
}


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
