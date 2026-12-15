"""K2: contradicting namespace, GAEBInfo/Version and DP name the field at fault."""

from copy import deepcopy

import bimrails_gaeb as gaeb
import pytest
import test_profiles
from check import Reference, Source, check, located
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import entries
from test_profiles import draw_input
from violations import offsets

# Shared fixtures and parametrization of the profile properties.
oracle = test_profiles.oracle
root = test_profiles.root
pytest_generate_tests = test_profiles.pytest_generate_tests

# Identity findings. VersDate (gaeb.edition) may disagree in addition once
# the namespace names another version.
IDENTITY = {"gaeb.namespace", "gaeb.version", "gaeb.phase", "gaeb.edition"}
UNKNOWN = "urn:example:not-a-gaeb-namespace"
# Which pair of the three fields stays consistent; the third contradicts it.
CASES = [
    "namespace and DP agree, Version differs",
    "namespace and Version agree, DP differs",
    "Version and DP agree, namespace differs",
    "unknown namespace",
]


def expected(source: Source, namespace: str, version: str, phase: str) -> set[str]:
    """Derive the identity errors from the namespaces the official XSDs declare."""
    catalog = entries(source.xsd.parent.parent)
    rows = [r for r in catalog if r.namespace == namespace]
    if not rows:
        return {"gaeb.namespace"}
    codes = set()
    if version != rows[0].version:
        codes.add("gaeb.version")
    if (source.family, phase) not in {(r.family, r.phase) for r in rows}:
        codes.add("gaeb.phase")
    return codes


def contradiction(
    source: Source, case: str, draw: st.DataObject
) -> tuple[str, str, str] | None:
    """Return a namespace, Version and DP that contradict as `case` says."""
    catalog = entries(source.xsd.parent.parent)
    own = next(r.namespace for r in catalog if r.xsd == source.xsd)
    family = [r for r in catalog if r.family == source.family]
    if case == CASES[0]:
        options = sorted({r.version for r in catalog} - {source.version})
        return own, draw.draw(st.sampled_from(options)), source.phase
    if case == CASES[1]:
        phases = {r.phase for r in family} - {
            r.phase for r in family if r.namespace == own
        }
        if not phases:
            return None
        return own, source.version, draw.draw(st.sampled_from(sorted(phases)))
    if case == CASES[2]:
        namespaces = {r.namespace for r in catalog} - {own}
        return (
            draw.draw(st.sampled_from(sorted(namespaces))),
            source.version,
            source.phase,
        )
    return UNKNOWN, source.version, source.phase


@given(st.data())
def test_identity(oracle: Reference, source: Source, data: st.DataObject) -> None:
    _, _, original = draw_input(oracle, source, data, "identity")
    for case in CASES:
        contradict(oracle, source, original, case, data)


def contradict(
    reference: Reference,
    source: Source,
    original: ET._Element,
    case: str,
    data: st.DataObject,
) -> None:
    fields = contradiction(source, case, data)
    if fields is None:
        reference.record("identity", f"no other phase: {case}")
        return
    namespace, version, phase = fields
    tree = deepcopy(original)
    own = str(ET.QName(tree).namespace)
    header = tree.find("{*}GAEBInfo/{*}Version")
    dp = tree.find(f"{{*}}{source.family}/{{*}}DP")
    assert header is not None
    assert dp is not None
    header.text, dp.text = version, phase
    raw = ET.tostring(tree)
    for quote in b'"', b"'":
        raw = raw.replace(
            quote + own.encode() + quote, quote + namespace.encode() + quote
        )
    wanted = expected(source, namespace, version, phase)
    assert wanted, case
    doc, _ = check(reference, source.xsd, raw)
    codes = {d.code for d in doc.diagnostics}
    assert wanted <= codes <= IDENTITY, (case, wanted, doc.diagnostics)
    # Without a consistent identity the document has no version or phase.
    for name in ("version", "phase", "family"):
        with pytest.raises(gaeb.GaebError) as error:
            getattr(doc, name)
        assert error.value.code in wanted, error.value
    located(doc.diagnostics)
    places(raw, doc, source.family)
    for code in wanted:
        reference.record("identity", f"reported {code}: {case}")


def places(raw: bytes, doc: gaeb.Document, family: str) -> None:
    """Each identity error names the start tag of the contradicting field's owner."""
    starts = offsets(raw)
    tree = ET.fromstring(raw)
    order = {n: i for i, n in enumerate(tree.iter("*"))}
    owner = {
        "gaeb.namespace": tree,
        "gaeb.version": tree.find("{*}GAEBInfo"),
        "gaeb.phase": tree.find(f"{{*}}{family}"),
    }
    for d in doc.diagnostics:
        node = owner.get(d.code)
        if node is not None:
            assert (d.line, d.column) == starts[order[node]], d
