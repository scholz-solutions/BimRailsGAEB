"""Follow-up documents derived per the Fachdokumentationen (GAEB 3.1 §4.3, 3.2-3.4 §3.3).

Sources are drawn from the official XSD of each phase and confirmed by the
reference validator, or are publisher files. Expectations come from the
documents (``transitions.ROUTES`` and ``transitions.expectation``), the
target XSD and the reference validator, never from the library's output.
"""

from collections import Counter
from collections.abc import Iterator, Sequence
from copy import deepcopy
from datetime import date
from decimal import Decimal
from functools import cache, lru_cache
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import edits
import paths
import pytest
import transitions as T
import xmlschema
from canonical import same
from check import Reference, Source, located, lost_in, reference, render, schema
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
    "sustainability keys": ["bid carries the key", "valid bid"],
    "repeated OZ": ["bid refused", "repaired"],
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
    elif "invitation" in metafunc.fixturenames:
        # Only DA XML 3.4 knows sustainability indicators (§11).
        invitations = [
            p
            for p, r in zip(generated, rows, strict=True)
            if (r.version, r.phase) == ("3.4", "83")
        ]
        metafunc.parametrize("invitation", invitations, scope="module")
    elif "request_file" in metafunc.fixturenames:
        # Publisher files state a breakdown that defines the OZ of their positions.
        requests = [
            pytest.param(r, id=f"{r.path.parent.name}-{r.phase}-{r.path.name}")
            for r in inputs
            if r.phase == "83"
        ]
        metafunc.parametrize("request_file", requests, scope="module")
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
    return model, tuple(plans(model.elements["GAEB"]))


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
    root = ET.fromstring(raw, PARSER)
    paths.remove(root, [loss.path for loss in losses])
    return root


def lost(raw: bytes, losses: tuple[gaeb.Loss, ...]) -> None:
    """Each loss names source content by its path (Derivation.losses)."""
    root = ET.fromstring(raw, PARSER)
    seen: list[str] = []
    for loss in losses:
        assert loss.reason, loss
        assert lost_in(root, loss.path), loss
        # Each piece of content is reported once.
        assert not any(
            loss.path == before or loss.path.startswith(before + "/") for before in seen
        ), (seen, loss.path, loss.reason)
        seen.append(loss.path)


def opened(raw: bytes, result: gaeb.Derivation) -> None:
    source = Starts(raw)
    located(result.open)
    for e in result.open:
        assert e.message, e
        assert e.path is None or source.element(e.path) is not None, e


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
    source = Starts(raw)
    unique = T.identifiers(source.tree)
    found: Counter[T.Fact] = Counter()
    for o in result.open:
        if (node := source.element(o.path)) is not None:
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
    # Canonical XML 2.0 writes an empty element with a start and an end tag.
    spellings = [
        ET.tostring(node, method="c14n2")
        if isinstance(node.tag, str)
        else ET.tostring(node)
        for node in extra
    ]
    for node in reversed(extra):
        host.insert(0, node)
    # The comment has no place: it is not content and never reported.
    places = [paths.place(node) for node in extra[1:]]
    marked = ET.tostring(host.getroottree())
    result = gaeb.Document(marked).derive(case.target, case.day, case.program)
    written = result.document.to_bytes()
    for spelled, place in zip(spellings[1:], places, strict=True):
        # Each piece is either carried into the result or reported lost,
        # alone or with the element around it.
        reported = [
            loss
            for loss in result.losses
            if place == loss.path or place.startswith(loss.path + "/")
        ]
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
    """Source elements by the path a diagnostic names."""

    def __init__(self, raw: bytes) -> None:
        self.tree = ET.fromstring(raw, PARSER)

    def element(self, where: str | None) -> ET._Element | None:
        return paths.element(self.tree, where)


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
        key = None if name in SINGLE else entry_key(name, tree.element(o.path))
        inputs.setdefault(name, {})[key] = data.draw(content(target, name))
    return chosen


def entry_ids(
    entries: Sequence[gaeb.Diagnostic],
) -> set[tuple[str, str | None, str]]:
    return {(o.code, o.path, o.message) for o in entries}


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


# Characters XML escapes in attribute values, where tgSustainabilityIndicatorKey
# (a tgNormalizedString50) admits them.
keys = st.text(st.sampled_from(list("\"<&>'\tKé ")), min_size=1, max_size=50).filter(
    lambda key: key.strip(" ")
)


def with_indicator(raw: bytes, key: str) -> tuple[bytes, str] | None:
    """The invitation asking one item for the indicator `key`, and the item's ID."""
    tree = ET.fromstring(raw, PARSER)
    for old in tree.xpath(
        "//*[local-name()='Sustainability' or local-name()='CtlgSustainability']"
    ):
        old.getparent().remove(old)
    info = tree.find(".//{*}BoQInfo")
    item = next((i for i in tree.iter("{*}Item") if i.get("ID")), None)
    if info is None or item is None:
        return None
    namespace = ET.QName(tree).namespace
    entry = ET.Element(f"{{{namespace}}}CtlgSustainability", Key=key)
    ET.SubElement(entry, f"{{{namespace}}}IndicatorInfo")
    # tgBoQInfo: ..., Ctlg, CtlgSustainability, CostType, QtyDetermInfo.
    later = [c for c in info if ET.QName(c).localname in {"CostType", "QtyDetermInfo"}]
    if later:
        later[0].addprevious(entry)
    else:
        info.append(entry)
    # tgItem ends with Sustainability.
    wanted = ET.SubElement(item, f"{{{namespace}}}Sustainability")
    ET.SubElement(wanted, f"{{{namespace}}}Indicator", Key=key)
    return ET.tostring(tree), item.get("ID", "")


