"""Follow-up documents derived per the Fachdokumentationen (GAEB 3.1 §4.3, 3.2-3.4 §3.3).

Sources are drawn from the official XSD of each phase and confirmed by the
reference validator, or are publisher files. Expectations come from the
documents (``transitions.ROUTES`` and ``transitions.expectation``), the
target XSD and the reference validator, never from the library's output.
"""

from collections import Counter
from collections.abc import Iterator, Sequence
from datetime import date
from decimal import Decimal
from functools import cache, lru_cache
from pathlib import Path
from typing import NamedTuple
from xml.parsers import expat

import bimrails_gaeb as gaeb
import pytest
import transitions as T
import xmlschema
from canonical import same
from check import Reference, Source, located, reference, render
from foreign import Original, foreign
from generate import Options, Sample, collect, plans, values
from hypothesis import given, reject
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry, entries

PARSER = ET.XMLParser(no_network=True, resolve_entities=False)
# Outcomes each property must reach at least once in a session.
REQUIRED = {
    "derive": [
        "derived",
        "complete and valid",
        "transferred",
        "reported foreign markup",
    ],
    "rejection": ["rejected unprovided route", "derived provided route"],
    "supply": ["answered", "pair confirmed"],
}


@cache
def published(files: Path) -> list[Original]:
    inputs = list(foreign(files))
    collect(row.tree for row in inputs)
    return inputs


def derivable(phase: str) -> bool:
    return any(phase in r.sources for r in T.ROUTES)


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    inputs = published(files)
    rows = list(entries(files))
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}") for r in rows
    ]
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.phase}-{r.path.name}")
        for r in inputs
        if derivable(r.phase)
    ]
    if "entry" in metafunc.fixturenames:
        metafunc.parametrize("entry", generated, scope="module")
    elif "source" in metafunc.fixturenames:
        sources = [
            p for p, r in zip(generated, rows, strict=True) if derivable(r.phase)
        ]
        metafunc.parametrize("source", sources + originals, scope="module")


@pytest.fixture(scope="session")
def root(pytestconfig: pytest.Config) -> Path:
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve()


@pytest.fixture(scope="session")
def oracle(root: Path, pytestconfig: pytest.Config) -> Iterator[Reference]:
    timeout: float = pytestconfig.getoption("oracle_timeout")
    with reference(root, timeout) as validator:
        yield validator
    terminal = pytestconfig.pluginmanager.get_plugin("terminalreporter")
    if terminal is not None:
        terminal.write_line("\n" + validator.summary())
    problems = validator.shortfalls()
    seen = {prop for prop, _ in validator.outcomes}
    for prop, wanted in REQUIRED.items():
        missing = [
            o for o in wanted if prop in seen and not validator.outcomes[prop, o]
        ]
        if missing:
            problems.append(f"{prop}: never {', '.join(missing)}")
    if problems:
        pytest.fail("Properties without effect:\n" + "\n".join(problems))


@lru_cache(maxsize=1)
def schema_inputs(xsd: Path) -> tuple[xmlschema.XMLSchema10, tuple[Sample, ...]]:
    # Cached values refer to the previous schema and would keep it alive.
    values.cache_clear()
    model = xmlschema.XMLSchema10(xsd, validation="lax", allow="local")
    return model, tuple(plans(model, model.elements["GAEB"]))


def draw_source(
    oracle: Reference, source: Source, data: st.DataObject, prop: str
) -> bytes:
    """A schema-valid source document; publisher files are taken as they are."""
    if isinstance(source, Original):
        raw = source.path.read_bytes()
    else:
        model, samples = schema_inputs(source.xsd)

        @cache
        def pick(xs: Options) -> str:
            if isinstance(xs, st.SearchStrategy):
                return data.draw(xs)
            return data.draw(st.sampled_from(xs)) if len(xs) > 1 else xs[0]

        tree = render(
            source, model.elements["GAEB"], data.draw(st.sampled_from(samples)), pick
        )
        # One element per line lets open entries point at their element.
        raw = ET.tostring(tree, pretty_print=True)
    oracle.record(prop, "input")
    if oracle.validate(source.xsd, raw) is None:
        if isinstance(source, Original):
            pytest.skip("System.Xml rejects this publisher file")
        reject()
    oracle.record(prop, "valid input")
    return raw


dates = st.dates(date(1900, 1, 1), date(2099, 12, 31)).map(date.isoformat)
programs = st.text(
    st.characters(codec="ascii", categories=("L", "N")), min_size=1, max_size=30
)


