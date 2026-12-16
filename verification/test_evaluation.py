"""K10: totals, price comparisons and differences against independent results.

The totals come from the result fields the publishers' AVA software wrote
into their GAEB files (IT, Totals). The library reads a copy whose result
fields are masked, so it has to compute every amount itself.
"""

from collections import Counter
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import changes
import comparison
import prices
import pytest
from check import Reference, Source
from foreign import select
from generate import Draw, present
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
    if "stated" in metafunc.fixturenames:
        metafunc.parametrize("stated", [pytest.param(s, id=s.bill) for s in STATED])


class Stated(NamedTuple):
    """A publisher bill with its results and the request that fixes its terms."""

    bill: str
    request: str | None = None


# Publisher files whose AVA software stated item amounts and category sums.
# An offer omits what its request fixes (quantities, units); the request
# supplies it. The record number names a package with one GAEB file.
STATED = (
    Stated("34/Musterdatei_3.1_2008-001.X86"),
    Stated("34/Musterdatei_3.1_2008-002.X86"),
    Stated("34/Musterdatei_3.1_2008-004.X86"),
    Stated("92", "91"),
    Stated("68"),
    Stated("72", "71"),
    Stated("77"),
    Stated("49"),
    Stated("53", "52"),
    Stated("58"),
)


def gaeb_file(files: Path, name: str) -> Path:
    """A file path, or the one GAEB file of a pinned record."""
    path = files / name
    if path.is_dir():
        (path,) = (p for p in path.iterdir() if p.suffix.lower().startswith(".x"))
    return path


def parse(path: Path) -> ET._ElementTree:
    return ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))


def contract(tree: ET._ElementTree, draw: Draw) -> gaeb.Award:
    """The contract with withheld results."""
    return prices.award(gaeb.Document(prices.masked(tree, draw)))


class Figures(NamedTuple):
    """Library results by category and item ID, and the bill's net and gross."""

    sections: dict[str, Decimal | None]
    items: dict[str, Decimal | None]
    totals: set[Decimal | None]


def quantified(files: Path, stated: Stated) -> ET._ElementTree:
    """An offer as the contract it would become, with the request's terms.

    The offer leaves out what the request fixes, such as Qty, QU, Provis, the
    alternative group or the markup type (GAEB 3.3 §11.2.3); the contract
    carries both, and its sums follow the offer's rules (GAEB 3.3 §4.6.17).
    """
    tree = parse(gaeb_file(files, stated.bill))
    if stated.request is None:
        return tree
    request = by_number(parse(gaeb_file(files, stated.request)))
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


def awarded(tree: ET._ElementTree, draw: Draw) -> Figures:
    model = contract(tree, draw)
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


def amount(node: ET._Element | None, name: str) -> Decimal | None:
    text = None if node is None else node.findtext(f"{{*}}{name}")
    return Decimal(text) if text else None


def stated_items(tree: ET._ElementTree, figures: Figures) -> Counter[str]:
    """Each stated item amount (IT) is the library's."""
    counts: Counter[str] = Counter()
    for item in tree.iter("{*}Item"):
        if not prices.active(item):
            # An excluded alternative states 0.00 or a nominal amount.
            counts["excluded items"] += 1
        elif (value := amount(item, "IT")) is not None:
            assert figures.items.get(str(item.get("ID"))) == value, item.get("ID")
            counts["item amounts"] += 1
    return counts


def stated_categories(tree: ET._ElementTree, figures: Figures) -> Counter[str]:
    """Each stated category sum, before and after its own discount."""
    counts: Counter[str] = Counter()
    before = undiscounted(tree, figures)
    for category in tree.iter("{*}BoQCtgy"):
        key = str(category.get("ID"))
        totals = category.find("{*}Totals")
        total, after = amount(totals, "Total"), amount(totals, "TotAfterDisc")
        if not prices.active(category):
            # An excluded alternative states only a nominal sum.
            counts["excluded categories"] += 1
        elif after is not None:
            # Total is the sum before the category's own discount.
            assert (figures.sections.get(key), before.get(key)) == (after, total), key
            counts["category sums"] += 1
        elif total is not None:
            # Programs state a category either before or after its discount.
            assert total in {figures.sections.get(key), before.get(key)}, key
            counts["category sums"] += 1
    return counts


@given(st.data())
def test_stated_totals(
    oracle: Reference, root: Path, stated: Stated, data: st.DataObject
) -> None:
    """Item amounts, category sums and the bill's net and gross the publisher's
    AVA software stated (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17)."""
    # The bill with the request's terms, such as quantities and alternatives.
    tree = quantified(root / "files", stated)
    figures = awarded(tree, data.draw)
    counts = stated_items(tree, figures) + stated_categories(tree, figures)
    bill = tree.find("{*}Award/{*}BoQ/{*}BoQInfo/{*}Totals")
    net = amount(bill, "TotAfterDisc") or amount(bill, "Total")
    for value in (net, amount(bill, "TotalGross")):
        if value is not None:
            assert value in figures.totals, (value, figures.totals)
            counts["bill totals"] += 1
    assert counts["item amounts"], stated
    for name, count in counts.items():
        oracle.outcomes["stated totals", f"compared {name}"] += count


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
    bill = str(present(bids.sources[-1].find("{*}Award/{*}BoQ")).get("ID"))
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
