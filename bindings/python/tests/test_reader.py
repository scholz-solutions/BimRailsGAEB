from decimal import Decimal
from pathlib import Path

import pytest
from bimrails_gaeb import Document, Schema
from hypothesis import given, settings
from hypothesis import strategies as st

HEADER = b"""<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3">
<GAEBInfo><Version>3.3</Version></GAEBInfo><Award><DP>83</DP>"""
END = b"</Award></GAEB>"


@given(st.binary(max_size=2048))
@settings(max_examples=500, deadline=None)
def test_preserve_arbitrary_input(data: bytes):
    assert Document(data).to_bytes() == data


@given(st.integers(-(10**12), 10**12), st.integers(0, 999))
def test_exact_quantity_and_lifetime(whole: int, fraction: int):
    lexical = f"{whole:+018d}.{fraction:03d}00"
    data = HEADER + f"<Qty>{lexical}</Qty>".encode() + END
    (field,) = Document(data).decimals
    assert field.value.as_tuple() == Decimal(lexical).as_tuple()
    assert field.lexical == lexical
    assert field.offset == len(HEADER)


def test_errors_are_located_and_identity_access_raises():
    doc = Document(HEADER.replace(b">83<", b">84<") + END)
    assert doc.diagnostics[0].line == 2
    with pytest.raises(ValueError, match="gaeb.phase"):
        _ = doc.phase


def test_schema_missing(tmp_path: Path):
    with pytest.raises(ValueError, match="."):
        Schema(tmp_path / "missing.xsd")