def issued(doc: gaeb.Document, day: str, program: str) -> None:
    info = ET.fromstring(doc.to_bytes(), PARSER).find("{*}GAEBInfo")
    assert info is not None
    assert info.findtext("{*}Date") == day
    assert program in {(n.text or "") for n in info}


def without_losses(raw: bytes, losses: tuple[gaeb.Loss, ...]) -> ET._Element:
    kept = bytearray(raw)
    for loss in reversed(losses):
        del kept[loss.offset : loss.offset + len(loss.original)]
    return ET.fromstring(bytes(kept), PARSER)


def lost(raw: bytes, losses: tuple[gaeb.Loss, ...]) -> None:
    """Each loss quotes the source bytes at its offset (Derivation.losses)."""
    end, before = 0, ""
    for loss in losses:
        assert loss.path, loss
        assert loss.reason, loss
        assert raw[loss.offset : loss.offset + len(loss.original)] == loss.original
        # Each piece of content is reported once, in source order.
        assert loss.offset >= end, (before, loss.path, loss.reason)
        end, before = loss.offset + len(loss.original), loss.path


def by_line(raw: bytes) -> ET._Element:
    """The source parsed so that ``sourceline`` counts lines as XML does.

    XML 1.0 §2.11 ends a line with CR LF or a lone CR as with LF; libxml2
    counts only LF.
    """
    return Starts(raw).tree


def opened(raw: bytes, result: gaeb.Derivation) -> None:
    lines = raw.replace(b"\r\n", b"\n").replace(b"\r", b"\n").count(b"\n") + 1
    located(result.open)
    for e in result.open:
        assert e.message, e
        assert e.line is None or e.line <= lines, e


@given(st.data())
def test_rejection(oracle: Reference, entry: Entry, data: st.DataObject) -> None:
    """(g) Every pair the documents do not provide is rejected with a reason."""
    files = entry.xsd.parent.parent
    raw = draw_source(oracle, entry, data, "rejection")
    doc = gaeb.Document(raw)
    targets = {r.phase for r in entries(files) if r.version == entry.version}
    available = T.phases(files, entry.version, T.release_of(raw))
    root = ET.fromstring(raw, PARSER)
    for target in sorted(targets):
        route = T.route(entry.phase, target)
        provided = (
            route is not None
            and not route.paired
            and target in available
            and route.when(root)
        )
        try:
            result = doc.derive(target, "2026-12-15", "verification")
        except gaeb.GaebError as exc:
            assert exc.message, exc
            located([exc])
            if provided:
                # Content the route needs, e.g. unambiguous OZ (GAEB 3.2–3.4 §4.2.1).
                assert exc.code != "phase.transition", (
                    entry.phase,
                    target,
                    exc.message,
                )
                oracle.record("rejection", "refused for content")
            else:
                oracle.record("rejection", "rejected unprovided route")
            continue
        assert provided, (entry.version, entry.phase, target)
        assert result.document.phase == target
        oracle.record("rejection", "derived provided route")


def provided(source: Source, raw: bytes) -> list[str]:
    files = source.xsd.parent.parent
    available = T.phases(files, source.version, T.release_of(raw))
    root = ET.fromstring(raw, PARSER)
    return [
        r.target
        for r in T.ROUTES
        if source.phase in r.sources
        and not r.paired
        and r.target in available
        and r.when(root)
    ]


class Derived(NamedTuple):
    """A follow-up derived from a source, with the inputs that produced it."""

    source: Source
    raw: bytes
    target: str
    day: str
    program: str
    result: gaeb.Derivation


def repeatable(case: Derived) -> None:
    """(a) The source is unchanged; (b) equal inputs give equal results."""
    doc = gaeb.Document(case.raw)
    out = case.result.document.to_bytes()
    for _ in range(2):
        again = doc.derive(case.target, case.day, case.program)
        assert same(again.document.to_bytes(), out)
        assert again.open == case.result.open
        assert again.losses == case.result.losses
    derived = case.result.document
    assert (derived.version, derived.phase) == (case.source.version, case.target)
    issued(derived, case.day, case.program)
    opened(case.raw, case.result)
    lost(case.raw, case.result.losses)


def flagged(raw: bytes, result: gaeb.Derivation) -> Counter[T.Fact]:
    """Content of source elements an open entry points the caller to."""
    original = by_line(raw)
    unique = T.identifiers(original)
    lines = {o.line for o in result.open if o.line is not None}
    found: Counter[T.Fact] = Counter()
    for node in original.iter("*"):
        if node.sourceline in lines:
            found.update(T.facts(node, unique))
    return found


