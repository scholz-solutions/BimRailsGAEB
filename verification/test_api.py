"""Public integration properties independent of the GAEB download."""

import bimrails_gaeb as gaeb
from hypothesis import given, settings
from hypothesis import strategies as st


@given(st.binary())
@settings(deadline=None, max_examples=100)
def test_retention(raw):
    assert gaeb.Document(raw).to_bytes() == raw
