"""One pytest case per property and official XSD profile or publisher file."""

import os
import select
import signal
import warnings
from collections import Counter
from collections.abc import Iterator, Sequence
from copy import deepcopy
from decimal import Decimal
from functools import cache, lru_cache
from pathlib import Path
from typing import IO, NamedTuple

import bimrails_gaeb as gaeb
import branches
import edits
import paths
import prices
import pytest
import xmlschema
from canonical import XML_SPACE, canonical, exact, same
from check import (
    Fields,
    Reference,
    Source,
    check,
    decimals,
    editing,
    fuzz,
    identity,
    located,
    profile,
    reference,
    render,
    rules,
    schema,
)
from foreign import Original, edition, foreign
from generate import Options, Sample, collect, plans, values
from hypothesis import given, reject
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry, entries


@cache
def published(files: Path) -> list[Original]:
    inputs = list(foreign(files))
    if not inputs or not entries(files):
        raise pytest.UsageError("Missing GAEB inputs. Run just verify.")
    collect(row.tree for row in inputs)
    return inputs


def bill(row: Source) -> bool:
    # GAEB 3.1 §4.3 D84, 3.2 §4.6.18, 3.3–3.4 §4.6.19: a bid keeps the bill.
    return row.family == "Award" and row.phase.isdigit() and row.phase != "84"


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    inputs = published(files)
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}")
        for r in entries(files)
    ]
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.phase}-{r.path.name}")
        for r in inputs
    ]
    if "entry" in metafunc.fixturenames:
        metafunc.parametrize("entry", generated, scope="module")
    elif "bill" in metafunc.fixturenames:
        cases = generated + originals
        rows: list[Source] = [*entries(files), *inputs]
        metafunc.parametrize(
            "bill",
            [p for p, row in zip(cases, rows, strict=True) if bill(row)],
            scope="module",
        )
    elif "priced" in metafunc.fixturenames:
        metafunc.parametrize(
            "priced",
            [
                p
                for p, r in zip(originals, inputs, strict=True)
                if r.tree.find(".//{*}IT") is not None
            ],
        )
    elif "source" in metafunc.fixturenames:
        metafunc.parametrize("source", generated + originals, scope="module")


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
    if problems := validator.shortfalls():
        pytest.fail("Properties without effect:\n" + "\n".join(problems))


@pytest.fixture(scope="module")
def report(root: Path) -> Iterator[IO[str]]:
    (root / "types").mkdir(exist_ok=True)
    with (root / "coverage.tsv").open("w", encoding="utf-8", newline="") as out:
        print(
            "archive version phase elements attributes reachable_named isolated_named".replace(
                " ", "\t"
            ),
            file=out,
        )
        yield out


@lru_cache(maxsize=2)
def schema_inputs(xsd: Path) -> tuple[xmlschema.XMLSchema10, list[Sample]]:
    values.cache_clear()
    model = xmlschema.XMLSchema10(xsd, validation="lax", allow="local")
    return model, list(plans(model.elements["GAEB"]))


class Drawn(NamedTuple):
    doc: gaeb.Document
    fields: Fields | None
    tree: ET._Element


def draw_input(
    oracle: Reference,
    source: Source,
    data: st.DataObject,
    prop: str,
    *,
    empty_bill: bool = False,
) -> Drawn:
    if isinstance(source, Original):
        tree = source.tree.getroot()
        raw = source.path.read_bytes()
    else:
        model, samples = schema_inputs(source.xsd)

        @cache
        def pick(xs: Options) -> str:
            if isinstance(xs, st.SearchStrategy):
                return data.draw(xs)
            return data.draw(st.sampled_from(xs)) if len(xs) > 1 else xs[0]

        entry = model.elements["GAEB"]
        if empty_bill:
            path = next(
                p for p in branches.paths(entry) if p[-1].local_name == "BoQBkdn"
            )
            tree = render(source, entry, (branches.plans([path])[0], {}), pick)
            edits.numbering(tree, data.draw)
        else:
            tree = render(source, entry, data.draw(st.sampled_from(samples)), pick)
        raw = ET.tostring(tree)
    fields = oracle.validate(source.xsd, raw)
    oracle.record(prop, "input")
    if fields is not None:
        oracle.record(prop, "valid input")
    return Drawn(gaeb.Document(raw), fields, tree)


