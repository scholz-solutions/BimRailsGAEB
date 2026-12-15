"""K10: totals, price comparisons and differences against independent results."""

from collections import Counter
from decimal import Decimal
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import prices
import printouts
import pytest
from check import Reference
from foreign import select
from generate import Draw
from hypothesis import given
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import by_number, relabel

# The session fixtures of the profile properties.
from test_profiles import oracle, root

__all__ = ["oracle", "root"]


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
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
