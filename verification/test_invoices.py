"""K4, K6, K7, K10: invoices billed on a contract (GAEB 3.2 §8.4, 3.3/3.4 §8).

No foreign X89 or X89B exists (DECISIONS.md). The contracts are X86 drawn
from the official XSD and confirmed by the reference validator, and the
publishers' X86. The caller answers every open quantity with a drawn BillQty
and supplies the invoice details as an X89 or X89B drawn from the target XSD
without its BoQ. Expected amounts come from ``invoices.py`` (Python decimal
on the contract's terms), expected findings from the rule texts, applied
with lxml. The library's output is never the expectation.
"""

from collections import Counter
from collections.abc import Callable, Iterator
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import invoices
import pytest
import rule_violations as violations
import transitions as T
from check import Reference, Source, located, reference, render
from generate import plans, present
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry, entries
from rule_violations import Context, Node, kid, local
from test_transitions import Starts, dates, draw_source, programs, provided, published

PARSER = ET.XMLParser(remove_blank_text=True, no_network=True, resolve_entities=False)
PHASES = ("89", "89B")
REQUIRED = {
    "invoice": [
        "complete X89",
        "complete X89B",
        "compared amounts",
        "compared markups",
        "compared discounted totals",
        "compared listed shares",
        *(
            f"detected {name}"
            for name in ("amount", "total", "discount", "approval", "image")
        ),
        "sub-description not billed",
    ],
}


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "contract" not in metafunc.fixturenames:
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}")
        for r in entries(files)
        if r.phase == "86"
    ]
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.path.name}")
        for r in published(files)
        if r.phase == "86"
    ]
    metafunc.parametrize("contract", generated + originals, scope="module")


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
    for prop, wanted in REQUIRED.items():
        missing = [o for o in wanted if not validator.outcomes[prop, o]]
        if missing:
            problems.append(f"{prop}: never {', '.join(missing)}")
    if problems:
        pytest.fail("Properties without effect:\n" + "\n".join(problems))


@cache
def detail_pool(row: Entry) -> tuple[bytes, ...]:
    """Invoices drawn from the target XSD, one per branch plan."""
    model = violations.model(row.xsd)
    entry = model.elements["GAEB"]
    return tuple(
        ET.tostring(render(row, entry, sample, violations.first))
        for sample in plans(model, entry)
    )


class Pools(dict[Path, tuple[bytes, ...]]):
    """Invoice details per target XSD; a short repr keeps failure reports small."""

    def __repr__(self) -> str:
        return f"Pools({len(self)} schemas)"


@pytest.fixture(scope="module")
def pools(contract: Source) -> Pools:
    """Rendered outside the property: values come from a nested search."""
    files = contract.xsd.parent.parent
    return Pools(
        (r.xsd, detail_pool(r))
        for r in entries(files)
        if r.version == contract.version and r.phase in PHASES
    )


def draw_details(
    oracle: Reference, pool: tuple[bytes, ...], row: Entry, data: st.DataObject
) -> gaeb.Document:
    """Schema-valid invoice details of the target phase, without the BoQ."""
    raw = pool[data.draw(st.integers(0, len(pool) - 1))]
    assert oracle.validate(row.xsd, raw) is not None, row
    tree = ET.fromstring(raw, PARSER)
    for bill in tree.findall("{*}Invoice/{*}BoQ"):
        present(tree.find("{*}Invoice")).remove(bill)
    return gaeb.Document(ET.tostring(tree))


def lump(item: Node) -> bool:
    return item.findtext("{*}LumpSumItem") == "Yes"


def billed(item: Node) -> st.SearchStrategy[Decimal]:
    """A BillQty (tgDecimal_11_3); at most one for a lump sum (§4.5.1)."""
    top = Decimal(1) if lump(item) else Decimal("9999.999")
    return st.decimals(Decimal(0), top, places=3)


def sections(item: Node) -> list[Node]:
    return [item, *item.iterancestors("{*}BoQCtgy")]


