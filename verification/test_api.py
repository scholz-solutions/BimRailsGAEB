"""Public integration properties independent of the GAEB download."""

import io
import pickle
from decimal import Decimal
from typing import Any, Literal
from xml.etree import ElementTree

import bimrails_gaeb as gaeb
import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

# The core rejects decimals longer than this in plain notation.
MAX_LENGTH = 1024

finite = st.decimals(allow_nan=False, allow_infinity=False)
bounded = finite.filter(lambda d: len(format(d, "f")) <= MAX_LENGTH)
texts = st.text()
bidders = st.builds(gaeb.Bidder, texts, texts, texts, texts)


def canonical(raw: bytes) -> bytes | None:
    """Canonical XML 2.0 by the standard library; None if it reads no XML."""
    try:
        text = ElementTree.canonicalize(from_file=io.BytesIO(raw), strip_text=True)
    except (ElementTree.ParseError, ValueError, LookupError):
        return None
    return text.encode()


# Random bytes are almost never XML: mix in documents the parser accepts.
names = st.sampled_from(["a", "b", "GAEB"])
documents = st.builds(
    lambda name, attribute, text: (
        f'<?xml version="1.0"?><{name} y="{attribute}" x="1"><!-- c -->{text}<e/></{name}>'
    ).encode(),
    names,
    st.text("abc 1", max_size=4),
    st.text("abc \n", max_size=6),
)


@given(st.binary() | documents)
@settings(deadline=None, max_examples=200)
def test_output(raw: bytes) -> None:
    """K1, K13: every output is Canonical XML 2.0, and input that is not
    well-formed XML is refused with the parser's position, never written."""
    doc = gaeb.Document(raw)
    assert doc.as_bytes() == raw
    try:
        saved = doc.to_bytes()
    except gaeb.GaebError as refused:
        # Exactly one diagnostic, marked as no GAEB error, and nothing else.
        assert [d.code for d in doc.diagnostics] == [refused.code]
        assert refused.code in ("xml.syntax", "xml.encoding", "xml.depth")
        if refused.code == "xml.syntax":
            assert "not a GAEB error" in refused.message
            assert refused.line is not None
            assert refused.line >= 1
        return
    expected = canonical(raw)
    # The standard library also reads encodings the library refuses, never
    # the reverse: what the library writes, the standard library can read.
    assert expected is not None
    assert canonical(saved) == saved
    if all(c not in raw for c in (b"\xc2\xa0", b"\xe2\x80", b"\xe3\x80\x80")):
        assert saved == expected


@given(st.binary() | documents)
def test_buffers(raw: bytes) -> None:
    doc = gaeb.Document(raw)
    for other in (bytearray(raw), memoryview(raw)):
        assert gaeb.Document(other).as_bytes() == raw
        assert gaeb.Document(other).diagnostics == doc.diagnostics


@given(st.binary())
def test_cached_attributes(raw: bytes) -> None:
    doc = gaeb.Document(raw)
    assert doc.diagnostics is doc.diagnostics


decimals = st.none() | bounded
names_ = st.lists(texts, max_size=3)
optional = st.none() | texts
offers = st.builds(
    gaeb.Offer,
    not_offered=st.booleans(),
    quantity=decimals,
    unit_price=decimals,
    markup_percent=decimals,
    contribution=decimals,
)
takeoffs = st.builds(
    gaeb.Takeoff,
    row=texts,
    address=texts,
    explanation=texts,
    image=optional,
    value=decimals,
)
# Every class of the package that is a value: built from its fields alone.
values = st.one_of(
    bidders,
    st.builds(
        gaeb.SubBid, price=decimals, quantity=decimals, components=st.lists(decimals)
    ),
    st.builds(
        gaeb.OrderPrice, net_price=decimals, price_basis=decimals, offer_price=decimals
    ),
    offers,
    st.builds(
        gaeb.BidStatistics,
        count=st.integers(0, 2**32),
        minimum=bounded,
        maximum=bounded,
        mean=bounded,
    ),
    st.builds(
        gaeb.BidRow,
        categories=names_,
        item=texts,
        index=optional,
        offers=st.lists(offers, max_size=3),
    ),
    st.builds(
        gaeb.CostApproach,
        item_id=texts,
        key=texts,
        unit=texts,
        quantity=decimals,
        performance=decimals,
        value=decimals,
        unit_cost=decimals,
    ),
    st.builds(
        gaeb.Reconciliation,
        categories=names_,
        item=texts,
        index=optional,
        left=decimals,
        right=decimals,
        difference=decimals,
    ),
    takeoffs,
    st.builds(
        gaeb.Measurement,
        id=texts,
        categories=names_,
        item=texts,
        index=optional,
        rows=st.lists(takeoffs, max_size=3),
        total=decimals,
        stated=decimals,
        estimated=st.booleans(),
    ),
    st.builds(gaeb.BillTotal, id=texts, net=decimals, gross=decimals),
    st.builds(gaeb.Loss, path=texts, reason=texts, oz=optional),
    st.builds(gaeb.Difference, path=texts, before=optional, after=optional),
    st.builds(
        gaeb.Line,
        id=optional,
        categories=names_,
        item=optional,
        index=optional,
        source=optional,
        quantity=decimals,
        unit_price=decimals,
        total=decimals,
    ),
    st.builds(
        gaeb.LineAmounts,
        before_discount=bounded,
        discount=bounded,
        after_discount=bounded,
    ),
    st.builds(
        gaeb.Field,
        name=texts,
        offset=st.integers(0, 2**32),
        lexical=bounded.map(lambda d: format(d, "f")),
    ),
    st.builds(
        gaeb.CallOffLine,
        texts,
        id=optional,
        quantity=decimals,
        material=decimals,
        references=st.none() | names_,
    ),
    st.builds(
        gaeb.Indicator,
        decimals,
        unit=optional,
        conversion_factor=decimals,
        stages=st.none() | st.dictionaries(texts, bounded, max_size=3),
        source=optional,
        comment=optional,
    ),
)
SEQUENCES = ("categories", "offers", "rows", "references", "components")


