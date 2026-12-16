"""K7: follow-ups that carry what the caller selects from schema-valid sources.

X86 -> X83 supplement request (GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3):
the request repeats the selected supplement positions, which carry their
supplement number (CONo 1-998), with the status "Filed" (angemeldet).
X83 -> X93 project inquiry (GAEB 3.1 §7, 3.2-3.4 §9): one order item per
selected supplier article (tgItem/Product/Article) with its ArtNo, unit and
the requested or the article's quantity. Sources are drawn from the official
XSD and confirmed by the reference validator; expectations come from the
source document, the rule text and the target XSD.
"""

from collections.abc import Iterator
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import pytest
import transitions as T
import xmlschema
from check import Reference, Source, located, reference
from foreign import select
from generate import present
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import by_number
from pairs import positions as pair_positions
from profiles import entries
from test_transitions import PARSER, dates, draw_source, programs, published

REQUIRED = {
    "supplement": [
        "complete X83 with the selected positions",
        "left open without selection",
        "refused main contract position",
        "refused unknown ID",
    ],
    "inquiry": [
        "complete X93 with the selected articles",
        "left open without selection",
        "refused unknown article",
    ],
}
LINKS = ("RefItem", "RefBaseItem", "RefRNo")


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    # Rendering draws its vocabulary from the publisher files.
    inputs = published(files)
    for name, phase in (("contract", "86"), ("invitation", "83")):
        if name in metafunc.fixturenames:
            generated = [
                pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}")
                for r in entries(files)
                if r.phase == phase
            ]
            originals = [
                pytest.param(r, id=f"{r.path.parent.name}-{r.path.name}")
                for r in inputs
                if r.phase == phase
            ]
            metafunc.parametrize(name, generated + originals, scope="module")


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


def award_model(oracle: Reference, prop: str, raw: bytes) -> gaeb.Award | None:
    """The model; GAEB 3.1 §2.7.2.1, 3.2-3.4 §4.2.1 refuse an OZ given twice."""
    tree = ET.fromstring(raw, PARSER).getroottree()
    try:
        model = gaeb.Document(raw).model()
    except gaeb.GaebError as exc:
        assert exc.code == "gaeb.duplicate", exc.message
        assert len(by_number(tree)) < len(pair_positions(tree)), exc.message
        oracle.record(prop, "refused ambiguous OZ")
        return None
    assert isinstance(model, gaeb.Award)
    return model


def positions(tree: ET._Element) -> list[ET._Element]:
    return [
        n
        for n in tree.iter("{*}Item", "{*}MarkupItem")
        if ET.QName(present(n.getparent())).localname == "Itemlist"
    ]


def supplement(item: ET._Element) -> bool:
    """A position marked with its own supplement number (tgCONo 1-998)."""
    number = (item.findtext("{*}CONo") or "").strip()
    return number.isdigit() and 1 <= int(number) <= 998


def linked(tree: ET._Element, items: list[ET._Element], chosen: set[str]) -> bool:
    """A selected position refers to a position outside the selection or to a
    performance description the bill lacks (tgRefItem)."""
    described = {str(n.get("ID")).strip() for n in tree.iter("{*}PerfDescr")}
    return any(
        link.get("IDRef", "").strip() not in chosen
        for item in items
        for link in item.iter(*(f"{{*}}{n}" for n in LINKS))
    ) or any(
        link.get("IDRef", "").strip() not in described
        for item in items
        for link in item.iter("{*}RefPerfNo")
    )


def valid(oracle: Reference, source: Source, raw: bytes, phase: str) -> bool:
    row = T.schema_of(source.xsd.parent.parent, raw, source.version, phase)
    return oracle.validate(row.xsd, raw) is not None


def drawn(tree: ET._Element, data: st.DataObject) -> list[ET._Element]:
    """A few drawn items; large publisher bills have thousands."""
    items = list(tree.iter("{*}Item"))
    if not items:
        return []
    picks = st.lists(st.integers(0, len(items) - 1), max_size=6, unique=True)
    return [items[i] for i in data.draw(picks)]


@cache
def item_order(xsd: Path) -> tuple[list[str], list[str]]:
    """tgItem children in schema order and the tgCOStatus values."""
    schema = xmlschema.XMLSchema10(str(xsd), validation="lax", allow="local")
    item = schema.types["tgItem"]
    status = schema.types["tgCOStatus"]
    assert isinstance(item, xmlschema.validators.XsdComplexType)
    assert isinstance(item.content, xmlschema.validators.XsdGroup)
    assert isinstance(status, xmlschema.validators.XsdAtomicRestriction)
    names = [e.local_name for e in item.content.iter_elements()]
    states = status.enumeration or []
    return [str(n) for n in names], [str(v) for v in states]


