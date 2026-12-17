"""Integration properties on the installed Python binding and its Rust core."""

import base64
import io
import json
import queue
import subprocess
import sys
import threading
from collections import Counter
from collections.abc import Generator, Iterable, Sequence
from contextlib import contextmanager
from decimal import Decimal
from functools import lru_cache
from pathlib import Path
from typing import IO, Protocol
from xml.etree import ElementTree as StdET

import bimrails_gaeb as gaeb
import branches
import edits
import paths
import reach
import xmlschema
from canonical import canonical
from foreign import Original, edition, select
from generate import Builder, Draw, Options, Pick, Sample, plans
from hypothesis import find, settings
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry

Fields = list[tuple[str, str]]
Source = Entry | Original
Identity = tuple[str, str, str]


class OracleError(RuntimeError):
    """The reference validator stopped answering."""


class Located(Protocol):
    @property
    def code(self) -> str: ...
    @property
    def path(self) -> str | None: ...
    @property
    def line(self) -> int | None: ...
    @property
    def column(self) -> int | None: ...


class Reference:
    """System.Xml on the original XSD, one JSON request and answer per line."""

    def __init__(self, process: subprocess.Popen[str], timeout: float) -> None:
        self.process = process
        self.timeout = timeout
        self.answers: queue.SimpleQueue[str] = queue.SimpleQueue()
        # A reader thread allows a timeout on pipes on every platform.
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()
        self.validity: Counter[bool] = Counter()
        self.outcomes: Counter[tuple[str, str]] = Counter()

    def _read(self) -> None:
        assert self.process.stdout is not None
        for line in self.process.stdout:
            self.answers.put(line)
        self.answers.put("")

    def _stopped(self, xsd: Path) -> OracleError:
        code = self.process.poll()
        state = "is running" if code is None else f"exited with code {code}"
        return OracleError(f"reference validator {state}, no answer for {xsd}")

    def validate(self, xsd: Path, raw: bytes) -> Fields | None:
        return self._ask([str(xsd), base64.b64encode(raw).decode("ascii")], xsd)

    def validate_file(self, xsd: Path, document: Path) -> Fields | None:
        """Validate a file the validator reads itself, for large documents."""
        return self._ask([str(xsd), f"file:{document.resolve()}"], xsd)

    def _ask(self, request: list[str], xsd: Path) -> Fields | None:
        assert self.process.stdin is not None
        try:
            print(json.dumps(request), file=self.process.stdin, flush=True)
        except OSError as exc:
            raise self._stopped(xsd) from exc
        try:
            line = self.answers.get(timeout=self.timeout)
        except queue.Empty:
            self.process.kill()
            message = f"reference validator took over {self.timeout} s for {xsd}"
            raise OracleError(message) from None
        if not line:
            raise self._stopped(xsd)
        answer: list[list[str]] | None = json.loads(line)
        self.validity[answer is not None] += 1
        if answer is None:
            return None
        return [(name, lexical) for name, lexical in answer]

    def close(self) -> None:
        # End the process first: closing stdout while the reader thread is
        # blocked on it would wait for that read forever.
        assert self.process.stdin is not None
        self.process.stdin.close()
        try:
            self.process.wait(timeout=self.timeout)
        except subprocess.TimeoutExpired:
            self.process.kill()
        self.reader.join()

    def record(self, prop: str, outcome: str) -> None:
        self.outcomes[prop, outcome] += 1

    def shortfalls(self) -> list[str]:
        """Return properties whose assertions never ran on a relevant input."""
        props = {prop for prop, _ in self.outcomes}
        problems = [
            f"{prop}: no schema-valid input"
            for prop in sorted(props)
            if self.outcomes[prop, "input"] and not self.outcomes[prop, "valid input"]
        ]
        for prop, wanted in REQUIRED.items():
            if prop in props:
                missing = [o for o in wanted if not self.outcomes[prop, o]]
                if missing:
                    problems.append(f"{prop}: never {', '.join(missing)}")
        return problems

    def summary(self) -> str:
        rows = sorted(self.outcomes.items())
        width = max((len(f"{p}: {o}") for (p, o), _ in rows), default=0)
        lines = [f"{f'{p}: {o}':<{width}}  {n}" for (p, o), n in rows]
        lines.append(
            f"oracle: {self.validity[True]} valid, {self.validity[False]} invalid"
        )
        return "\n".join(lines)


