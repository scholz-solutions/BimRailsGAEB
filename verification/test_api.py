"""Public integration properties independent of the GAEB download."""

import pickle
from decimal import Decimal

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
sub_bids = st.builds(gaeb.SubBid, price=st.none() | bounded)


@given(st.binary())
@settings(deadline=None, max_examples=100)
def test_retention(raw: bytes) -> None:
    saved = gaeb.Document(raw).to_bytes()
    # The core serializes its own buffer. Returning the caller's object would
    # make the comparison below hold without consulting the Rust core. CPython
    # shares the empty and single-byte objects, so identity only says something
    # for longer inputs.
    assert len(raw) < 2 or saved is not raw
    assert saved == raw


@given(st.binary())
def test_buffers(raw: bytes) -> None:
    assert gaeb.Document(bytearray(raw)).to_bytes() == raw
    assert gaeb.Document(memoryview(raw)).to_bytes() == raw


@given(st.binary())
def test_cached_attributes(raw: bytes) -> None:
    doc = gaeb.Document(raw)
    assert doc.diagnostics is doc.diagnostics


@given(bidders | sub_bids)
def test_values(value: gaeb.Bidder | gaeb.SubBid) -> None:
    assert pickle.loads(pickle.dumps(value)) == value
    namespace = {"Bidder": gaeb.Bidder, "SubBid": gaeb.SubBid, "Decimal": Decimal}
    assert eval(repr(value), namespace) == value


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


@given(texts, texts, st.sampled_from(["error", "hint"]), st.none() | texts)
def test_diagnostic_values(
    code: str, message: str, severity: str, path: str | None
) -> None:
    value = gaeb.Diagnostic(code=code, message=message, severity=severity, path=path)
    assert pickle.loads(pickle.dumps(value)) == value
    assert eval(repr(value), {"Diagnostic": gaeb.Diagnostic}) == value
    assert value.severity == severity


def test_severity_argument() -> None:
    with pytest.raises(ValueError, match="severity"):
        gaeb.Diagnostic(code="x", message="y", severity="fatal")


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