def transferred(case: Derived, shape: T.Shape, rules: T.Expectation) -> None:
    """(e) The follow-up repeats what the target takes over from the source."""
    kept = without_losses(case.raw, case.result.losses)
    out = ET.fromstring(case.result.document.to_bytes(), PARSER)
    missing, dropped = T.gaps(kept, out, shape, rules)
    missing -= flagged(case.raw, case.result)
    assert not missing, (case.target, rules.reference, list(missing.items())[:5])
    left = [ET.tostring(n)[:200] for n in dropped[:3]]
    assert not dropped, (case.target, rules.reference, left)


def unrepresented(case: Derived, shape: T.Shape, rules: T.Expectation) -> None:
    """(h) Names the target XSD does not declare are reported as losses."""
    # X31 and X86ZE are reduced documents (GAEB 3.2–3.4 §§5.3, 7.3); the
    # Order family builds articles from the bill (§9).
    if rules.reduced or case.result.document.family not in {"Award", "Invoice"}:
        return
    original = ET.fromstring(case.raw, PARSER)
    unique = T.identifiers(original)
    kept = without_losses(case.raw, case.result.losses)
    reported = T.facts(original, unique) - T.facts(kept, unique)
    out = ET.fromstring(case.result.document.to_bytes(), PARSER)
    unreported = T.unknown(original, out, shape, rules) - reported
    assert not unreported, (case.target, list(unreported.items())[:5])


def foreign_markup(case: Derived, host: ET._Element) -> None:
    """(h) Instructions and foreign elements are written or reported.

    Comments are not content under Canonical XML 2.0 without comments, so a
    comment is never written; a loss may still quote it with the element around it.
    """
    comment = ET.Comment("k7")
    extra: list[ET._Element] = [comment, ET.ProcessingInstruction("k7", "x")]
    extra.append(ET.Element("{urn:k7}k7", nsmap={"k": "urn:k7"}))
    spellings = [ET.tostring(node) for node in extra if node is not comment]
    for node in reversed(extra):
        host.insert(0, node)
    marked = ET.tostring(host.getroottree())
    result = gaeb.Document(marked).derive(case.target, case.day, case.program)
    written = result.document.to_bytes()
    for spelled in spellings:
        # Each piece is either carried into the result or reported lost,
        # alone or with the element around it.
        reported = [loss for loss in result.losses if spelled in loss.original]
        where = (case.target, spelled, ET.QName(host).localname)
        assert len(reported) + (spelled in written) == 1, where
    assert ET.tostring(comment) not in written, case.target


# (f) Pair checks for routes without caller content.
CHECKS = {"87": "check_confirmation", "31": "check_measurements"}


def paired(
    oracle: Reference, doc: gaeb.Document, target: str, result: gaeb.Derivation
) -> None:
    check = CHECKS.get(target)
    if check is None:
        return
    findings: list[gaeb.Diagnostic] = getattr(doc.model(), check)(result.document)
    assert not findings, (target, [(f.code, f.message) for f in findings[:3]])
    oracle.record("derive", "pair confirmed")


@given(st.data())
def test_derive(oracle: Reference, source: Source, data: st.DataObject) -> None:
    """(a)(b)(d)(e)(h) for every provided route from drawn or published sources."""
    raw = draw_source(oracle, source, data, "derive")
    targets = provided(source, raw)
    if not targets:
        oracle.record("derive", "no route for this edition")
        return
    target = data.draw(st.sampled_from(targets))
    day, program = data.draw(dates), data.draw(programs)
    doc = gaeb.Document(raw)
    try:
        result = doc.derive(target, day, program)
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        located([exc])
        oracle.record("derive", f"refused {exc.code}")
        return
    case = Derived(source, raw, target, day, program, result)
    repeatable(case)
    oracle.record("derive", "derived")
    # (d) Complete results are valid for the target phase.
    out = result.document.to_bytes()
    row = T.schema_of(source.xsd.parent.parent, out, source.version, target)
    valid = oracle.validate(row.xsd, out) is not None
    assert valid or result.open, (row.xsd, target)
    if not result.open:
        oracle.record("derive", "complete and valid")
        paired(oracle, doc, target, result)
    rules = T.expectation(source.phase, target)
    shape = T.shape(row.xsd)
    transferred(case, shape, rules)
    oracle.record("derive", "transferred")
    unrepresented(case, shape, rules)
    # Markup outside the GAEB element tree is not subject to the exchange
    # rules, so it is written or reported wherever it sits.
    hosts = [n for n in ET.fromstring(raw, PARSER).iter("*") if len(n)]
    foreign_markup(case, data.draw(st.sampled_from(hosts)))
    oracle.record("derive", "reported foreign markup")


