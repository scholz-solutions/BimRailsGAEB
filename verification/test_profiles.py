"""One pytest case per property and official XSD profile or publisher file."""

from decimal import Decimal
from functools import cache, lru_cache

import bimrails_gaeb as gaeb
import branches
import edits
import prices
import pytest
import xmlschema
from check import (
    check,
    decimals,
    editing,
    fuzz,
    identity,
    located,
    profile,
    reference,
    render,
    round_trip,
    rules,
    schema,
)
from foreign import foreign
from generate import collect, plans, values
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import entries


@cache
def published(files):
    inputs = list(foreign(files))
    if not inputs or not entries(files):
        raise pytest.UsageError("Missing GAEB inputs. Run just verify.")
    collect(row[-1] for row in inputs)
    return inputs


def pytest_generate_tests(metafunc):
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    inputs = published(files)
    generated = [
        pytest.param(r, id=f"{r[0].parent.name}-{r[0].stem}-X{r[2]}")
        for r in entries(files)
    ]
    originals = [
        pytest.param(r, id=f"{r[1].parent.name}-{r[2]}-{r[1].name}") for r in inputs
    ]
    if "entry" in metafunc.fixturenames:
        metafunc.parametrize("entry", generated, scope="module")
    elif "bill" in metafunc.fixturenames:
        cases = generated + originals
        rows = (*entries(files), *inputs)
        metafunc.parametrize(
            "bill",
            [
                param
                for param, row in zip(cases, rows, strict=True)
                if row[4] == "Award"
                and (phase := row[3] if len(row) == 6 else row[2]).isdigit()
                and phase != "84"
            ],
            scope="module",
        )
    elif "priced" in metafunc.fixturenames:
        metafunc.parametrize(
            "priced",
            [
                p
                for p, r in zip(originals, inputs, strict=True)
                if r[-1].find(".//{*}IT") is not None
            ],
        )
    else:
        metafunc.parametrize("source", generated + originals, scope="module")


@pytest.fixture(scope="session")
def root(pytestconfig):
    return pytestconfig.getoption("gaeb_data").resolve()


@pytest.fixture(scope="session")
def oracle(root):
    with reference(root) as validator:
        yield validator


@pytest.fixture(scope="module")
def report(root):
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
def schema_inputs(xsd):
    values.cache_clear()
    model = xmlschema.XMLSchema10(xsd, validation="lax", allow="local")
    return model, list(plans(model, model.elements["GAEB"]))


def draw_input(oracle, source, data, *, empty_bill=False):
    if len(source) == 6:
        x, path, _, _, _, original = source
        tree = original.getroot()
        raw = path.read_bytes()
    else:
        x = source[0]
        model, samples = schema_inputs(x)

        @cache
        def pick(xs):
            if isinstance(xs, st.SearchStrategy):
                return data.draw(xs)
            return data.draw(st.sampled_from(xs)) if len(xs) > 1 else xs[0]

        root = model.elements["GAEB"]
        if empty_bill:
            path = next(
                p for p in branches.paths(root) if p[-1].local_name == "BoQBkdn"
            )
            tree = render(source, root, (branches.plans([path])[0], {}), pick)
            edits.numbering(tree, data.draw)
        else:
            tree = render(source, root, data.draw(st.sampled_from(samples)), pick)
        raw = ET.tostring(tree)
    return gaeb.Document(raw), oracle.validate(x, raw), tree


def test_coverage(oracle, root, entry, report):
    model, samples = schema_inputs(entry[0])
    result = profile(oracle, root / "types", model, entry, samples)
    print(*result, sep="\t", file=report, flush=True)


@given(st.data())
def test_round_trip(oracle, source, data):
    doc, _, tree = draw_input(oracle, source, data)
    if len(source) == 6:
        assert doc.to_bytes() == source[1].read_bytes()
    parser = ET.XMLParser(no_network=True, resolve_entities=False)
    saved = ET.fromstring(doc.to_bytes(), parser)
    assert ET.canonicalize(tree.getroottree()) == ET.canonicalize(saved.getroottree())


@given(st.data())
def test_detection(oracle, source, data):
    doc, _, _ = draw_input(oracle, source, data)
    assert not doc.diagnostics
    identity(doc, source[2:5] if len(source) == 6 else (*source[1:3], source[4]))


@given(st.data())
def test_rules(oracle, source, data):
    rules(draw_input(oracle, source, data)[0])


@given(st.data())
def test_difference(oracle, source, data):
    doc, _, _ = draw_input(oracle, source, data)
    assert not doc.differences(doc)


