"""Deliberate XSD violations agree with System.Xml in verdict and location."""

from collections import Counter
from collections.abc import Iterator
from copy import deepcopy

import pytest
import test_profiles
from check import Reference, check, schema
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from paths import path
from profiles import Entry
from test_profiles import schema_inputs, valid_input
from violations import plan

# Shared fixtures and parametrization of the profile properties.
oracle = test_profiles.oracle
root = test_profiles.root
pytest_generate_tests = test_profiles.pytest_generate_tests

offered: Counter[str] = Counter()
confirmed: Counter[str] = Counter()


@pytest.fixture(scope="module", autouse=True)
def every_kind() -> Iterator[None]:
    yield
    # Every kind of violation the drawn inputs offered was confirmed invalid.
    missing = sorted(set(offered) - set(confirmed))
    if missing:
        pytest.fail(f"violations never confirmed by System.Xml: {missing}")


@given(st.data())
def test_violations(oracle: Reference, entry: Entry, data: st.DataObject) -> None:
    _, _, tree = valid_input(oracle, entry, data, "violations")
    model, _ = schema_inputs(entry.xsd)
    kinds = plan(model, tree)
    kind = data.draw(st.sampled_from(sorted(kinds)))
    violation = data.draw(st.sampled_from(kinds[kind]))
    changed = deepcopy(tree)
    places = violation.change(changed)
    raw = ET.tostring(changed)
    offered[kind] += 1
    # check() asserts that the library's verdict matches System.Xml.
    bad, valid = check(oracle, entry.xsd, raw)
    if valid:
        # The constraint is relaxed elsewhere, e.g. by another choice arm.
        oracle.record("violations", f"no violation: {kind}")
        return
    confirmed[kind] += 1
    oracle.record("violations", f"rejected {kind}")
    elements = list(ET.fromstring(raw).iter("*"))
    expected = {path(elements[i]) for i in places}
    found = {e.path for e in schema(entry.xsd).validate(bad)}
    assert expected & found, (kind, expected, sorted(found, key=str)[:5], raw)