# Caller content per follow-up phase: the open code it answers and the input.
Inputs = dict[str, dict[object, object]]
amounts = st.decimals(Decimal("0.01"), Decimal(9999), places=2)
percents = st.decimals(Decimal(-50), Decimal(50), places=2)
texts = st.text(
    st.characters(codec="ascii", categories=("L", "N")), min_size=1, max_size=12
)
bidders = st.builds(gaeb.Bidder, texts, texts, texts, texts)


class Starts:
    """Source elements by the line and column where their start tag begins."""

    def __init__(self, raw: bytes) -> None:
        normal = raw.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
        self.tree = ET.fromstring(normal, PARSER)
        starts: list[tuple[int, int]] = []
        parser = expat.ParserCreate()

        def start(*_: object) -> None:
            # Expat counts columns from zero; diagnostics from one.
            starts.append((parser.CurrentLineNumber, parser.CurrentColumnNumber + 1))

        parser.StartElementHandler = start
        parser.Parse(normal, True)  # noqa: FBT003 positional-only in typeshed
        self.at = dict(zip(starts, self.tree.iter("*"), strict=True))

    def element(self, line: int | None, column: int | None) -> ET._Element | None:
        if line is None:
            return None
        if column is not None and (line, column) in self.at:
            return self.at[line, column]
        return next((n for n in self.tree.iter("*") if n.sourceline == line), None)


def owner_id(node: ET._Element | None) -> str | None:
    for n in () if node is None else (node, *node.iterancestors()):
        if n.get("ID"):
            return n.get("ID")
    return None


class Api(NamedTuple):
    """The caller API of one follow-up phase and the open codes it answers."""

    prepare: str
    # Open code -> keyword of the caller content that answers it.
    codes: dict[str, str]
    # The pair check, where the documents define one.
    check: str | None = None
    # The API takes the target phase as first argument (X89 or X89B).
    phase: bool = False


PRICED = {"phase.price": "prices", "phase.markup": "markups"}
BILLED = {"phase.quantity": "quantities"}
BILLED = {"phase.quantity": "quantities"}
APIS = {
    "82": Api("prepare_estimate", {**PRICED, "phase.quantity": "quantities"}),
    "84": Api(
        "prepare_bid",
        {
            **PRICED,
            "phase.quantity": "quantities",
            "phase.complement": "complements",
            "phase.bidder": "bidder",
        },
        "check_bid",
    ),
    "84Z": Api(
        "prepare_time_bid",
        {
            **PRICED,
            "phase.percent": "percentages",
            "phase.time": "time",
            "phase.program-name": "program_name",
            "phase.bid-date": "bid_date",
            "phase.bidder": "bidder",
        },
        "check_time_bid",
    ),
    "89": Api("prepare_invoice", BILLED, "check_invoice", phase=True),
    "89B": Api("prepare_invoice", BILLED, "check_invoice", phase=True),
    "94": Api("prepare_order_reply", {"phase.price": "prices"}, "check_order"),
    "96": Api("prepare_purchase", {"phase.quantity": "quantities"}),
}
# Caller content given once per document rather than per entry.
SINGLE = frozenset({"bidder", "time", "program_name", "bid_date"})
times = st.times().map(lambda t: t.strftime("%H:%M:%S"))
order_prices = st.builds(gaeb.OrderPrice, net_price=amounts, offer_price=st.none())
VALUES: dict[str, st.SearchStrategy[object]] = {
    "bidder": bidders,
    "time": times,
    "bid_date": dates,
    "program_name": texts,
    "percentages": percents,
    "complements": texts,
}
# Answers the follow-up spells out at the answered entry.
SPELLED = frozenset({"prices", "quantities", "percentages"})


def content(target: str, name: str) -> st.SearchStrategy[object]:
    if name == "prices" and target == "94":
        return order_prices
    return VALUES.get(name, amounts)


def entry_key(name: str, node: ET._Element | None) -> object:
    """Per-entry content is keyed by the owning ID; complements also by label."""
    item = owner_id(node)
    if name == "complements" and node is not None:
        return (item, node.get("MarkLbl"))
    return item


def supply(
    model: object, target: str, day: str, program: str, inputs: Inputs
) -> gaeb.Derivation:
    api = APIS[target]
    arguments = {k: (v.get(None) if k in SINGLE else v) for k, v in inputs.items()}
    leading = (target, day, program) if api.phase else (day, program)
    result: gaeb.Derivation = getattr(model, api.prepare)(*leading, **arguments)
    return result


