"""Time the public operations on official bills and on 100-fold copies,
and read the peak memory of one pass over them.

The largest official X83 and X86 bill per version, whatever its size, is
copied item by item until it has 100 times as many positions. The reference validator must
accept the copy and the library must find the same rule codes as in the
original. Rust times come from `crates/bimrails-gaeb/examples/scaling.rs`,
Python times from the installed bindings with the same procedure.
Run with `--scaling`; the reports go to `<gaeb-data>/scaling.tsv` and
`<gaeb-data>/memory.tsv`.
"""

import filecmp
import gc
import itertools
import json
import re
import subprocess
import sys
from collections.abc import Callable, Iterator
from copy import deepcopy
from decimal import Decimal
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from typing import NamedTuple

import bimrails_gaeb as gaeb
import pytest
from canonical import canonical_file
from check import Reference, reference, schema
from foreign import Original, foreign
from lxml import etree as ET

FACTOR = 100
OPERATIONS = (
    "read",
    "schema",
    "rules",
    "differences",
    "write",
    "convert",
    "derive",
    "edit",
)
# One pass over every operation through the bindings, as the Rust example
# makes it without samples.
PASS = """
import sys
import bimrails_gaeb as gaeb
xsd, document, other, output, version, phase, ident = sys.argv[1:]
validator = gaeb.Schema(xsd)
doc = gaeb.Document(open(document, "rb").read())
validator.validate(doc)
doc.check_rules()
doc.differences(gaeb.Document(open(other, "rb").read()))
open(output, "wb").write(doc.to_bytes())
doc.convert(version)
if phase != "-":
    doc.derive(phase, "2026-01-01", "scaling")
doc.model().editor(validator).remove(ident)
peak = next(line for line in open("/proc/self/status") if line.startswith("VmHWM"))
print("peak", peak.split()[1], sep="\\t")
"""
# Larger than the last-level cache of current CPUs; as in the Rust example.
EVICT_BYTES = 256 << 20
CACHE_LINE = 64


class Plan(NamedTuple):
    """What to convert to, derive and remove; `-` derives nothing."""

    version: str
    phase: str
    ident: str


class Peak(NamedTuple):
    bill: str
    items: int
    size: int
    bytes: int
    rust_kb: int
    python_kb: int


class Timing(NamedTuple):
    bill: str
    items: int
    size: int
    operation: str
    rust_ns: float
    python_ns: float


def bills(files: Path) -> list[Original]:
    largest: dict[tuple[str, str], Original] = {}
    for row in foreign(files):
        if row.family != "Award" or row.phase not in {"83", "86"}:
            continue
        key = row.version, row.phase
        best = largest.get(key)
        if best is None or row.path.stat().st_size > best.path.stat().st_size:
            largest[key] = row
    return [largest[k] for k in sorted(largest)]


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "bill" in metafunc.fixturenames:
        files = metafunc.config.getoption("gaeb_data").resolve() / "files"
        rows = bills(files)
        ids = [f"{r.path.parent.name}-X{r.phase}-{r.path.name}" for r in rows]
        metafunc.parametrize("bill", rows, ids=ids, scope="module")


def duplicate(entry: ET._Element, copy: int) -> ET._Element:
    """Copy an entry with fresh IDs as an ordinary position.

    Alternative group numbers go up to 999 (tgALNGroupNo), too few for 100
    copies of every group, so copies leave the groups out.
    """
    node = deepcopy(entry)
    ids = {e.get("ID") for e in node.iter() if e.get("ID")}
    for e in node.iter():
        if ident := e.get("ID"):
            e.set("ID", f"{ident}S{copy}")
        if (target := e.get("IDRef")) in ids:
            e.set("IDRef", f"{target}S{copy}")
    for e in list(node.iter("{*}ALNGroupNo", "{*}ALNSerNo")):
        if e.getparent() is node:
            node.remove(e)
    return node


def renumber(items: ET._Element, factor: int) -> None:
    """Repeat the numbered entries of one item list `factor` times.

    Entries sharing an OZ (base item and index variants) keep sharing one
    number.
    """
    entries = [e for e in items if e.get("RNoPart") is not None]
    if not entries:
        return
    width = len(entries[0].get("RNoPart", ""))
    padded = entries[0].get("RNoPart", "").startswith("0")
    numbers = list(dict.fromkeys(e.get("RNoPart") for e in entries))
    ranks = [numbers.index(e.get("RNoPart")) for e in entries]
    position = items.index(entries[-1])
    for copy in range(factor):
        for entry, rank in zip(entries, ranks, strict=True):
            node = entry
            if copy:
                node = duplicate(entry, copy)
                position += 1
                items.insert(position, node)
            number = str(copy * len(numbers) + rank + 1)
            node.set("RNoPart", number.zfill(width) if padded else number)


def scaled(path: Path, factor: int) -> bytes:
    """The bill at `path` with every item list repeated `factor` times."""
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    for items in tree.iter("{*}Itemlist"):
        renumber(items, factor)
    return ET.tostring(tree, xml_declaration=True, encoding="UTF-8")