def marked(raw: bytes, xsd: Path, data: st.DataObject) -> bytes:
    """Mark drawn positions as supplement positions with their own CONo
    (tgItem/CONo 1-998) in the schema's element order."""
    order, states = item_order(xsd)
    after = order[order.index("COStatus") + 1 :]
    tree = ET.fromstring(raw, PARSER)
    for item in drawn(tree, data):
        if item.find("{*}CONo") is not None:
            continue
        namespace = ET.QName(item).namespace
        number = ET.Element(f"{{{namespace}}}CONo")
        number.text = str(data.draw(st.integers(1, 998)))
        status = ET.Element(f"{{{namespace}}}COStatus")
        status.text = data.draw(st.sampled_from(states))
        drop = item.find("{*}COStatus")
        if drop is not None:
            item.remove(drop)
        following = [c for c in item if ET.QName(c).localname in after]
        if following:
            following[0].addprevious(number)
        else:
            item.append(number)
        number.addnext(status)
    return ET.tostring(tree)


REFUSALS = {
    "main": ("phase.supplement", "main contract position"),
    "unknown": ("phase.id", "unknown ID"),
}


class Choice(NamedTuple):
    """The supplement positions drawn, the IDs requested and any wrong ID."""

    chosen: list[ET._Element]
    selection: set[str]
    extra: str


def choose(items: list[ET._Element], data: st.DataObject) -> Choice:
    pool = [i for i in items if supplement(i)]
    chosen: list[ET._Element] = []
    if pool and data.draw(st.integers(0, 4)) > 0:
        chosen = data.draw(st.lists(st.sampled_from(pool), unique_by=id, min_size=1))
    selection = {str(i.get("ID")).strip() for i in chosen}
    main = [i for i in items if not supplement(i)]
    extra = data.draw(st.sampled_from(["none", "main", "unknown"]))
    if extra == "main" and main:
        selection.add(str(data.draw(st.sampled_from(main)).get("ID")).strip())
    elif extra == "unknown":
        selection.add(data.draw(st.text("abcdef", min_size=8, max_size=8)))
    else:
        extra = "none"
    return Choice(chosen, selection, extra)


def refused(
    oracle: Reference, tree: ET._Element, choice: Choice, exc: gaeb.GaebError
) -> None:
    code, outcome = REFUSALS.get(choice.extra, ("phase.reference", ""))
    assert exc.code == code, exc.message
    if not outcome:
        # Selected positions refer to positions left out (tgRefItem).
        assert linked(tree, choice.chosen, choice.selection), exc.message
        outcome = "reference outside the selection"
    if exc.line is not None:
        located([exc])
    oracle.record("supplement", f"refused {outcome}")


def without_edition(oracle: Reference, contract: Source, raw: bytes) -> bool:
    """3.1 editions without X83 refuse the request (phase.edition)."""
    files = contract.xsd.parent.parent
    if select(files, contract.version, "83", T.release_of(raw)) is not None:
        return False
    model = gaeb.Document(raw).model()
    assert isinstance(model, gaeb.Award)
    with pytest.raises(gaeb.GaebError) as refusal:
        model.request_supplement("2026-12-15", "v")
    assert refusal.value.code == "phase.edition", refusal.value.message
    oracle.record("supplement", "no X83 in this edition")
    return True


@given(st.data())
def test_supplement(oracle: Reference, contract: Source, data: st.DataObject) -> None:
    """X86 -> X83 for drawn supplement positions, main positions and unknown IDs."""
    prop = "supplement"
    raw = draw_source(oracle, contract, data, prop)
    supplemented = marked(raw, contract.xsd, data)
    if oracle.validate(contract.xsd, supplemented) is not None:
        raw = supplemented
        oracle.record(prop, "marked supplement positions")
    if without_edition(oracle, contract, raw):
        return
    tree = ET.fromstring(raw, PARSER)
    items = [i for i in positions(tree) if i.get("ID")]
    if len({str(i.get("ID")).strip() for i in items}) < len(items):
        oracle.record(prop, "ambiguous IDs")
        return
    choice = choose(items, data)
    model = award_model(oracle, prop, raw)
    if model is None:
        return
    try:
        result = model.request_supplement(
            data.draw(dates), data.draw(programs), items=sorted(choice.selection)
        )
    except gaeb.GaebError as exc:
        refused(oracle, tree, choice, exc)
        return
    assert choice.extra == "none", f"accepted a {choice.extra} ID"
    assert result.document.phase == "83"
    if not choice.selection:
        assert "phase.items" in {o.code for o in result.open}
        oracle.record(prop, "left open without selection")
        return
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(prop, f"left open: {codes}")
        return
    out = result.document.to_bytes()
    assert valid(oracle, contract, out, "83")
    derived = ET.fromstring(out, PARSER)
    assert {str(i.get("ID")).strip() for i in positions(derived)} == choice.selection
    # §4.6.3: every position of the request has the status "angemeldet".
    statuses = {n.text for n in derived.iter("{*}COStatus")}
    assert statuses <= {"Filed"}, statuses
    oracle.record(prop, "complete X83 with the selected positions")