def spelled(result: gaeb.Derivation, inputs: Inputs) -> None:
    """(c) Supplied prices, quantities and percentages appear at their entry."""
    out = ET.fromstring(result.document.to_bytes(), PARSER)
    by_id = {n.get("ID"): n for n in out.iter("*") if n.get("ID")}
    for name in SPELLED & inputs.keys():
        for key, value in inputs[name].items():
            node = by_id.get(str(key))
            assert node is not None, key
            assert isinstance(value, Decimal), value
            texts = {c.text for c in node.iter("*")}
            assert format(value, "f") in texts, (name, key, value)


def answer(
    tree: Starts,
    target: str,
    fillable: list[gaeb.Diagnostic],
    inputs: Inputs,
    data: st.DataObject,
) -> list[gaeb.Diagnostic]:
    """Answer a drawn part of the open entries, or all of them."""
    codes = APIS[target].codes
    chosen = [o for o in fillable if data.draw(st.booleans())] or fillable
    for o in chosen:
        name = codes[o.code]
        key = (
            None if name in SINGLE else entry_key(name, tree.element(o.line, o.column))
        )
        inputs.setdefault(name, {})[key] = data.draw(content(target, name))
    return chosen


def entry_ids(
    entries: Sequence[gaeb.Diagnostic],
) -> set[tuple[str, int | None, int | None, str]]:
    return {(o.code, o.line, o.column, o.message) for o in entries}


@given(st.data())
def test_supply(oracle: Reference, source: Source, data: st.DataObject) -> None:
    """(c)(d)(f) Caller content fills the follow-up; what is missing stays open."""
    raw = draw_source(oracle, source, data, "supply")
    targets = [t for t in provided(source, raw) if t in APIS]
    if not targets:
        oracle.record("supply", "no caller content for this route")
        return
    target = data.draw(st.sampled_from(targets))
    doc = gaeb.Document(raw)
    tree = Starts(raw)
    day, program = data.draw(dates), data.draw(programs)
    inputs: Inputs = {}
    try:
        model = doc.model()
        result = supply(model, target, day, program, inputs)
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        oracle.record("supply", f"refused {exc.code}")
        return
    for _ in range(4):
        fillable = [o for o in result.open if o.code in APIS[target].codes]
        if not fillable:
            break
        chosen = answer(tree, target, fillable, inputs, data)
        try:
            result = supply(model, target, day, program, inputs)
        except gaeb.GaebError as exc:
            # The documents restrict some answers, e.g. no price for a
            # surcharge item; the caller is told why (located).
            located([exc])
            assert exc.message
            oracle.record("supply", f"answer refused {exc.code}")
            return
        after = entry_ids(result.open)
        assert not entry_ids(chosen) & after, entry_ids(chosen) & after
        # Unanswered entries stay open.
        rest = entry_ids(fillable) - entry_ids(chosen)
        assert rest <= after, rest - after
        if target != "94":
            spelled(result, inputs)
        oracle.record("supply", "answered")
    confirmed(oracle, source, raw, target, model, result)


def confirmed(
    oracle: Reference,
    source: Source,
    raw: bytes,
    target: str,
    model: object,
    result: gaeb.Derivation,
) -> None:
    """(d) Complete results are valid; (f) the pair check finds nothing."""
    opened(raw, result)
    assert result.document.phase == target
    out = result.document.to_bytes()
    row = T.schema_of(source.xsd.parent.parent, out, source.version, target)
    valid = oracle.validate(row.xsd, out) is not None
    assert valid or result.open, (row.xsd, target)
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record("supply", f"left open: {codes}")
        return
    oracle.record("supply", f"complete X{target}")
    check = APIS[target].check
    if check is not None:
        findings: list[gaeb.Diagnostic] = getattr(model, check)(result.document)
        assert not findings, [(f.code, f.message) for f in findings[:3]]
        oracle.record("supply", "pair confirmed")
    if target == "84":
        awarded(oracle, model, raw, result.document)


def awarded(oracle: Reference, model: object, raw: bytes, bid: gaeb.Document) -> None:
    """X83 + complete X84 -> X86: the award confirms the bid it takes over."""
    assert isinstance(model, gaeb.Award)
    try:
        contract = model.award_bid(
            bid,
            "2026-12-15",
            "verification",
            contract_number="C-7",
            contract_date="2026-12-15",
        )
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        located([exc])
        oracle.record("supply", f"award refused {exc.code}")
        return
    assert contract.document.phase == "86"
    # Open entries point into the invitation the award completes.
    opened(raw, contract)
    if contract.open:
        codes = ",".join(sorted({o.code for o in contract.open}))
        oracle.record("supply", f"award left open: {codes}")
        return
    findings = model.check_award(bid, contract.document)
    assert not findings, [(f.code, f.message) for f in findings[:3]]
    oracle.record("supply", "award confirmed")