def excluded(item: Node) -> bool:
    """Not billed by the rule text (3.2 §8.4.8-9, 3.3/3.4 §§8.1.3.7-8)."""
    return any(
        n.findtext("{*}NotAppl") == "Yes"
        or n.findtext("{*}NotApplBoQ") == "Yes"
        or (n.find("{*}CONo") is not None and n.findtext("{*}COStatus") != "Approved")
        for n in sections(item)
    )


CHOICES = ("Provis", "ALNGroupNo", "ALNSerNo", "Accepted", "ALNBGroupNo", "ALNBSerNo")


def plain(item: Node) -> bool:
    """A contract position without a choice left to the award (§§4.5.2-3)."""
    return not excluded(item) and not any(
        n.find(f"{{*}}{name}") is not None for n in sections(item) for name in CHOICES
    )


def asked(raw: bytes, draft: gaeb.Derivation) -> list[Node]:
    """The items whose billed quantity the derivation asks the caller for."""
    starts = Starts(raw)
    nodes = [
        starts.element(o.line, o.column)
        for o in draft.open
        if o.code == "phase.quantity"
    ]
    assert all(n is not None and local(n) == "Item" for n in nodes), nodes
    found = [n for n in nodes if n is not None]
    assert not [n for n in found if excluded(n)], "asks for an excluded position"
    positions = [
        i for i in starts.tree.iter("{*}Item") if local(i.getparent()) == "Itemlist"
    ]
    missing = [i.get("ID") for i in positions if plain(i) and i not in found]
    assert not missing, ("billable positions not asked for", missing[:5])
    return found


LIMIT = Decimal(10) ** 11


def bound(contract: Node, quantities: dict[str, Decimal]) -> Decimal:
    """An upper bound of the bill total: items plus every markup on all of them."""
    items = Decimal(0)
    for node in contract.iter("{*}Item"):
        price = invoices.value(node, "UP")
        quantity = quantities.get(node.get("ID") or "")
        if price is not None and quantity is not None:
            items += abs(price * quantity)
    rates = sum(
        (
            abs(invoices.value(m, "Markup") or Decimal(0))
            for m in contract.iter("{*}MarkupItem")
        ),
        Decimal(0),
    )
    return items * (1 + rates / 100)


def totals_of(node: Node) -> Node | None:
    holder = node.find("{*}BoQInfo") if local(node) == "BoQ" else node
    return None if holder is None else holder.find("{*}Totals")


def compared(
    oracle: Reference,
    contract: Node,
    result: gaeb.Derivation,
    quantities: dict[str, Decimal],
) -> None:
    """(K10) Amounts in the invoice and its lines equal the recomputation."""
    out = ET.fromstring(result.document.to_bytes(), PARSER)
    expected = invoices.expected(contract, out, quantities)
    by_id = {n.get("ID"): n for n in out.iter("*") if n.get("ID")}
    invoice = result.document.model()
    assert isinstance(invoice, gaeb.Invoice)
    lines = {line.id: line.total for line in invoice.lines}
    for ident, amount in expected.amounts.items():
        stated = invoices.value(by_id[ident], "IT")
        assert stated == amount, (ident, stated, amount)
        assert lines[ident] == amount, (ident, lines[ident], amount)
    for ident, basis in expected.bases.items():
        stated = invoices.value(by_id[ident], "ITMarkup")
        assert stated == basis, (ident, stated, basis)
        if (
            contract.find(f".//*[@ID='{ident}']/{{*}}MarkupSubQty/{{*}}SubQty")
            is not None
        ):
            oracle.record("invoice", "compared listed shares")
    for ident, total in expected.totals.items():
        stated = invoices.value(totals_of(by_id[ident]), "Total")
        assert stated == total, (ident, stated, total)
    for ident, net in expected.nets.items():
        stated = invoices.value(totals_of(by_id[ident]), "TotAfterDisc")
        assert stated == net, (ident, stated, net)
    if expected.amounts:
        oracle.record("invoice", "compared amounts")
    if expected.bases:
        oracle.record("invoice", "compared markups")
    if expected.nets:
        oracle.record("invoice", "compared discounted totals")
    if expected.undetermined:
        oracle.record("invoice", "lines without contract terms")