def articles(tree: ET._Element) -> dict[tuple[str, int], ET._Element]:
    """Supplier articles by item ID and position in Product (tgItem/Product)."""
    found = {}
    for item in tree.iter("{*}Item"):
        product = item.find("{*}Product")
        if item.get("ID") and product is not None:
            for index, article in enumerate(product.findall("{*}Article")):
                found[str(item.get("ID")).strip(), index] = article
    return found


def filled(article: ET._Element, name: str) -> str | None:
    value = article.findtext(f"{{*}}{name}")
    return value if value and value.strip() else None


def supplied(raw: bytes, data: st.DataObject) -> bytes:
    """Name supplier articles at drawn positions (tgItem/Product/Article with
    ArtNo, Qty and QU in schema order, Product before QtyDeterm)."""
    tree = ET.fromstring(raw, PARSER)
    for item in drawn(tree, data):
        if item.find("{*}Product") is not None:
            continue
        namespace = ET.QName(item).namespace
        product = ET.Element(f"{{{namespace}}}Product")
        for _ in range(data.draw(st.integers(1, 2))):
            article = ET.SubElement(product, f"{{{namespace}}}Article")
            for name, value in (
                ("ArtNo", data.draw(st.text("ABC0123456789", min_size=1, max_size=10))),
                (
                    "Qty",
                    str(
                        data.draw(st.decimals(Decimal("0.01"), Decimal(999), places=2))
                    ),
                ),
                ("QU", data.draw(st.sampled_from(["m", "m2", "St", "kg"]))),
            ):
                ET.SubElement(article, f"{{{namespace}}}{name}").text = value
        determ = item.find("{*}QtyDeterm")
        if determ is not None:
            determ.addprevious(product)
        else:
            item.append(product)
    return ET.tostring(tree)


@given(st.data())
def test_inquiry(oracle: Reference, invitation: Source, data: st.DataObject) -> None:
    """X83 -> X93 for drawn supplier articles and quantities."""
    prop = "inquiry"
    raw = draw_source(oracle, invitation, data, prop)
    named = supplied(raw, data)
    if oracle.validate(invitation.xsd, named) is not None:
        raw = named
        oracle.record(prop, "named supplier articles")
    tree = ET.fromstring(raw, PARSER)
    files = invitation.xsd.parent.parent
    if select(files, invitation.version, "93", T.release_of(raw)) is None:
        oracle.record(prop, "no X93 in this edition")
        return
    found = articles(tree)
    # The inquiry lists the articles in the order of the bill.
    keys = list(found)
    chosen = (
        data.draw(st.lists(st.sampled_from(keys), unique=True, min_size=1))
        if keys and data.draw(st.integers(0, 4)) > 0
        else []
    )
    quantities = {
        k: data.draw(st.none() | st.decimals(Decimal("0.01"), Decimal(9999), places=2))
        for k in chosen
    }
    unknown = data.draw(st.integers(0, 3)) == 0
    if unknown:
        quantities["unknown-item", 0] = None
    model = award_model(oracle, prop, raw)
    if model is None:
        return
    try:
        result = model.prepare_inquiry(
            data.draw(dates), data.draw(programs), articles=quantities
        )
    except gaeb.GaebError as exc:
        if unknown:
            assert exc.code == "phase.id", exc.message
            oracle.record(prop, "refused unknown article")
        else:
            # E.g. an ID that two items share (tgItem/ID).
            assert exc.code != "phase.transition", exc.message
            oracle.record(prop, f"refused {exc.code}")
        return
    assert not unknown, "accepted an unknown article"
    if not chosen:
        assert "phase.items" in {o.code for o in result.open}
        oracle.record(prop, "left open without selection")
        return
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(prop, f"left open: {codes}")
        return
    out = result.document.to_bytes()
    assert valid(oracle, invitation, out, "93")
    lines = [
        (
            n.findtext("{*}ArtNo"),
            Decimal(n.findtext("{*}Qty") or "NaN"),
            n.findtext("{*}QU"),
        )
        for n in ET.fromstring(out, PARSER).iter("{*}OrderItem")
    ]
    expected = [
        (
            filled(found[k], "ArtNo"),
            quantities[k]
            if quantities[k] is not None
            else Decimal(str(filled(found[k], "Qty"))),
            filled(found[k], "QU"),
        )
        for k in keys
        if k in quantities
    ]
    assert lines == expected, (lines, expected)
    oracle.record(prop, "complete X93 with the selected articles")
