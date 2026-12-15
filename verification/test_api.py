"""Public integration properties independent of the GAEB download."""

import bimrails_gaeb as gaeb
from hypothesis import given, settings
from hypothesis import strategies as st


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