def own_row(contract: Source) -> Entry:
    """The entry schema the contract was drawn from or selected by."""
    if isinstance(contract, Entry):
        return contract
    files = contract.xsd.parent.parent
    return next(
        r for r in entries(files) if r.xsd == contract.xsd and r.phase == contract.phase
    )


def listed_share(ctx: Context, contract: Node) -> bool:
    """3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 MarkupItem 3-4: a ListInSubQty markup.

    An existing markup of the contract is turned into a markup on a drawn
    share (SubQty) of a priced position; the rest of the contract is kept.
    """
    markups = [m for m in contract.iter("{*}MarkupItem") if plain(m) and m.get("ID")]
    priced_items = [
        i
        for i in contract.iter("{*}Item")
        if plain(i)
        and i.get("ID")
        and (invoices.value(i, "Qty") or 0) > 0
        and invoices.value(i, "UP") is not None
    ]
    if not markups or not priced_items:
        return False
    markup = ctx.draw(st.sampled_from(markups))
    item = ctx.draw(st.sampled_from(priced_items))
    whole = invoices.value(item, "Qty")
    assert whole is not None
    for old in markup.findall("{*}MarkupSubQty"):
        markup.remove(old)
    ctx.ensure(markup, "MarkupType", "ListInSubQty")
    entry = ctx.insert(markup, ctx.build(markup, "MarkupSubQty"))
    ref = kid(entry, "RefItem")
    assert ref is not None
    ref.set("IDRef", str(item.get("ID")))
    share = ctx.draw(st.decimals(Decimal("0.001"), whole, places=3))
    ctx.ensure(entry, "SubQty", str(share))
    return True


def approval(ctx: Context, item: Node) -> Node | None:
    """3.2 §8.4.9, 3.3/3.4 §§8.1.3.8, 8.2.2.8: a supplement without COStatus Approved."""
    # tgCONo: 0 is the main contract and 999 the entire order.
    ctx.ensure(item, "CONo", str(ctx.draw(st.integers(1, 998))))
    status = ctx.ensure(item, "COStatus")
    others = [v for v in ctx.enum(status) if v != "Approved"]
    status.text = ctx.draw(st.sampled_from(others))
    return item


def sub_description(ctx: Context, item: Node) -> Node | None:
    """3.2 §8.4.11, 3.3/3.4 §§8.1.3.10, 8.2.2.10: a priced sub-description.

    The item becomes a lead description (SumDescr) with one more
    sub-description that states a quantity and a unit price.
    """
    if not ctx.allows(item, "SubDescr"):
        return None
    ctx.ensure(item, "SumDescr", "Yes")
    # After the existing sub-descriptions, numbered on from them.
    existing = [c for c in item if isinstance(c.tag, str) and local(c) == "SubDescr"]
    sub = ctx.build(item, "SubDescr")
    if existing:
        existing[-1].addnext(sub)
    else:
        ctx.insert(item, sub)
    number = kid(sub, "SubDNo")
    if number is not None:
        number.text = str(len(existing) + 1)
    for name in ("Qty", "UP"):
        if ctx.allows(sub, name):
            amount = ctx.draw(st.decimals(Decimal(1), Decimal(999), places=3))
            ctx.ensure(sub, name, str(amount))
    return item


def priced(root: Node) -> list[Node]:
    return [i for i in violations.items(root) if kid(i, "IT") is not None]