def valid_input(
    oracle: Reference, source: Source, data: st.DataObject, prop: str
) -> Drawn:
    """Draw a schema-valid input; publisher files are fixed and may be invalid."""
    drawn = draw_input(oracle, source, data, prop)
    if drawn.fields is None:
        if isinstance(source, Original):
            pytest.skip("System.Xml rejects this publisher file")
        # Hypothesis fails the test if too few drawn inputs are valid.
        reject()
    return drawn


# One worker writes the whole coverage report (pytest-xdist --dist loadgroup).
@pytest.mark.xdist_group("coverage")
def test_coverage(oracle: Reference, root: Path, entry: Entry, report: IO[str]) -> None:
    model, samples = schema_inputs(entry.xsd)
    result = profile(oracle, root / "types", model, entry, samples)
    print(*result, sep="\t", file=report, flush=True)


@given(st.data())
def test_round_trip(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, tree = draw_input(oracle, source, data, "round trip")
    raw = bytes(doc.to_bytes())
    # K1: the output is Canonical XML 2.0 with the specification's defaults,
    # computed here by the Python standard library, and a canonical input
    # comes back byte for byte.
    source_xml = ET.tostring(tree.getroottree())
    assert canonical(source_xml) == canonical(raw)
    expected = exact(source_xml)
    if expected is not None:
        assert raw == expected
        assert bytes(gaeb.Document(expected).to_bytes()) == expected
        oracle.record("round trip", "byte equal")
    # Converting to its own edition writes the document through the XML tree.
    try:
        written = doc.convert_release(doc.version, edition(source.xsd))
    except gaeb.GaebError as exc:
        assert exc.message, exc
    else:
        if not written.losses:
            assert same(written.document.to_bytes(), raw)
    if doc.family == "Award" and not edits.ambiguous_request(doc, tree):
        model = doc.model()
        assert isinstance(model, gaeb.Award)
        # The editor serializes its own copy of the core buffer.
        assert same(model.editor(schema(source.xsd)).document().to_bytes(), raw)


@given(st.data())
def test_detection(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, _ = draw_input(oracle, source, data, "detection")
    assert not doc.diagnostics
    identity(doc, (source.version, source.phase, source.family))


def duplicated(root: ET._Element) -> Counter[str | None]:
    return Counter(paths.path(node) for node in edits.duplicates(root))


@given(st.data())
def test_rules(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, tree = draw_input(oracle, source, data, "rules")
    rules(doc)
    changed = deepcopy(tree)
    groups = [
        items
        for items in (
            [p for p in edits.positions(n) if edits.oz(p) is not None]
            for n in changed.iter("{*}Itemlist")
        )
        if len(items) > 1
    ]
    if not groups:
        # Without an item level or fitting numbers GAEB defines no OZ.
        oracle.record("rules", "no positions with a defined OZ")
        return
    group = data.draw(st.sampled_from(groups))
    origin, target = data.draw(st.permutations(group))[:2]
    # GAEB 3.1 §2.7.2.3, 3.2–3.4 §4.2.3: sibling numbers must be unique.
    for name in ("RNoPart", "RNoIndex"):
        value = origin.get(name)
        if value is None:
            target.attrib.pop(name, None)
        else:
            target.set(name, value)
    raw = ET.tostring(changed)
    expected = duplicated(ET.fromstring(raw))
    assert expected
    findings = rules(gaeb.Document(raw))
    found = Counter(e.path for e in findings if e.code == "oz.duplicate")
    assert found == expected, (raw, [(e.code, e.path) for e in findings])
    oracle.record("rules", "detected duplicate OZ")


def xpath(node: ET._Element, namespace: str) -> str:
    """Spell the path of a node as Document.differences reports it."""
    steps = []
    for step in (*reversed(list(node.iterancestors())), node):
        name = ET.QName(step)
        local = name.localname if name.namespace == namespace else str(step.tag)
        index = 1 + sum(
            1 for s in step.itersiblings(preceding=True) if s.tag == step.tag
        )
        steps.append(f"/{local}[{index}]")
    return "".join(steps)


XML_SPACE_ATTRIBUTE = "{http://www.w3.org/XML/1998/namespace}space"


def preserved(node: ET._Element) -> bool:
    """Whether the nearest xml:space around a node says preserve."""
    for n in [node, *node.iterancestors()]:
        if (value := n.get(XML_SPACE_ATTRIBUTE)) is not None:
            return value == "preserve"
    return False


def written(node: ET._Element | None) -> str | None:
    """The text of an element as Canonical XML 2.0 writes it: trimmed, unless
    xml:space="preserve" is in scope."""
    if node is None:
        return None
    text = node.text or ""
    return text if preserved(node) else text.strip(XML_SPACE)


def changeable(root: ET._Element) -> list[tuple[ET._Element, str | None]]:
    """Leaf text nodes (None) and attributes that a change affects in isolation."""
    # Version, release and phase identify the profile; changing them makes
    # a different document type, which test_contradictions covers.
    identifying = {
        *root.iterfind("{*}GAEBInfo/{*}Version"),
        *root.iterfind("{*}GAEBInfo/{*}VersDate"),
        *root.iterfind("{*}*/{*}DP"),
    }
    texts: list[tuple[ET._Element, str | None]] = [
        (n, None)
        for n in root.iter("*")
        if not len(n) and n.text and n.text.strip(XML_SPACE) and n not in identifying
    ]
    # xml:space decides whether Canonical XML 2.0 trims the text in its scope,
    # so a change of it is no change in isolation.
    attributes = [
        (n, str(key))
        for n in root.iter("*")
        for key in n.attrib
        if key != XML_SPACE_ATTRIBUTE
    ]
    return texts + attributes


@given(st.data())
def test_difference(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, tree = draw_input(oracle, source, data, "difference")
    assert not doc.differences(doc)
    changed = deepcopy(tree)
    node, attribute = data.draw(st.sampled_from(changeable(changed)))
    before = node.text if attribute is None else node.get(attribute)
    assert before is not None
    text = st.characters(codec="utf-8", min_codepoint=32, max_codepoint=0xFFFD)

    # Canonical XML 2.0 trims text but not attribute values.
    def canonical(value: str) -> str:
        return value if attribute is not None else value.strip(XML_SPACE)

    after = data.draw(
        st.text(text, min_size=1).filter(
            lambda v: v.strip(XML_SPACE) and canonical(v) != canonical(before)
        )
    )
    path = xpath(node, ET.QName(changed).namespace or "")
    if attribute is None:
        node.text = after
        path += "/text()[1]"
    else:
        node.set(attribute, after)
        path += f"/@{attribute}"
    other = gaeb.Document(ET.tostring(changed))
    found = [(d.path, d.before, d.after) for d in doc.differences(other)]
    assert found == [(path, canonical(before), canonical(after))]
    oracle.record("difference", "localized change")


@given(st.data())
def test_decimals(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, fields, _ = draw_input(oracle, source, data, "decimals")
    decimals(doc, fields)


@given(st.data())
def test_contradictions(oracle: Reference, entry: Entry, data: st.DataObject) -> None:
    _, _, tree = draw_input(oracle, entry, data, "contradictions")
    catalog = entries(entry.xsd.parent.parent)
    versions = {r.version for r in catalog} - {entry.version}
    phases = {r.phase for r in catalog} - {
        r.phase for r in catalog if r.namespace == entry.namespace
    }
    for path, options in (
        ("GAEBInfo/Version", versions),
        (f"{entry.family}/DP", phases),
    ):
        field = tree.find(path, namespaces={None: entry.namespace})
        assert field is not None
        original = field.text
        field.text = data.draw(st.sampled_from(sorted(options)))
        bad, _ = check(oracle, entry.xsd, ET.tostring(tree))
        assert bad.diagnostics
        located(bad.diagnostics)
        field.text = original


@given(st.data())
def test_schema(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, fields, _ = draw_input(oracle, source, data, "schema")
    errors = schema(source.xsd).validate(doc)
    assert (not errors) == (fields is not None), errors[:1]
    located(errors)


@given(st.data())
def test_mutations(oracle: Reference, entry: Entry, data: st.DataObject) -> None:
    _, _, tree = draw_input(oracle, entry, data, "mutations")
    node = data.draw(st.sampled_from(list(tree.iterdescendants())))
    parent = node.getparent()
    assert parent is not None
    parent.remove(node)
    check(oracle, entry.xsd, ET.tostring(tree))
    tree.set("unknown" + data.draw(st.uuids()).hex, "")
    assert not check(oracle, entry.xsd, ET.tostring(tree))[1]


@given(st.data())
def test_fuzz(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, _ = draw_input(oracle, source, data, "fuzz")
    fuzz(oracle, source.xsd, doc, data.draw)


@given(st.data())
def test_editing(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, _, _ = valid_input(oracle, source, data, "editing")
    editing(oracle, source.xsd, doc, data.draw)


# The core reads decimals of at most this many characters.
MAX_DECIMAL = 1024


@given(st.data())
def test_decimal_limit(oracle: Reference, source: Source, data: st.DataObject) -> None:
    """K13: a decimal too long to read is reported with its own code, left
    out of the decimals and written unchanged."""
    doc, fields, tree = valid_input(oracle, source, data, "decimal limit")
    if not fields:
        return
    tree = deepcopy(tree)
    index = data.draw(st.integers(0, len(fields) - 1))
    name, lexical = fields[index]
    nodes = [
        n
        for n in tree.iter()
        if isinstance(n.tag, str)
        and ET.QName(n).localname == name
        and (n.text or "").strip(XML_SPACE) == lexical
        and len(n) == 0
    ]
    if not nodes:
        return
    node = data.draw(st.sampled_from(nodes))
    node.text = "1" * (MAX_DECIMAL + 1)
    planted = exact(ET.tostring(tree))
    if planted is None:
        return
    long = gaeb.Document(planted)
    limits = [d for d in long.diagnostics if d.code == "xml.limit"]
    assert len(limits) == 1, long.diagnostics
    assert limits[0].path == paths.path(node)
    assert limits[0].severity == "error"
    assert len(long.decimals) == len(doc.decimals) - 1
    assert all(len(f.lexical) <= MAX_DECIMAL for f in long.decimals)
    assert bytes(long.to_bytes()) == planted
    oracle.record("decimal limit", "refused long decimal")


FOREIGN = "urn:bimrails-gaeb:verification"


@given(st.data())
def test_kept(oracle: Reference, source: Source, data: st.DataObject) -> None:
    """A part that breaks the XSD is warned, written unchanged and not editable.

    K9: it blocks no other edit and can be removed on its own.
    """
    _, _, tree = valid_input(oracle, source, data, "kept")
    tree = deepcopy(tree)
    entries_ = [n for n in edits.numbered(tree) if n.get("ID")] if bill(source) else []
    nodes = entries_ or [n for n in tree.iter() if isinstance(n.tag, str)]
    node = data.draw(st.sampled_from(nodes))
    node.insert(0, ET.Element(ET.QName(FOREIGN, "Foreign")))
    planted = exact(ET.tostring(tree))
    if planted is None:
        return
    if gaeb.Document(planted).diagnostics:
        # The part hides the version or phase: the file is reported as
        # unidentified, so nothing is silent, and nothing else is read.
        oracle.record("kept", "unidentified")
        return
    doc, valid = check(oracle, source.xsd, planted)
    assert not valid
    assert bytes(doc.to_bytes()) == planted
    assert [w.code for w in doc.warnings] == ["xsd.unfit"]
    oracle.record("kept", "written unchanged")
    if not entries_ or edits.ambiguous_request(doc, tree):
        return
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    id = node.get("ID")
    assert id is not None
    part = node.get("RNoPart")
    assert part is not None

    editor = model.editor(schema(source.xsd))
    with pytest.raises(gaeb.GaebError) as refused:
        editor.renumber(id, number=part, index=node.get("RNoIndex"))
    assert refused.value.code == "edit.kept"
    assert bytes(editor.document().to_bytes()) == planted
    oracle.record("kept", "refused edit of kept part")

    parent = node.getparent()
    assert parent is not None
    parent.remove(node)
    repaired = oracle.validate(source.xsd, ET.tostring(tree)) is not None
    try:
        editor.remove(id)
    except gaeb.GaebError as exc:
        # Only a violation the removal itself introduces may refuse it.
        assert exc.code != "edit.kept", exc
        assert FOREIGN not in exc.message, exc
        oracle.record("kept", "removal refused " + exc.code.split(".")[0])
    else:
        result = bytes(editor.document().to_bytes())
        assert FOREIGN.encode() not in result
        assert check(oracle, source.xsd, result)[1] == repaired
        oracle.record("kept", "removed kept part")


@given(st.data())
def test_entries(oracle: Reference, bill: Source, data: st.DataObject) -> None:
    generated = isinstance(bill, Entry)
    if generated:
        doc, fields, tree = draw_input(oracle, bill, data, "entries", empty_bill=True)
        assert fields is not None
    else:
        doc, fields, tree = valid_input(oracle, bill, data, "entries")

    def validate(raw: bytes) -> ET._Element:
        assert check(oracle, bill.xsd, raw)[1]
        return ET.fromstring(raw)

    model = doc.model()
    assert isinstance(model, gaeb.Award)
    if isinstance(bill, Entry):
        xsd = schema_inputs(bill.xsd)[0]
        outcomes = edits.append_entries(
            model, tree, data.draw, schema(bill.xsd), validate, xsd
        )
    else:
        outcomes = edits.entries(model, tree, data.draw, schema(bill.xsd), validate)
    for outcome in outcomes:
        oracle.record("entries", outcome)


@pytest.fixture(scope="module")
def requests(root: Path) -> prices.Requests:
    return {
        prices.identity(row.tree): (gaeb.Document(row.path.read_bytes()), row.tree)
        for row in published(root / "files")
        if row.phase == "83"
    }


@given(st.data())
def test_prices(
    oracle: Reference, priced: Original, requests: prices.Requests, data: st.DataObject
) -> None:
    doc, fields, _ = draw_input(oracle, priced, data, "prices")
    masked, ok = check(oracle, priced.xsd, prices.masked(priced.tree, data.draw))
    assert ok == (fields is not None)
    for name, count in prices.verify(doc, masked, priced.tree, requests).items():
        oracle.outcomes["prices", f"compared {name}"] += count


@given(st.data())
def test_model(oracle: Reference, source: Source, data: st.DataObject) -> None:
    doc, fields, tree = draw_input(oracle, source, data, "model")
    if edits.ambiguous_request(doc, tree):
        oracle.record("model", "rejected ambiguous request")
        return
    try:
        model = doc.model()
    except gaeb.GaebError:
        # A schema-invalid value may leave no model, e.g. a decimal behind a
        # no-break space (`gaeb.decimal`). Valid inputs must have one.
        if fields is not None:
            raise
        oracle.record("model", "rejected invalid value")
        return
    family = source.family
    assert type(model).__name__ == family
    if isinstance(model, gaeb.Award):
        assert model.name == written(tree.find("{*}Award/{*}BoQ/{*}BoQInfo/{*}Name"))
    if fields is None:
        # Declared values are only compared for schema-valid inputs.
        return
    oracle.record("model", "compared lines")
    if isinstance(model, gaeb.ElementalCosting):
        try:
            approaches = model.cost_approaches()
        except gaeb.GaebError as error:
            # The XSD does not resolve units or references (test_costing does).
            assert error.code
            return
        for approach in approaches:
            for value in (
                approach.quantity,
                approach.performance,
                approach.value,
                approach.unit_cost,
            ):
                assert value is None or isinstance(value, Decimal)
        return
    model_lines(tree, model.lines, family)


def model_lines(tree: ET._Element, lines: Sequence[gaeb.Line], family: str) -> None:
    nodes = {n.get("ID"): n for n in tree.iter("*") if n.get("ID")}
    for line in lines:
        assert line.source
        if not line.id:
            continue
        row = nodes[line.id]
        assert line.source == paths.path(row)
        assert row.get("RNoPart") == line.item
        assert row.get("RNoIndex") == line.index
        quantity = {"QtyDeterm": "{*}QtyDeterm/{*}Qty", "Invoice": "{*}BillQty"}.get(
            family, "{*}Qty"
        )
        for value, path in (
            (line.quantity, quantity),
            (line.unit_price, "{*}UP"),
            (line.total, "{*}IT"),
        ):
            text = row.findtext(path)
            if text is not None:
                assert isinstance(value, Decimal)
                assert value.as_tuple() == Decimal(text).as_tuple(), (
                    line.id,
                    path,
                    ET.tostring(row),
                )


@pytest.mark.skipif(not hasattr(os, "fork"), reason="needs os.fork")
def test_fork(root: Path) -> None:
    validator = schema(entries(root / "files")[0].xsd)
    doc = gaeb.Document(b"<GAEB/>")
    validator.validate(doc)
    read, write = os.pipe()
    with warnings.catch_warnings():
        # Forking with threads is the situation under test.
        warnings.simplefilter("ignore", DeprecationWarning)
        pid = os.fork()
    if pid == 0:
        try:
            validator.validate(doc)
            outcome = "validated"
        except gaeb.GaebError as exc:
            outcome = exc.code
        os.write(write, outcome.encode())
        os._exit(0)
    os.close(write)
    try:
        ready, _, _ = select.select([read], [], [], 60)
        if not ready:
            os.kill(pid, signal.SIGKILL)
        answer = os.read(read, 100).decode() if ready else "no answer"
    finally:
        os.close(read)
        os.waitpid(pid, 0)
    # The worker thread does not survive fork; waiting on it would hang.
    assert answer == "xsd.forked"
