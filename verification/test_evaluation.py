"""K10: totals, price comparisons and differences against independent results."""

from collections import Counter
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import changes
import comparison
import prices
import printouts
import pytest
from check import Reference, Source
from foreign import select
from generate import Draw
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import Pair, by_number, published_pairs, relabel

# The session fixtures of the profile properties.
from profiles import entries
from test_profiles import draw_input, oracle, published, root

__all__ = ["oracle", "root"]


@cache
def bid_pairs(files: Path) -> list[Pair]:
    return [p for p in published_pairs(files, published(files)) if p.kind == "bid"]


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    files = metafunc.config.getoption("gaeb_data").resolve() / "files"
    if "bids" in metafunc.fixturenames:
        metafunc.parametrize(
            "bids", [pytest.param(p, id=p.name) for p in bid_pairs(files)]
        )
    if "source" in metafunc.fixturenames:
        metafunc.parametrize(
            "source",
            [
                pytest.param(r, id=f"{r.xsd.parent.name}-{r.xsd.stem}-X{r.phase}")
                for r in entries(files)
            ]
            + [
                pytest.param(r, id=f"{r.path.parent.name}-{r.phase}-{r.path.name}")
                for r in published(files)
            ],
            scope="module",
        )
    if "printout" in metafunc.fixturenames:
        metafunc.parametrize(
            "printout",
            [pytest.param(p, id=Path(p.pdf).name) for p in printouts.PRINTOUTS],
        )


def parse(path: Path) -> ET._ElementTree:
    return ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))


def contract(files: Path, tree: ET._ElementTree, draw: Draw) -> gaeb.Award:
    """The contract with withheld results."""
    return prices.award(gaeb.Document(prices.masked(tree, draw)))


class Figures(NamedTuple):
    """Library results by category and item ID, and the bill's net and gross."""

    sections: dict[str, Decimal | None]
    items: dict[str, Decimal | None]
    totals: set[Decimal | None]


def quantified(files: Path, printout: printouts.Printout) -> ET._ElementTree:
    """An offer as the contract it would become, with the request's terms.

    The offer leaves out what the request fixes, such as Qty, QU, Provis, the
    alternative group or the markup type (GAEB 3.3 §11.2.3); the contract
    carries both, and its sums follow the offer's rules (GAEB 3.3 §4.6.17).
    """
    tree = parse(files / printout.bill)
    if printout.request is None:
        return tree
    request = by_number(parse(files / printout.request))
    for number, item in by_number(tree).items():
        source = request.get(number)
        if source is None:
            continue
        present = {ET.QName(n).localname for n in item}
        terms = []
        for node in source:
            name = ET.QName(node).localname
            if name in ("UP", "Description"):
                break
            if name not in present:
                terms.append(node)
        for position, node in enumerate(terms):
            field = item.makeelement(
                f"{{{ET.QName(item).namespace}}}{ET.QName(node).localname}"
            )
            field.text = node.text
            item.insert(position, field)
    version = str(tree.findtext("{*}GAEBInfo/{*}Version"))
    target = select(files, version, "86")
    assert target is not None
    return relabel(tree, target.namespace, "86")


def awarded(files: Path, printout: printouts.Printout, draw: Draw) -> Figures:
    model = contract(files, quantified(files, printout), draw)
    (bill,) = model.bill_totals()
    return Figures(
        dict(model.contract_amounts()),
        dict(model.item_amounts()),
        {bill.net, bill.gross},
    )


def undiscounted(tree: ET._ElementTree, figures: Figures) -> dict[str, Decimal]:
    """Category sums before the category's own discount (GAEB 3.2 §4.6.16,
    3.3/3.4 §4.6.17): the rounded amounts of its active contents."""
    found: dict[str, Decimal] = {}
    for node in tree.iter("{*}BoQCtgy"):
        body = node.find("{*}BoQBody")
        if body is None:
            continue
        parts = [
            figures.sections.get(str(c.get("ID")))
            for c in body.iterfind("{*}BoQCtgy")
            if prices.active(c)
        ] + [
            figures.items.get(str(i.get("ID")))
            for i in body.iterfind("{*}Itemlist/{*}Item")
            if prices.active(i)
        ]
        known = [p for p in parts if p is not None]
        if known and len(known) == len(parts):
            found[str(node.get("ID"))] = sum(known, Decimal(0))
    return found