class Mutation(NamedTuple):
    """A violation of one requirement and the codes its text implies."""

    sites: Callable[[Node], list[Node]]
    apply: Callable[[Context, Node], Node | None]
    # The rule the change breaks, found within the anchor by both checks.
    code: str | None
    # Codes the same change necessarily breaks elsewhere: an amount enters
    # the sums and discounted sums above it (§2.1.2) and a markup basis.
    also: frozenset[str] = frozenset()
    # Further codes of the pair check (K6) within the anchor.
    pair: frozenset[str] = frozenset()


SUMS = frozenset({"invoice.total", "invoice.discount", "invoice.markup-base"})
MUTATIONS = {
    "amount": Mutation(
        violations.CASES["invoice.amount"].sites,
        violations.CASES["invoice.amount"].mutate,
        "invoice.amount",
        SUMS,
    ),
    "total": Mutation(
        violations.CASES["invoice.total"].sites,
        violations.CASES["invoice.total"].mutate,
        "invoice.total",
    ),
    "discount": Mutation(
        violations.CASES["invoice.discount"].sites,
        violations.CASES["invoice.discount"].mutate,
        "invoice.discount",
    ),
    # The contract has no such supplement: the pair check also reports it.
    "approval": Mutation(
        priced, approval, "invoice.approval", pair=frozenset({"invoice.change"})
    ),
    "sub-description": Mutation(priced, sub_description, None),
    # 3.2 §8.3: only the 3.2 X89 forbids images, and only by its text.
    "image": Mutation(
        lambda root: (
            violations.CASES["invoice.image"].sites(root)
            if (ET.QName(root).namespace or "").endswith("/3.2")
            else []
        ),
        violations.CASES["invoice.image"].mutate,
        "invoice.image",
    ),
}


def span(node: Node) -> range:
    lines = [n.sourceline for n in node.iter() if n.sourceline]
    return range(min(lines), max(lines) + 1)


def normalized(raw: bytes) -> bytes:
    tree = ET.fromstring(raw, PARSER)
    return ET.tostring(tree, pretty_print=True, xml_declaration=True, encoding="utf-8")


def line_totals(doc: gaeb.Document) -> list[tuple[str | None, Decimal | None]]:
    invoice = doc.model()
    assert isinstance(invoice, gaeb.Invoice)
    return [(line.id, line.total) for line in invoice.lines]


def codes(findings: list[gaeb.Diagnostic]) -> Counter[str]:
    return Counter(d.code for d in findings)


def mutated(
    oracle: Reference,
    model: gaeb.Award,
    row: Entry,
    invoice: bytes,
    data: st.DataObject,
) -> None:
    """(K4, K6) Each violation the invoice admits, at a drawn site."""
    twin = normalized(invoice)
    before = gaeb.Document(twin)
    pair = model.check_invoice(before)
    assert not pair, [(d.code, d.message) for d in pair[:3]]
    for name, mutation in MUTATIONS.items():
        tree = ET.fromstring(twin, PARSER)
        if mutation.sites(tree):
            mutant(oracle, model, row, before, (name, mutation), tree, data)


def mutant(
    oracle: Reference,
    model: gaeb.Award,
    row: Entry,
    before: gaeb.Document,
    case: tuple[str, Mutation],
    tree: Node,
    data: st.DataObject,
) -> None:
    """(K4, K6) The violation is reported with its rule within the anchor."""
    name, mutation = case
    ctx = Context(row, data.draw)
    anchor = mutation.apply(ctx, data.draw(st.sampled_from(mutation.sites(tree))))
    if anchor is None:
        oracle.record("invoice", f"{name} not applicable")
        return
    path = tree.getroottree().getpath(anchor)
    raw = normalized(ET.tostring(tree))
    assert oracle.validate(row.xsd, raw) is not None, (name, row.xsd)
    lines = span(ET.fromstring(raw, PARSER).getroottree().xpath(path)[0])
    doc = gaeb.Document(raw)
    before_rules = before.check_rules()
    after_rules = doc.check_rules()
    after_pair = model.check_invoice(doc)
    located(after_rules)
    located(after_pair)
    new_rules = codes(after_rules) - codes(before_rules)
    new_pair = codes(after_pair)
    if mutation.code is None:
        # Not billed: no amount, sum or pair finding, and the same line totals.
        assert not [c for c in new_rules if c.startswith("invoice.")], new_rules
        assert not new_pair, new_pair
        assert line_totals(doc) == line_totals(before)
        oracle.record("invoice", f"{name} not billed")
        return
    wanted = {mutation.code}
    for findings, extra in ((after_rules, set()), (after_pair, mutation.pair)):
        at = {d.code for d in findings if d.line in lines}
        assert wanted | extra <= at, (name, path, sorted(at), codes(findings))
    allowed = wanted | mutation.also
    assert set(new_rules) <= allowed, (name, new_rules)
    assert set(new_pair) <= allowed | mutation.pair, (name, new_pair)
    oracle.record("invoice", f"detected {name}")