def changed(raw: bytes) -> bytes:
    """Change the first and the last quantity, so no single text edit explains it."""
    pattern = re.compile(rb"<Qty>([^<]+)</Qty>")
    first = pattern.search(raw)
    last = pattern.match(raw, raw.rfind(b"<Qty>"))
    assert first
    assert last
    assert first.start() < last.start()
    parts, end = [], 0
    for match in (first, last):
        quantity = Decimal(match.group(1).decode()) + 1
        parts += [raw[end : match.start(1)], str(quantity).encode()]
        end = match.end(1)
    return b"".join([*parts, raw[end:]])


def positions(doc: gaeb.Document) -> int:
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    return len(model.lines)


def measure(samples: int, operation: Callable[[], object]) -> float:
    """Median of single calls, each started with cold CPU caches.

    Must match `measure` in the Rust example. Repeating a call on the small
    bill would time data that an earlier call left in the cache.
    """
    scratch = bytearray(EVICT_BYTES)
    operation()
    times = []
    for mark in itertools.islice(itertools.cycle(range(1, 256)), samples):
        scratch[::CACHE_LINE] = bytes([mark]) * (EVICT_BYTES // CACHE_LINE)
        start = perf_counter_ns()
        operation()
        times.append(perf_counter_ns() - start)
    return median(times)


def plan(doc: gaeb.Document) -> Plan:
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    ident = next(line.id for line in reversed(model.lines) if line.id)
    phase = "84" if doc.phase == "83" else "-"
    if phase != "-":
        try:
            doc.derive(phase, "2026-01-01", "scaling")
        except gaeb.GaebError:
            # E.g. an edition without this phase.
            phase = "-"
    return Plan("3.4" if doc.version != "3.4" else "3.3", phase, ident)


def python(
    xsd: Path, raw: bytes, other_raw: bytes, out: Path, samples: int, todo: Plan
) -> dict[str, float]:
    doc = gaeb.Document(raw)
    validator = schema(xsd)
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    operations: dict[str, Callable[[], object]] = {
        "read": lambda: gaeb.Document(raw),
        "schema": lambda: validator.validate(doc),
        "rules": doc.check_rules,
        "write": lambda: out.write_bytes(doc.to_bytes()),
        "convert": lambda: doc.convert(todo.version),
        "edit": lambda: model.editor(validator).remove(todo.ident),
    }
    if todo.phase != "-":
        operations["derive"] = lambda: doc.derive(todo.phase, "2026-01-01", "scaling")
    gc.collect()
    times = {name: measure(samples, op) for name, op in operations.items()}
    # Two documents are held only for comparing them.
    other = gaeb.Document(other_raw)
    times["differences"] = measure(samples, lambda: doc.differences(other))
    return times


def peak(command: list[str]) -> int:
    """Run a process to its end and return its peak resident memory in KiB.

    The process reports the value itself as its last line; what the parent
    reads after waiting would include its own memory at the time of the fork.
    """
    lines = subprocess.run(command, check=True, capture_output=True, text=True)
    name, _, value = lines.stdout.splitlines()[-1].partition("\t")
    assert name == "peak", lines.stdout
    return int(value)


@pytest.fixture(scope="session")
def native() -> Path:
    """Build the Rust example once and return its executable."""
    lines = subprocess.run(
        [
            *("cargo", "build", "--release", "--locked", "--quiet"),
            *("--package", "bimrails-gaeb", "--features", "libxml"),
            *("--example", "scaling", "--message-format", "json"),
        ],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.splitlines()
    for message in map(json.loads, lines):
        if message.get("target", {}).get("name") == "scaling" and message.get(
            "executable"
        ):
            return Path(message["executable"])
    raise RuntimeError("cargo did not report the scaling example")


def rust(
    program: Path,
    xsd: Path,
    files: tuple[Path, Path, Path],
    samples: int,
    todo: Plan,
) -> dict[str, float]:
    command = [str(program), str(xsd), *map(str, files), str(samples), *todo]
    lines = subprocess.run(command, check=True, capture_output=True, text=True)
    return {
        name: float(ns)
        for name, ns in (line.split("\t") for line in lines.stdout.splitlines())
        if name != "peak"
    }


@pytest.fixture(scope="session")
def root(pytestconfig: pytest.Config) -> Path:
    if not pytestconfig.getoption("scaling"):
        pytest.skip("timing runs with --scaling")
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve()


@pytest.fixture(scope="session")
def oracle(root: Path, pytestconfig: pytest.Config) -> Iterator[Reference]:
    timeout: float = pytestconfig.getoption("oracle_timeout")
    with reference(root, timeout) as validator:
        yield validator


@pytest.fixture(scope="session")
def timings(root: Path, pytestconfig: pytest.Config) -> Iterator[list[Timing]]:
    rows: list[Timing] = []
    yield rows
    path = root / "scaling.tsv"
    header = (
        "bill\titems\tsize\toperation\trust_ms\tpython_ms\tpython_over_rust\t"
        "rust_ratio\tpython_ratio"
    )
    lines = [header]
    base = {(r.bill, r.operation): r for r in rows if r.size == 1}
    for r in rows:
        one = base[r.bill, r.operation]
        lines.append(
            f"{r.bill}\t{r.items}\t{r.size}\t{r.operation}\t{r.rust_ns / 1e6:.3f}\t"
            f"{r.python_ns / 1e6:.3f}\t{r.python_ns / r.rust_ns:.2f}\t"
            f"{r.rust_ns / one.rust_ns:.1f}\t{r.python_ns / one.python_ns:.1f}"
        )
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    terminal = pytestconfig.pluginmanager.get_plugin("terminalreporter")
    if terminal is not None:
        terminal.write_line(f"\nK14 timings ({path}):")
        for line in lines:
            terminal.write_line(line.expandtabs(12))


@pytest.fixture(scope="session")
def peaks(root: Path, pytestconfig: pytest.Config) -> Iterator[list[Peak]]:
    rows: list[Peak] = []
    yield rows
    path = root / "memory.tsv"
    header = (
        "bill\titems\tsize\tfile_kb\trust_peak_kb\tpython_peak_kb\t"
        "rust_ratio\tpython_ratio"
    )
    lines = [header]
    base = {r.bill: r for r in rows if r.size == 1}
    for r in rows:
        one = base[r.bill]
        lines.append(
            f"{r.bill}\t{r.items}\t{r.size}\t{r.bytes // 1024}\t{r.rust_kb}\t"
            f"{r.python_kb}\t{r.rust_kb / one.rust_kb:.1f}\t"
            f"{r.python_kb / one.python_kb:.1f}"
        )
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    terminal = pytestconfig.pluginmanager.get_plugin("terminalreporter")
    if terminal is not None:
        terminal.write_line(f"\nK14 peak memory of one pass ({path}):")
        for line in lines:
            terminal.write_line(line.expandtabs(12))


def test_scaling(
    oracle: Reference,
    root: Path,
    native: Path,
    timings: list[Timing],
    peaks: list[Peak],
    bill: Original,
    pytestconfig: pytest.Config,
) -> None:
    samples: int = pytestconfig.getoption("scaling_samples")
    original = bill.path.read_bytes()
    reference = gaeb.Document(original)
    findings = {d.code for d in reference.check_rules()}
    count = positions(reference)
    del reference
    measured: dict[int, tuple[dict[str, float], dict[str, float]]] = {}
    memory: dict[int, tuple[int, int]] = {}
    name = f"{bill.path.parent.name}/{bill.path.name}"
    with TemporaryDirectory(dir=root) as tmp:
        files = Path(tmp) / "document", Path(tmp) / "other", Path(tmp) / "output"
        expected, again = Path(tmp) / "canonical", Path(tmp) / "again"

        def run(size: int, raw: bytes) -> None:
            files[0].write_bytes(raw)
            other_raw = changed(raw)
            files[1].write_bytes(other_raw)
            doc = gaeb.Document(raw)
            items = positions(doc)
            if size == FACTOR:
                # The copy is a real bill: valid for System.Xml and libxml2,
                # with the same findings and 100 times the positions.
                assert oracle.validate_file(bill.xsd, files[0]) is not None, name
                assert not schema(bill.xsd).validate(doc)
                assert {d.code for d in doc.check_rules()} == findings
                assert items == FACTOR * count
            assert len(doc.differences(gaeb.Document(other_raw))) == 2
            todo = plan(doc)
            # Only one process holds the documents at a time.
            del doc
            gc.collect()
            native_ns = rust(native, bill.xsd, files, samples, todo)
            python_ns = python(bill.xsd, raw, other_raw, files[2], samples, todo)
            # Writing gives the input as Canonical XML 2.0.
            # The standard library also trims no-break spaces, which
            # Canonical XML 2.0 keeps, so its form of the output is compared.
            canonical_file(files[0], expected)
            canonical_file(files[2], again)
            assert filecmp.cmp(again, expected, shallow=False)
            timings.extend(
                Timing(name, items, size, op, native_ns[op], python_ns[op])
                for op in OPERATIONS
                if op in native_ns
            )
            measured[size] = native_ns, python_ns
            arguments = [str(bill.xsd), *map(str, files)]
            memory[size] = (
                peak([str(native), *arguments, "0", *todo]),
                peak([sys.executable, "-c", PASS, *arguments, *todo]),
            )
            peaks.append(Peak(name, items, size, len(raw), *memory[size]))

        run(1, original)
        run(FACTOR, scaled(bill.path, FACTOR))
    slower = {
        (language, op): big[op] / small[op]
        for language, small, big in (
            ("rust", measured[1][0], measured[FACTOR][0]),
            ("python", measured[1][1], measured[FACTOR][1]),
        )
        for op in OPERATIONS
        if op in small
    }
    slower |= {
        (language, "memory"): memory[FACTOR][i] / memory[1][i]
        for i, language in enumerate(("rust", "python"))
    }
    over = {k: round(v, 1) for k, v in slower.items() if v > FACTOR}
    assert not over, f"{bill.path.name}: more than {FACTOR} times as much: {over}"
