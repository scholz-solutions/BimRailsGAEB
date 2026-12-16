"""K7, K10: X81 -> X82 cost estimates with lot groups (GAEB 3.2-3.4 §3.3, §2.1.2).

The X81 is drawn from the official XSD or taken from a publisher. Its first
breakdown level becomes a lot level and a lot group names a drawn set of
its lots (tgLotGrp, GAEB 3.2-3.4 §4.6.9); the reference validator must
accept the result. The caller then answers every open entry. Lot nets come
from ``invoices.py`` arithmetic in Python's decimal on the X82's own unit
prices and quantities (caller content or the X81's), never from a library
total: a lot group totals the nets of its lots (§2.1.2).
"""

from collections.abc import Iterator
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import invoices
import pytest
import transitions as T
from check import Reference, Source, reference
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry, entries
from rule_violations import Context, kid, kids, levels
from test_invoices import own_row
from test_transitions import (
    APIS,
    Inputs,
    Starts,
    answer,
    dates,
    draw_source,
    programs,
    provided,
    published,
    supply,
)

PARSER = ET.XMLParser(no_network=True, resolve_entities=False)
PROP = "estimate"
REQUIRED = {PROP: ["complete X82", "compared lot group totals"]}


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "draft" not in metafunc.fixturenames:
        return
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    generated = [
        pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}")
        for r in entries(files)
        if r.phase == "81"
    ]
    originals = [
        pytest.param(r, id=f"{r.path.parent.name}-{r.path.name}")
        for r in published(files)
        if r.phase == "81"
    ]
    metafunc.parametrize("draft", generated + originals, scope="module")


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


def lots(ctx: Context, tree: ET._Element) -> bool:
    """Make the first category level a lot level and group a drawn set of lots."""
    bill = tree.find("{*}Award/{*}BoQ")
    info = None if bill is None else kid(bill, "BoQInfo")
    body = None if bill is None else kid(bill, "BoQBody")
    if bill is None or info is None or body is None:
        return False
    found = levels(info)
    members = [c for c in kids(body, "BoQCtgy") if c.get("ID")]
    if not found or found[0][1] not in {"BoQLevel", "Lot"} or not members:
        return False
    if not ctx.allows(bill, "LotGrp"):
        return False
    type_node = kid(found[0][0], "Type")
    assert type_node is not None
    type_node.text = "Lot"
    for old in kids(bill, "LotGrp"):
        bill.remove(old)
    chosen = ctx.draw(st.lists(st.sampled_from(members), min_size=1, unique=True))
    group = ctx.insert(bill, ctx.build(bill, "LotGrp"))
    for link in kids(group, "RefLotNo"):
        group.remove(link)
    anchor = kid(group, "LotGrNo")
    assert anchor is not None
    for lot in reversed(chosen):
        link = ctx.build(group, "RefLotNo")
        link.set("IDRef", str(lot.get("ID")))
        anchor.addnext(link)
    for totals in kids(group, "Totals"):
        group.remove(totals)
    return True


def choice(node: ET._Element) -> bool:
    """3.2-3.4 §§4.5.2-3: an excluded alternative or a cancelled entry."""
    accepted = node.findtext("{*}Accepted")
    serial = node.findtext("{*}ALNSerNo") or node.findtext("{*}ALNBSerNo")
    return (
        accepted == "BasReject"
        or (bool(serial) and int(serial or 0) != 0 and accepted != "AltAccept")
        or node.findtext("{*}NotAppl") == "Yes"
        or node.findtext("{*}NotApplBoQ") == "Yes"
    )


class Estimate(invoices.Recompute):
    """Lot nets of an X82: excluded entries count zero (§§4.5.2-3)."""

    def __init__(self, x82: ET._Element) -> None:
        quantities = {}
        for item in x82.iter("{*}Item"):
            qty = invoices.value(item, "Qty")
            if qty is None and item.findtext("{*}LumpSumItem") == "Yes":
                qty = Decimal(1)
            if item.get("ID") and qty is not None:
                quantities[str(item.get("ID"))] = qty
        super().__init__(x82, quantities, invoices.Expected())
        self.top: ET._Element | None = None

    def item(self, node: ET._Element) -> Decimal | None:
        if choice(node) or node.findtext("{*}Provis") == "WithoutTotal":
            self.out.amounts[node.get("ID") or ""] = Decimal(0)
            return Decimal(0)
        return super().item(node)

    def section(self, node: ET._Element) -> Decimal | None:
        net = super().section(node)
        if node is not self.top and choice(node):
            return Decimal(0)
        return net

    def net(self, lot: ET._Element) -> Decimal | None:
        self.top = lot
        return self.section(lot)


def compared(oracle: Reference, out: bytes) -> None:
    """§2.1.2: each lot group states the sum of its lots' nets."""
    tree = ET.fromstring(out, PARSER)
    by_id = {n.get("ID"): n for n in tree.iter("{*}BoQCtgy")}
    for group in tree.iter("{*}LotGrp"):
        nets = [
            Estimate(tree).net(by_id[link.get("IDRef")])
            for link in kids(group, "RefLotNo")
        ]
        stated = invoices.value(kid(group, "Totals"), "Total")
        if any(n is None for n in nets):
            oracle.record(PROP, "lot nets undetermined")
            continue
        expected = sum((n for n in nets if n is not None), Decimal(0))
        assert stated == expected, (group.get("ID"), stated, expected)
        oracle.record(PROP, "compared lot group totals")


@given(st.data())
def test_estimate(oracle: Reference, draft: Source, data: st.DataObject) -> None:
    """X81 with a lot group -> complete X82: valid, lot group totals the lot nets."""
    raw = draw_source(oracle, draft, data, PROP)
    if "82" not in provided(draft, raw):
        oracle.record(PROP, "no X82 in this edition")
        return
    own: Entry = own_row(draft)
    tree = ET.fromstring(raw, PARSER)
    if not lots(Context(own, data.draw), tree):
        oracle.record(PROP, "no category level to divide into lots")
        return
    raw = ET.tostring(tree, pretty_print=True)
    if oracle.validate(own.xsd, raw) is None:
        oracle.record(PROP, "lot group rejected by System.Xml")
        return
    model = gaeb.Document(raw).model()
    assert isinstance(model, gaeb.Award)
    day, program = data.draw(dates), data.draw(programs)
    inputs: Inputs = {}
    starts = Starts(raw)
    try:
        result = supply(model, "82", day, program, inputs)
        for _ in range(4):
            fillable = [o for o in result.open if o.code in APIS["82"].codes]
            if not fillable:
                break
            answer(starts, "82", fillable, inputs, data)
            result = supply(model, "82", day, program, inputs)
    except gaeb.GaebError as exc:
        assert exc.code != "phase.transition", exc.message
        oracle.record(PROP, f"refused {exc.code}")
        return
    if result.open:
        codes = ",".join(sorted({o.code for o in result.open}))
        oracle.record(PROP, f"left open: {codes}")
        return
    out = result.document.to_bytes()
    target = T.schema_of(own.xsd.parent.parent, out, own.version, "82")
    assert oracle.validate(target.xsd, out) is not None, target.xsd
    oracle.record(PROP, "complete X82")
    compared(oracle, out)