@given(st.data())
def test_printouts(
    oracle: Reference, root: Path, printout: printouts.Printout, data: st.DataObject
) -> None:
    files = root / "files"
    pdf = files / printout.pdf
    tree = parse(files / printout.bill)
    figures = awarded(files, printout, data.draw)
    printed = list(printouts.totals(pdf))
    assert printed
    for value in printed:
        assert value in figures.totals, (value, figures.totals)
    counts = Counter(totals=len(printed))
    before = undiscounted(tree, figures)
    for key, value in printouts.sums(pdf, tree, prefix=printout.prefix):
        # Programs print a category either before or after its own discount.
        assert value in {figures.sections.get(key), before.get(key)}, (
            key,
            value,
            figures.sections.get(key),
            before.get(key),
        )
        counts["category sums"] += 1
    for key, value in printouts.items(pdf, tree):
        assert figures.items[key] == value, key
        counts["item totals"] += 1
    for name, count in counts.items():
        oracle.outcomes["printouts", f"compared {name}"] += count


def table(pair: Pair, draw: Draw) -> list[comparison.Bid]:
    """The publisher's offer and repriced copies of it, in drawn order."""
    request = pair.sources[-1]
    base = comparison.published(request, pair.answer)
    bids = [
        base if draw(st.booleans()) else comparison.repriced(request, base, draw)
        for _ in range(draw(st.integers(2, 4)))
    ]
    return draw(st.permutations(bids))


@given(st.data())
def test_comparison(oracle: Reference, bids: Pair, data: st.DataObject) -> None:
    """Price table and bid totals of several bids on one request.

    compare_bids takes the request's quantities and the bidders' unit prices
    (GAEB 3.2 to 3.4 §§3.3, 4.6.16/4.6.17); results in the bids are masked.
    """
    request = prices.award(gaeb.Document(ET.tostring(bids.sources[-1])))
    offers = table(bids, data.draw)
    documents = [gaeb.Document(prices.masked(b.tree, data.draw)) for b in offers]
    rows = request.compare_bids(documents)
    counts: Counter[str] = Counter()
    for index, row in enumerate(rows):
        values = [b.contributions[index] for b in offers]
        assert [o.contribution for o in row.offers] == values, (index, row.item)
        expected = comparison.statistics(values)
        found = row.statistics()
        if expected is None:
            assert found is None
            continue
        assert found is not None
        assert (found.count, found.minimum, found.maximum, found.mean) == expected
        counts["statistics"] += 1
        counts["spread"] += found.minimum != found.maximum
    bill = str(bids.sources[-1].find("{*}Award/{*}BoQ").get("ID"))  # type: ignore[union-attr]
    totals = [dict(request.bid_totals(d)).get(bill) for d in documents]
    expected_totals = [b.total for b in offers]
    for found_total, wanted in zip(totals, expected_totals, strict=True):
        if wanted is not None:
            assert found_total == wanted
            counts["bid totals"] += 1
    if None not in expected_totals:
        # The ranking follows the totals (lowest bid first).
        order = sorted(range(len(offers)), key=lambda i: (totals[i], i))
        assert order == sorted(
            range(len(offers)), key=lambda i: (expected_totals[i], i)
        )
        counts["rankings"] += 1
    for name, count in counts.items():
        oracle.outcomes["comparison", f"compared {name}"] += count


@given(st.data())
def test_differences(oracle: Reference, source: Source, data: st.DataObject) -> None:
    """Several changes, insertions and removals, each reported where it is."""
    doc, _, _ = draw_input(oracle, source, data, "differences")
    before = doc.to_bytes()
    changed = ET.fromstring(before)
    done = Counter[str]()
    for _ in range(data.draw(st.integers(1, 6))):
        edit = data.draw(st.sampled_from(changes.EDITS))
        outcome = edit(changed, data.draw)
        if outcome:
            done[outcome] += 1
    after = ET.tostring(changed)
    found = [(d.path, d.before, d.after) for d in doc.differences(gaeb.Document(after))]
    assert sorted(found) == changes.expected(before, after)
    if found:
        oracle.record("differences", "located changes")
    for outcome in done:
        oracle.record(
            "differences", f"{outcome} {'several' if done.total() > 1 else 'one'}"
        )