# Outcomes each property must reach at least once in a session.
REQUIRED = {
    "editing": [f"accepted {action}" for action in edits.actions],
    "rules": ["detected duplicate OZ"],
    "difference": ["localized change"],
    "pairs": [f"confirmed {kind}" for kind in ("bid", "measurements", "call off")],
    "generated pairs": [
        f"confirmed {kind}"
        for kind in ("confirmation", "quotation", "purchase", "order confirmation")
    ],
    "stated totals": [
        f"compared {name}" for name in ("item amounts", "category sums", "bill totals")
    ],
    "takeoff rows": [
        f"added {kind}" for kind in ("comment", "free", "auxiliary", "call")
    ],
    "comparison": [f"compared {name}" for name in ("statistics", "spread", "rankings")],
    "round trip": ["byte equal"],
    "decimal limit": ["refused long decimal"],
    "kept": ["written unchanged", "refused edit of kept part", "removed kept part"],
    "differences": [f"{edit} several" for edit in ("changed", "inserted", "removed")],
}


@lru_cache(maxsize=8)
def schema(path: Path) -> gaeb.Schema:
    return gaeb.Schema(path)


def located(errors: Iterable[Located]) -> None:
    for e in errors:
        assert e.code, e
        position(e)


def position(e: Located) -> None:
    # A finding names an element by its path from the root. Only a file that
    # is not well-formed XML has a parser position, one-based, instead.
    # The path starts at the document element: GAEB, or the invented root
    # of a type probe.
    assert e.path is None or e.path.startswith(("/GAEB", "/TypeTests")), e
    assert e.line is None or (e.path is None and e.line > 0), e
    assert e.column is None or (e.line is not None and e.column > 0), e


def fuzz(oracle: Reference, path: Path, doc: gaeb.Document, draw: Draw) -> None:
    raw = doc.to_bytes()
    start = draw(st.integers(0, len(raw)))
    noise = draw(st.binary(min_size=1))
    changed = raw[:start] + noise + raw[start + len(noise) :]
    parsed, _ = check(oracle, path, changed)
    located(parsed.diagnostics)


def check(
    oracle: Reference, path: Path, raw: bytes, expected: Identity | None = None
) -> tuple[gaeb.Document, bool]:
    # The library validates the document it writes, Canonical XML 2.0 with
    # trimmed text, and System.Xml judges the same bytes. Input that is not
    # well-formed XML is never written: both judge the input.
    doc = gaeb.Document(raw)
    try:
        written = bytes(doc.to_bytes())
    except gaeb.GaebError as refused:
        assert refused.code.startswith("xml."), refused
        written = raw
    fields = oracle.validate(path, written)
    errors = schema(path).validate(doc)
    assert (not errors) == (fields is not None), (path, errors[:1])
    located(errors)
    if expected:
        identity(doc, expected)
        assert not doc.differences(doc)
        rules(doc)
    decimals(doc, fields)
    return doc, fields is not None


def identity(doc: gaeb.Document, expected: Identity) -> None:
    assert (doc.version, doc.phase, doc.family) == expected


def rules(doc: gaeb.Document) -> list[gaeb.Diagnostic]:
    findings = doc.check_rules()
    located(findings)
    assert all(e.rule_source and e.message for e in findings)
    return findings


def decimals(doc: gaeb.Document, fields: Fields | None) -> None:
    if fields is not None and not doc.diagnostics:
        for field, (name, lexical) in zip(doc.decimals, fields, strict=True):
            assert (field.name, field.lexical) == (name, lexical)
            assert isinstance(field.value, Decimal)
            assert field.value.as_tuple() == Decimal(lexical).as_tuple()