@given(st.data())
def test_sustainability_keys(
    oracle: Reference, invitation: Source, data: st.DataObject
) -> None:
    """A bid answers an indicator whose key needs escaping; the bid is valid XML
    of its XSD and carries the key unchanged (GAEB 3.4 §11.1.2)."""
    prop = "sustainability keys"
    key = data.draw(keys)
    planted = with_indicator(draw_source(oracle, invitation, data, prop), key)
    if planted is None:
        reject()
    raw, item = planted
    if oracle.validate(invitation.xsd, raw) is None:
        reject()
    tree = Starts(raw)
    doc = gaeb.Document(raw)
    value = data.draw(amounts)
    inputs: Inputs = {"sustainability": {(item, key): gaeb.Indicator(value, unit="kg")}}
    day, program = data.draw(dates), data.draw(programs)
    try:
        model = doc.model()
        result = supply(model, "84", day, program, inputs)
        for _ in range(8):
            fillable = [o for o in result.open if o.code in APIS["84"].codes]
            if not fillable:
                break
            for o in fillable:
                name = APIS["84"].codes[o.code]
                at = None if name in SINGLE else entry_key(name, tree.element(o.path))
                inputs.setdefault(name, {})[at] = data.draw(content("84", name))
            result = supply(model, "84", day, program, inputs)
    except gaeb.GaebError as exc:
        # Drawn bills may be ones no bid can answer (e.g. duplicate OZ).
        assert not exc.code.startswith(("xml.", "xsd.")), exc.message
        oracle.record(prop, f"refused {exc.code}")
        return
    out = result.document.to_bytes()
    answered = [
        i
        for i in ET.fromstring(out, PARSER).iter("{*}Indicator")
        if owner_id(i) == item
    ]
    # The parser normalizes a literal tab; the written one is a reference.
    assert [i.get("Key") for i in answered] == [key], (key, out[:200])
    assert [i.get("Value") for i in answered] == [format(value, "f")]
    oracle.record(prop, "bid carries the key")
    row = T.schema_of(invitation.xsd.parent.parent, out, invitation.version, "84")
    valid = oracle.validate(row.xsd, out) is not None
    assert valid or result.open, (row.xsd, key)
    oracle.record(prop, "valid bid" if valid else "left open")


@given(st.data())
def test_repeated_oz(
    oracle: Reference, request_file: Original, data: st.DataObject
) -> None:
    """A request that uses an OZ twice is read and reported, takes no bid, and
    is repaired by renumbering (GAEB 3.1 §2.7.2.1, 3.2 to 3.4 §4.2.1; K9)."""
    prop = "repeated OZ"
    raw = draw_source(oracle, request_file, data, prop)
    tree = ET.fromstring(raw, PARSER)
    if edits.repeated(tree):
        reject()
    # Only where the breakdown of the bill defines the OZ of the position.
    found = [
        p
        for p in edits.positions(tree)
        if p.get("RNoPart") and p.get("ID") and edits.oz(p) is not None
    ]
    if not found:
        reject()
    first = data.draw(st.sampled_from(found))
    # A copy with IDs of its own is a second position with the same OZ.
    second = deepcopy(first)
    for node in second.iter("*"):
        if node.get("ID"):
            node.set("ID", f"{node.get('ID')}-copy")
    # At the end of its list, a number above all others keeps the ascending
    # order that the same sections demand.
    siblings = first.getparent()
    assert siblings is not None
    siblings.append(second)
    taken = sorted(str(n.get("RNoPart")) for n in siblings if n.get("RNoPart"))
    width = len(str(first.get("RNoPart")))
    free = (str(i).zfill(width) for i in range(1, 10**width))
    number = next((n for n in free if n > taken[-1]), None)
    if number is None:
        reject()
    ident = str(second.get("ID"))
    doc = gaeb.Document(ET.tostring(tree))
    if "oz.duplicate" in {d.code for d in gaeb.Document(raw).check_rules()}:
        reject()
    assert "oz.duplicate" in {d.code for d in doc.check_rules()}
    model = doc.model()
    assert isinstance(model, gaeb.Award)
    with pytest.raises(gaeb.GaebError) as refused:
        doc.derive("84", "2026-01-01", "verification")
    assert refused.value.code == "gaeb.duplicate", refused.value
    oracle.record(prop, "bid refused")
    editor = model.editor(schema(request_file.xsd))
    try:
        editor.renumber(ident, number=number, index=second.get("RNoIndex"))
    except gaeb.GaebError as exc:
        # The drawn bill breaks another rule that renumbering one position
        # cannot repair.
        assert exc.code != "gaeb.duplicate", exc
        oracle.record(prop, f"edit refused {exc.code}")
        return
    repaired = editor.document()
    assert "oz.duplicate" not in {d.code for d in repaired.check_rules()}
    second.set("RNoPart", number)
    assert same(bytes(repaired.to_bytes()), ET.tostring(tree))
    oracle.record(prop, "repaired")