@given(values)
def test_values(value: object) -> None:
    """A value equals its pickle and its repr, hashes alike and never changes."""
    copy = pickle.loads(pickle.dumps(value))
    assert copy == value
    assert hash(copy) == hash(value)
    namespace = {**vars(gaeb), "Decimal": Decimal}
    again = eval(repr(value), namespace)
    assert again == value
    assert hash(again) == hash(value)
    assert type(again) is type(value)
    for name in SEQUENCES:
        if hasattr(value, name):
            sequence = getattr(value, name)
            assert isinstance(sequence, tuple)
            assert getattr(value, name) is sequence
    with pytest.raises(AttributeError):
        setattr(value, "undeclared", 1)  # noqa: B010


def test_rule_values() -> None:
    rules = gaeb.business_rules()
    assert rules
    namespace = {"BusinessRule": gaeb.BusinessRule}
    for rule in rules:
        assert pickle.loads(pickle.dumps(rule)) == rule
        assert eval(repr(rule), namespace) == rule
        assert hash(rule) == hash(eval(repr(rule), namespace))
        assert rule.versions is rule.versions
        assert rule.severity in ("error", "hint")


severities: st.SearchStrategy[Literal["error", "hint"]] = st.sampled_from(
    ["error", "hint"]
)


@given(texts, texts, severities, st.none() | texts)
def test_diagnostic_values(
    code: str, message: str, severity: Literal["error", "hint"], path: str | None
) -> None:
    value = gaeb.Diagnostic(code=code, message=message, severity=severity, path=path)
    assert pickle.loads(pickle.dumps(value)) == value
    assert eval(repr(value), {"Diagnostic": gaeb.Diagnostic}) == value
    assert value.severity == severity


def test_severity_argument() -> None:
    fatal: Any = "fatal"
    with pytest.raises(ValueError, match="severity"):
        gaeb.Diagnostic(code="x", message="y", severity=fatal)


@given(bounded)
def test_decimal_input(value: Decimal) -> None:
    price = gaeb.SubBid(value).price
    assert price is not None
    # Python's own plain notation is the expected spelling.
    assert price.as_tuple() == Decimal(format(value, "f")).as_tuple()


@pytest.mark.parametrize("value", [Decimal("1E+1000000000"), Decimal("NaN")])
def test_decimal_limits(value: Decimal) -> None:
    with pytest.raises(ValueError, match="price"):
        gaeb.SubBid(value)


def test_missing_schema() -> None:
    with pytest.raises(FileNotFoundError):
        gaeb.Schema("/nonexistent.xsd")


def nested(depth: int) -> bytes:
    return b"<a>" * depth + b"</a>" * depth


# K13: the documented nesting limit, reported with its own code before the
# parser builds a tree, so a million levels cost no more than a scan.
@pytest.mark.parametrize(
    ("depth", "refused"), [(256, False), (257, True), (1_000_000, True)]
)
def test_nesting_limit(depth: int, refused: bool) -> None:  # noqa: FBT001
    doc = gaeb.Document(nested(depth))
    codes = [d.code for d in doc.diagnostics]
    assert ("xml.depth" in codes) == refused
    if refused:
        assert codes == ["xml.depth"]
        (found,) = doc.diagnostics
        assert (found.line, found.column) == (1, 256 * 3 + 1)
        assert found.severity == "error"
        with pytest.raises(gaeb.GaebError, match="nesting"):
            doc.to_bytes()


# K13: not well-formed XML gives exactly one diagnostic, marked as no GAEB
# error, with the parser's line and column; nothing else runs.
@pytest.mark.parametrize(
    "raw",
    [
        b"<GAEB>\n  <a></GAEB>",
        b"<GAEB>\n\n<a>&undefined;</a></GAEB>",
        b"<GAEB><a b=1/></GAEB>",
        b"<GAEB>",
        b"",
    ],
)
def test_not_well_formed(raw: bytes) -> None:
    # The line comes from an independent parser, expat. Parsers name
    # different columns for the same error, so the column is only checked
    # to be a position.
    with pytest.raises(ElementTree.ParseError) as expat:
        ElementTree.fromstring(raw)
    doc = gaeb.Document(raw)
    (found,) = doc.diagnostics
    assert found.code == "xml.syntax"
    assert "not a GAEB error" in found.message
    assert found.path is None
    assert found.line == expat.value.position[0]
    assert found.column is not None
    assert found.column >= 1
    assert not doc.warnings
    assert not doc.decimals
    for operation in (doc.model, doc.to_bytes, doc.check_rules):
        with pytest.raises(gaeb.GaebError) as refused:
            operation()
        assert refused.value.code == "xml.syntax"


# K13: a DTD is refused, so no entity is ever expanded or fetched.
def test_dtd_is_refused() -> None:
    raw = b'<!DOCTYPE GAEB [<!ENTITY x "y">]><GAEB>&x;</GAEB>'
    doc = gaeb.Document(raw)
    assert [d.code for d in doc.diagnostics] == ["xml.syntax"]
    with pytest.raises(gaeb.GaebError):
        doc.to_bytes()