@given(st.data())
def test_invoice(
    oracle: Reference,
    contract: Source,
    pools: Pools,
    data: st.DataObject,
) -> None:
    """X86 -> X89/X89B with every billed quantity: valid, confirmed, exact, checked."""
    raw = draw_source(oracle, contract, data, "invoice")
    if data.draw(st.booleans()):
        tree = ET.fromstring(raw, PARSER)
        own = own_row(contract)
        if listed_share(Context(own, data.draw), tree):
            listed = ET.tostring(tree, pretty_print=True)
            if oracle.validate(own.xsd, listed) is not None:
                raw = listed
                oracle.record("invoice", "contract with a listed share")
    phases = [t for t in provided(contract, raw) if t in PHASES]
    if not phases:
        oracle.record("invoice", "no invoice phase in this edition")
        return
    phase = data.draw(st.sampled_from(phases))
    row = T.schema_of(contract.xsd.parent.parent, raw, contract.version, phase)
    details = draw_details(oracle, pools[row.xsd], row, data)
    day, program = data.draw(dates), data.draw(programs)
    model = gaeb.Document(raw).model()
    assert isinstance(model, gaeb.Award)
    try:
        draft = model.prepare_invoice(phase, day, program, details=details)
    except gaeb.GaebError as exc:
        # E.g. positions without a unique ID (3.2 §8.4.3, 3.3/3.4 §8.1.3.2).
        assert exc.code != "phase.transition", exc.message
        located([exc])
        oracle.record("invoice", f"refused {exc.code}")
        return
    items = asked(raw, draft)
    quantities = {str(i.get("ID")): data.draw(billed(i)) for i in items}
    try:
        result = model.prepare_invoice(
            phase, day, program, quantities=quantities, details=details
        )
    except gaeb.GaebError as exc:
        # §2.1.2: an amount has at most 11 integer digits.
        located([exc])
        assert exc.code == "phase.input", exc.message
        assert bound(ET.fromstring(raw, PARSER), quantities) >= LIMIT, exc.message
        oracle.record("invoice", "refused amounts beyond 11 digits")
        return
    assert not [o for o in result.open if o.code == "phase.quantity"]
    if result.open:
        found = ",".join(sorted({o.code for o in result.open}))
        oracle.record("invoice", f"left open: {found}")
        return
    out = result.document.to_bytes()
    assert oracle.validate(row.xsd, out) is not None, (
        row.xsd,
        [
            (e.line, e.message)
            for e in gaeb.Schema(row.xsd).validate(result.document)[:3]
        ],
    )
    oracle.record("invoice", f"complete X{phase}")
    findings = model.check_invoice(result.document)
    assert not findings, [(f.code, f.message) for f in findings[:3]]
    rules = [d for d in result.document.check_rules() if d.code.startswith("invoice.")]
    assert not rules, [(f.code, f.message) for f in rules[:3]]
    compared(oracle, ET.fromstring(raw, PARSER), result, quantities)
    mutated(oracle, model, row, out, data)