@given(st.data())
def test_decimals(oracle, source, data):
    doc, fields, _ = draw_input(oracle, source, data)
    decimals(doc, fields)


@given(st.data())
def test_contradictions(oracle, entry, data):
    x, v, _, ns, family = entry
    _, _, tree = draw_input(oracle, entry, data)
    catalog = entries(x.parent.parent)
    versions = {r[1] for r in catalog} - {v}
    phases = {r[2] for r in catalog} - {r[2] for r in catalog if r[3] == ns}
    for path, options in (("GAEBInfo/Version", versions), (f"{family}/DP", phases)):
        field = tree.find(path, namespaces={None: ns})
        original = field.text
        field.text = data.draw(st.sampled_from(sorted(options)))
        bad, _ = check(oracle, x, ET.tostring(tree))
        assert bad.diagnostics
        located(bad.diagnostics)
        field.text = original


@given(st.data())
def test_schema(oracle, source, data):
    doc, fields, _ = draw_input(oracle, source, data)
    errors = schema(source[0]).validate(doc)
    assert (not errors) == (fields is not None), errors[:1]
    located(errors)


@given(st.data())
def test_mutations(oracle, entry, data):
    _, _, tree = draw_input(oracle, entry, data)
    node = data.draw(st.sampled_from(list(tree.iterdescendants())))
    node.getparent().remove(node)
    check(oracle, entry[0], ET.tostring(tree))
    tree.set("unknown" + data.draw(st.uuids()).hex, "")
    assert not check(oracle, entry[0], ET.tostring(tree))[1]


@given(st.data())
def test_fuzz(oracle, source, data):
    doc, _, _ = draw_input(oracle, source, data)
    fuzz(oracle, source[0], doc, data.draw)


@given(st.data())
def test_editing(oracle, source, data):
    doc, fields, _ = draw_input(oracle, source, data)
    if fields is not None:
        editing(oracle, source[0], doc, data)


@given(st.data())
def test_entries(oracle, bill, data):
    generated = len(bill) == 5
    doc, fields, tree = draw_input(oracle, bill, data, empty_bill=generated)
    if generated:
        assert fields is not None
    if fields is None:
        return

    def validate(raw):
        assert check(oracle, bill[0], raw)[1]
        return ET.fromstring(raw)

    args = doc.model(), tree, data.draw, schema(bill[0]), validate
    if generated:
        edits.append_entries(*args, schema_inputs(bill[0])[0])
    else:
        edits.entries(*args)


@given(st.data())
def test_conversion(oracle, source, data):
    doc, fields, tree = draw_input(oracle, source, data)
    x = source[0]
    versions = sorted({r[1] for r in entries(x.parent.parent)} - {doc.version})
    if len(source) == 6:
        for version in versions:
            round_trip(oracle, x, doc, tree.getroottree(), version)
    elif fields is not None:
        round_trip(oracle, x, doc, tree, data.draw(st.sampled_from(versions)))


@pytest.fixture(scope="module")
def requests(root):
    return {
        prices.identity(t): (gaeb.Document(p.read_bytes()), t)
        for _, p, _, phase, _, t in published(root / "files")
        if phase == "83"
    }


@given(st.data())
def test_prices(oracle, priced, requests, data):
    doc, fields, _ = draw_input(oracle, priced, data)
    x, _, _, _, _, tree = priced
    masked, ok = check(oracle, x, prices.masked(tree, data.draw))
    assert ok == (fields is not None)
    prices.verify(doc, masked, tree, requests)


@given(st.data())
def test_model(oracle, source, data):
    doc, fields, tree = draw_input(oracle, source, data)
    model = doc.model()
    family = source[4]
    assert type(model).__name__ == family
    if isinstance(model, gaeb.Award):
        assert model.name == tree.findtext("{*}Award/{*}BoQ/{*}BoQInfo/{*}Name")
    if fields is None:
        return
    if isinstance(model, gaeb.ElementalCosting):
        for approach in model.approaches:
            for value in (
                approach.quantity,
                approach.performance,
                approach.value,
                approach.unit_cost,
            ):
                assert value is None or isinstance(value, Decimal)
        return
    model_lines(tree, model.lines, family)


def model_lines(tree, lines, family):
    nodes = {n.get("ID"): n for n in tree.iter("*") if n.get("ID")}
    for line in lines:
        assert line.source and min(line.source) > 0
        if not line.id:
            continue
        row = nodes[line.id]
        assert row.get("RNoPart") == line.item and row.get("RNoIndex") == line.index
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
                assert value.as_tuple() == Decimal(text).as_tuple()
