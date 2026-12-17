"""Other Python threads keep running while a document operation runs."""

import contextlib
import sys
import threading
import time
from collections import Counter
from collections.abc import Callable, Iterator
from copy import deepcopy
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
import test_profiles
from check import schema
from foreign import Original, select
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET

# An operation shorter than this may end before another thread is scheduled.
SHORTEST = 0.001

TARGET = 4_000_000
# How much larger the document for the quickest operation is.
LARGER = 8
REPEATS = 20

progressed: Counter[str] = Counter()


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "large" not in metafunc.fixturenames:
        test_profiles.pytest_generate_tests(metafunc)
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    inputs = test_profiles.published(files)
    largest = {}
    for row in sorted(inputs, key=lambda r: r.path.stat().st_size):
        # A request (X83) can be derived into a bid (X84).
        if row.phase == "83" and row.tree.find(".//{*}Itemlist") is not None:
            largest[row.version] = row
    if "3.4" not in largest and "3.3" in largest:
        largest["3.4"] = converted(files, largest["3.3"])
    metafunc.parametrize(
        "large",
        [pytest.param(r, id=f"{r.version}-{r.path.name}") for r in largest.values()],
    )


def converted(files: Path, row: Original) -> Original:
    """No publisher issues a 3.4 X83 yet: the largest 3.3 request in 3.4
    (GAEB 3.4 is a successor of 3.3 with the same phases)."""
    target = select(files, "3.4", "83")
    assert target is not None
    result = gaeb.Document(row.path.read_bytes()).convert("3.4")
    raw = result.document.to_bytes()
    assert not schema(target.xsd).validate(gaeb.Document(raw))
    tree = ET.fromstring(raw).getroottree()
    return row._replace(xsd=target.xsd, version="3.4", tree=tree)


@cache
def scaled(large: Original, factor: int) -> bytes:
    """Repeat each bill item `factor` times with fresh IDs and free numbers."""
    tree = deepcopy(large.tree.getroot())
    for items in tree.iter("{*}Itemlist"):
        repeat(items, factor)
    return ET.tostring(tree)


def repeat(items: ET._Element, factor: int) -> None:
    originals = [n for n in items if str(n.get("RNoPart", "")).isdigit()]
    if not originals:
        return
    width = len(str(originals[0].get("RNoPart")))
    taken = {n.get("RNoPart") for n in items}
    # GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: sibling numbers stay unique.
    free = (
        number
        for number in (str(i).zfill(width) for i in range(1, 10**width))
        if number not in taken
    )
    for copy in range(1, factor):
        for item, number in zip(originals, free, strict=False):
            twin = deepcopy(item)
            twin.set("RNoPart", number)
            for node in twin.iter("*"):
                if node.get("ID"):
                    node.set("ID", f"{node.get('ID')}-{copy}")
            items.append(twin)


def progress(operation: Callable[[], object]) -> tuple[float, bool]:
    """Run `operation`; report its duration and whether a Python thread ran meanwhile."""
    stamps: list[float] = []
    stop = threading.Event()

    def count() -> None:
        while not stop.is_set():
            stamps.append(time.perf_counter())
            # Hand the GIL back at once so the operation can start and end.
            time.sleep(0)

    worker = threading.Thread(target=count)
    interval = sys.getswitchinterval()
    # A thread holding the GIL is not interrupted for half a second, so the
    # counter only runs inside the operation if the operation releases it.
    sys.setswitchinterval(0.5)
    try:
        worker.start()
        while not stamps:
            time.sleep(0.001)
        start = time.perf_counter()
        with contextlib.suppress(gaeb.GaebError):
            operation()
        end = time.perf_counter()
    finally:
        stop.set()
        worker.join()
        sys.setswitchinterval(interval)
    quarter = (end - start) / 4
    inside = any(start + quarter < t < end - quarter for t in stamps)
    return end - start, inside


def operations(
    raw: bytes, larger: bytes, xsd: Path
) -> Iterator[tuple[str, Callable[[], object]]]:
    doc = gaeb.Document(raw)
    validator = schema(xsd)
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    ids = [line.id for line in model.lines if line.id]
    editor = model.editor(validator)
    yield "read", lambda: gaeb.Document(raw)
    yield "validate", lambda: validator.validate(doc)
    yield "convert", lambda: doc.convert("3.4" if doc.version != "3.4" else "3.3")
    # Reading collects what the rules look at, so checking them is quick:
    # only repeated on a larger document it lasts long enough to observe.
    # Between the calls this thread keeps the GIL, so the counter still runs
    # only while a call has released it.
    fresh = gaeb.Document(larger)
    yield "check rules", lambda: [fresh.check_rules() for _ in range(REPEATS)]
    yield "differences", lambda: doc.differences(gaeb.Document(raw))
    yield "derive", lambda: doc.derive("84", "2026-01-01", "verification")
    yield "edit", lambda: editor.remove(ids[-1])


@pytest.fixture(scope="module", autouse=True)
def every_operation() -> Iterator[None]:
    yield
    names = {"read", "validate", "convert", "check rules", "differences", "derive"}
    missing = sorted((names | {"edit"}) - set(progressed))
    if missing:
        pytest.fail(f"no thread progress observed during {missing}")


@given(st.data())
def test_threads(large: Original, data: st.DataObject) -> None:
    # Scale to a few megabytes: long enough to observe, small in memory.
    base = max(2, TARGET // large.path.stat().st_size)
    factor = data.draw(st.integers(base, base + 1))
    raw = scaled(large, factor)
    larger = scaled(large, LARGER * factor)
    for name, operation in operations(raw, larger, large.xsd):
        duration, inside = progress(operation)
        if duration >= SHORTEST:
            assert inside, (name, duration)
            progressed[name] += 1