def translated(
    oracle: Reference,
    source: bytes,
    result: gaeb.Conversion,
    xsd: Path,
    expected: Identity,
) -> gaeb.Document:
    located(result.open)
    root = ET.fromstring(source)
    for loss in result.losses:
        assert loss.reason, loss
        assert lost_in(root, loss.path), loss
    raw = result.document.to_bytes()
    doc, valid = check(oracle, xsd, raw, expected)
    assert valid or result.open, (xsd, schema(xsd).validate(doc)[0].message)
    return doc


FieldKey = (
    tuple[tuple[str, ...]]
    | tuple[tuple[str, ...], str]
    | tuple[tuple[str, ...], str, str]
)


def lost_in(root: ET._Element, where: str) -> bool:
    """Whether a loss path names an element, attribute or instruction."""
    owner, _, last = where.rpartition("/")
    if last.startswith("@"):
        node = paths.element(root, owner)
        return node is not None and last[1:] in {
            paths.attribute(key) for key in node.attrib
        }
    if last.startswith("processing-instruction("):
        node = paths.element(root, owner)
        return node is not None and any(
            paths.place(pi) == where
            for pi in node.iterchildren(ET.ProcessingInstruction)
        )
    return paths.element(root, where) is not None


def content(raw: bytes, losses: Sequence[gaeb.Loss] = ()) -> Counter[FieldKey]:
    root = ET.fromstring(raw)
    paths.remove(root, [loss.path for loss in losses])
    ns = f"{{{ET.QName(root).namespace}}}"
    fields: Counter[FieldKey] = Counter()
    for node in root.iter("*"):
        path = tuple(
            str(n.tag).removeprefix(ns) for n in (node, *node.iterancestors())
        )[::-1]
        fields[path,] += 1
        fields.update((path, str(key), str(value)) for key, value in node.items())
        texts = (node.text, *(child.tail for child in node))
        fields.update((path, text) for text in texts if text and text.strip())
    return fields


def round_trip(
    oracle: Reference,
    xsd: Path,
    doc: gaeb.Document,
    tree: ET._ElementTree,
    version: str,
) -> None:
    original = doc.to_bytes()
    phase = doc.phase
    files = xsd.parent.parent
    target = select(files, version, phase)
    try:
        forward = doc.convert(version)
    except gaeb.GaebError as exc:
        located([exc])
        assert target is None, exc
        assert exc.message, exc
        return
    assert target
    other = translated(
        oracle, original, forward, target.xsd, (version, phase, target.family)
    )
    release = edition(xsd)
    source = select(files, doc.version, phase, release)
    assert source
    back = other.convert_release(doc.version, release)
    expected = doc.version, phase, doc.family
    restored = translated(oracle, other.to_bytes(), back, source.xsd, expected)
    if forward.losses or back.losses:
        missing = content(original, forward.losses) - content(restored.to_bytes())
        if missing:
            # Return losses refer to offsets in the intermediate document.
            raw = other.to_bytes()
            reported = content(raw) - content(raw, back.losses)
            assert missing <= reported, (xsd, version, missing - reported)
    else:
        assert canonical(ET.tostring(tree)) == canonical(restored.to_bytes())


def render(
    row: Entry,
    entry: xmlschema.XsdElement,
    sample: Sample,
    pick: Pick,
) -> ET._Element:
    plan, overrides = sample
    builder = Builder(row, pick)
    builder.overrides = overrides
    return branches.node(builder, plan, (entry,))


def editing(oracle: Reference, xsd: Path, doc: gaeb.Document, draw: Draw) -> None:
    for outcome in edits.sequence(
        doc, draw, schema(xsd), lambda raw: check(oracle, xsd, raw)[1]
    ):
        oracle.record("editing", outcome)


