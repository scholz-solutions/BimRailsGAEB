"""Every answer error relative to its source is found, correct pairs pass."""

from collections import Counter
from copy import deepcopy
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
from check import Reference, located
from generate import Draw
from hypothesis import given, reject
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import (
    CHECKS,
    GENERATED,
    Pair,
    applicable,
    generated_answer,
    published_pairs,
)
from paths import path, within
from profiles import Entry, entries

# The session fixtures and inputs of the profile properties.
from test_profiles import oracle, published, root, valid_input

__all__ = ["oracle", "root"]

POSITIONS = ("{*}Item", "{*}MarkupItem", "{*}OrderItem")


@cache
def foreign_pairs(files: Path) -> list[Pair]:
    return list(published_pairs(files, published(files)))


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    if "pair" in metafunc.fixturenames:
        metafunc.parametrize(
            "pair", [pytest.param(p, id=p.name) for p in foreign_pairs(files)]
        )
    elif "origin" in metafunc.fixturenames:
        metafunc.parametrize(
            "origin",
            [
                pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}")
                for r in entries(files)
                if r.phase in GENERATED
            ],
        )


def documents(pair: Pair) -> list[gaeb.Document]:
    return [gaeb.Document(ET.tostring(tree)) for tree in pair.sources]


def confirm(oracle: Reference, prop: str, pair: Pair) -> list[gaeb.Document]:
    sources = documents(pair)
    findings = CHECKS[pair.kind](sources, gaeb.Document(ET.tostring(pair.answer)))
    located(findings)
    assert not findings, [(e.code, e.path, e.message) for e in findings]
    oracle.record(prop, f"confirmed {pair.kind}")
    return sources


def steps(node: ET._Element) -> list[int]:
    """Child indices from the node up to the root."""
    found = []
    parent = node.getparent()
    while parent is not None:
        found.append(parent.index(node))
        node, parent = parent, parent.getparent()
    return found


def mutate(
    oracle: Reference,
    prop: str,
    pair: Pair,
    sources: list[gaeb.Document],
    draw: Draw,
) -> None:
    mutation = draw(st.sampled_from(applicable(pair.kind)))
    answer = deepcopy(pair.answer)
    node = mutation.apply(pair, answer, draw)
    if node is None:
        oracle.record(prop, f"{pair.kind}: no {mutation.name}")
        return
    raw = ET.tostring(answer)
    placed = ET.fromstring(raw)
    for index in reversed(steps(node)):
        placed = placed[index]
    # The changed node or the position that contains it.
    lines = {path(n) for n in (placed, *placed.iterancestors(*POSITIONS))}
    findings = CHECKS[pair.kind](sources, gaeb.Document(raw))
    located(findings)
    found = Counter(e.code for e in findings)
    expected = mutation.codes[pair.kind]
    detail = (mutation.name, mutation.rule, lines, [(e.code, e.path) for e in findings])
    if not expected:
        assert not found, detail
        oracle.record(prop, f"{pair.kind}: permitted {mutation.name}")
        return
    assert expected <= set(found), detail
    if mutation.anchored:
        for code in expected:
            assert any(
                e.path in lines or within(e.path, placed)
                for e in findings
                if e.code == code
            ), (
                code,
                detail,
            )
    oracle.record(prop, f"{pair.kind}: detected {mutation.name}")


@given(st.data())
def test_published_pairs(oracle: Reference, pair: Pair, data: st.DataObject) -> None:
    oracle.record("pairs", "input")
    if oracle.validate(pair.xsd, ET.tostring(pair.answer)) is not None:
        oracle.record("pairs", "valid input")
    sources = confirm(oracle, "pairs", pair)
    mutate(oracle, "pairs", pair, sources, data.draw)


@given(st.data())
def test_generated_pairs(
    oracle: Reference, root: Path, origin: Entry, data: st.DataObject
) -> None:
    prop = "generated pairs"
    _, _, tree = valid_input(oracle, origin, data, prop)
    built = generated_answer(
        root / "files", origin.version, tree.getroottree(), data.draw
    )
    if built is None:
        oracle.record(prop, f"X{origin.phase}: nothing to answer")
        return
    pair, _ = built
    if oracle.validate(pair.xsd, ET.tostring(pair.answer)) is None:
        # The relabelled answer must itself be a valid document of its phase.
        reject()
    sources = confirm(oracle, prop, pair)
    mutate(oracle, prop, pair, sources, data.draw)
