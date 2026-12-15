"""K13: only the file's own content is read, and no input makes the library panic."""

import socket
import time
from collections.abc import Iterator
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
import test_profiles
from check import Reference, Source, check, schema
from hypothesis import given
from hypothesis import strategies as st
from isolation import Hostile, Listener, hostile, listener, operations
from test_profiles import draw_input

# Shared fixtures and parametrization of the profile properties.
oracle = test_profiles.oracle
root = test_profiles.root
pytest_generate_tests = test_profiles.pytest_generate_tests

MARKER = "K13-local-file-content"


@pytest.fixture(scope="module")
def secret(tmp_path_factory: pytest.TempPathFactory) -> Path:
    path = tmp_path_factory.mktemp("isolation") / "secret.txt"
    path.write_text(MARKER, encoding="utf-8")
    return path


@pytest.fixture(scope="module")
def endpoint() -> Iterator[Listener]:
    with listener() as local:
        # The probe itself must notice a connection, or zero proves nothing.
        socket.create_connection(("127.0.0.1", local.port)).close()
        deadline = time.monotonic() + 5
        while not local.connections and time.monotonic() < deadline:
            time.sleep(0.01)
        assert local.connections == 1
        local.connections = 0
        yield local


def unresolved(case: Hostile, outputs: list[str | bytes]) -> None:
    for output in outputs:
        text = output if isinstance(output, str) else output.decode("utf-8", "replace")
        assert MARKER not in text, case.name
        # Four levels of ten references would expand to 1000 "lol".
        assert "lol" * 11 not in text, case.name


@given(data=st.data())
def test_isolation(
    oracle: Reference,
    source: Source,
    data: st.DataObject,
    endpoint: Listener,
    secret: Path,
) -> None:
    _, _, tree = draw_input(oracle, source, data, "isolation")
    validator = schema(source.xsd)
    for case in hostile(tree, endpoint, secret):
        doc = gaeb.Document(case.raw)
        outputs = operations(doc, validator, data.draw)
        assert endpoint.connections == 0, case.name
        unresolved(case, outputs)
        if case.dtd:
            # The DTD is refused, so nothing it declares can take effect.
            assert doc.diagnostics, case.name
        # System.Xml prohibits DTDs and resolves nothing either; verdicts agree.
        check(oracle, source.xsd, case.raw)
        oracle.record("isolation", f"unresolved {case.name}")


@given(st.data())
def test_fuzz_operations(
    oracle: Reference, source: Source, data: st.DataObject
) -> None:
    doc, _, _ = draw_input(oracle, source, data, "fuzz operations")
    raw = doc.to_bytes()
    start = data.draw(st.integers(0, len(raw)))
    end = data.draw(st.integers(start, min(len(raw), start + 64)))
    noise = data.draw(st.binary(max_size=64))
    changed = raw[:start] + noise + raw[end:]
    operations(gaeb.Document(changed), schema(source.xsd), data.draw)
    check(oracle, source.xsd, changed)
    oracle.record("fuzz operations", "ran every operation")