@lru_cache(maxsize=32)
def first(options: Options) -> str:
    if isinstance(options, st.SearchStrategy):
        config = settings(database=None, derandomize=True)
        return str(find(options, lambda _: True, settings=config))
    return str(options[0])


def trims(raw: bytes) -> bool:
    """Whether trimming text nodes changes the document."""
    kept = StdET.canonicalize(from_file=io.BytesIO(raw), strip_text=False)
    return kept != canonical(raw)


def coverage(
    oracle: Reference,
    row: Entry,
    model: xmlschema.XMLSchema10,
    root: str,
    samples: list[Sample] | None = None,
) -> tuple[set[reach.Declaration], set[reach.Type]]:
    entry = model.elements[root]
    if samples is None:
        samples = list(plans(entry))
    documents = []
    for sample in samples:
        raw = ET.tostring(render(row, entry, sample, first))
        expected = (row.version, row.phase, row.family) if root == "GAEB" else None
        valid = check(oracle, row.xsd, raw, expected)[1]
        # Canonical XML 2.0 trims text nodes. A type that no GAEB document
        # reaches is probed under an invented root; where its pattern asks
        # for surrounding whitespace, the written probe is invalid, and
        # `check` has compared that verdict with System.Xml.
        assert valid or (root != "GAEB" and trims(raw)), row
        documents.append(raw)
    seen, used = reach.observe(model, documents)
    elements, attrs = reach.declarations(entry)
    assert elements | attrs <= seen, (row, (elements | attrs) - seen)
    assert {d.type for d in elements | attrs} <= used
    return seen, used


def profile(
    oracle: Reference,
    folder: Path,
    model: xmlschema.XMLSchema10,
    row: Entry,
    samples: list[Sample],
) -> tuple[str, str, str, int, int, int, int]:
    seen, used = coverage(oracle, row, model, "GAEB", samples)
    elements, attrs, static = reach.components(model)
    assert elements | attrs <= seen
    named = set(model.types.values())
    reachable = named & {b for t in static for b in reach.types(t)}
    assert reachable <= used, (row, reachable - used)
    extra = sorted(str(t.local_name) for t in named - reachable)
    archive = row.xsd.parent.name
    if extra:
        target = folder / f"{archive}-{row.version}-{row.phase}.xsd"
        reach.wrapper(row.xsd, target, row.namespace, extra)
        probes = xmlschema.XMLSchema10(target, validation="lax", allow="local")
        _, tested = coverage(oracle, row._replace(xsd=target), probes, "TypeTests")
        assert {probes.types[name] for name in extra} <= tested
    counts = len(elements), len(attrs), len(reachable), len(extra)
    return archive, row.version, row.phase, *counts


def exclusive(lock: IO[str]) -> None:
    """Hold the file until it is closed; other processes wait."""
    if sys.platform == "win32":
        import msvcrt  # noqa: PLC0415

        # LK_LOCK retries for ten seconds; a build takes longer.
        while True:
            try:
                msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
            except OSError:
                continue
            return
    else:
        import fcntl  # noqa: PLC0415

        fcntl.flock(lock, fcntl.LOCK_EX)


@contextmanager
def reference(root: Path, timeout: float) -> Generator[Reference]:
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    # Parallel test workers (pytest-xdist) share one build: the build
    # directory of a file-based program cannot be written twice at once.
    out = root / "oracle"
    out.mkdir(parents=True, exist_ok=True)
    src = Path(__file__).with_name("Oracle.cs")
    with (out / "build.lock").open("w") as lock:
        exclusive(lock)
        subprocess.run(["dotnet", "build", src, "-o", out, "--nologo"], check=True)
    with subprocess.Popen(
        ["dotnet", out / "Oracle.dll"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    ) as proc:
        validator = Reference(proc, timeout)
        try:
            yield validator
        finally:
            validator.close()
    if proc.returncode:
        raise OracleError(f"reference validator exited with code {proc.returncode}")
