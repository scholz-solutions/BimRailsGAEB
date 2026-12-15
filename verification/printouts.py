"""Read the totals that certified AVA software printed for publisher files.

The BVBS certification printouts and the GAEB 3.1 Musterdatei PDFs are the
output of AVA programs on the same bills the publishers ship as GAEB files.
Their printed sums are the reference results for K10: they come neither from
the GAEB files' own result fields nor from this library.
"""

import re
from collections.abc import Iterator
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

from lxml import etree as ET
from pypdf import PdfReader

AMOUNT = r"-?\d{1,3}(?:\.\d{3})*,\d{2}"
# A category sum: an OZ, a caption without amounts and one amount.
SUM = re.compile(
    rf"^(?P<prefix>(?:Summe|Gruppensumme|Zwischensumme)\s+)?(?P<oz>\d+(?:\.\d+)*)\.?"
    rf"\s+(?P<label>(?:(?!{AMOUNT}).)*?)\s*(?P<amount>{AMOUNT})(?:\s*EUR)?$"
)
# A position: OZ, quantity, unit, unit price and total on one line (BVBS 3.3).
ITEM = re.compile(
    rf"^(?P<oz>\d+(?:\.\d+)+(?:\.[0-9A-Z]+)?)\s+\S+\s+\S+\s+(?P<price>{AMOUNT}\d?)"
    rf"\s+(?P<total>{AMOUNT})\s+EUR$"
)
# Bill totals, net or gross depending on the program's wording. A carried
# total ("Übertrag") and a category's gross ("Bruttosumme") are no bill total.
TOTAL = re.compile(
    rf"^(?:Angebotssumme|Summe LV|Summe|Gesamtsumme|Projektsumme)\b.*?"
    rf"(?P<amount>{AMOUNT})\s*(?:EUR)?$"
)


class Printout(NamedTuple):
    """A printout and the publisher files with the same bill."""

    pdf: str
    bill: str
    request: str | None = None
    # The word before a category sum; the 3.1 printouts also list each
    # category's gross amount, without it, in their summary.
    prefix: bool = True


# Publisher packages that ship a printout next to its GAEB files.
PRINTOUTS = (
    Printout("34/Musterdatei_3.1_2008-001.PDF", "34/Musterdatei_3.1_2008-001.X86"),
    Printout("34/Musterdatei_3.1_2008-002.PDF", "34/Musterdatei_3.1_2008-002.X86"),
    Printout("34/Musterdatei_3.1_2008-004.PDF", "34/Musterdatei_3.1_2008-004.X86"),
    # BVBS Prüfkriterien 3.3 AVA, printout of the priced test file.
    Printout(
        "46/46.pdf",
        "49/BVBS_Pruefdatei GAEB DA XML 3.3 - AVA - V 11 06 2021.X86",
        prefix=False,
    ),
    # BVBS Prüfkriterien 3.3 Bauausführung, printout of the offer.
    # The offer omits quantities; the only published X83 of this bill
    # (2024 edition) supplies them.
    Printout(
        "51/51.pdf",
        "53/BVBS_Pruefdatei GAEB DA XML 3.3 - Bauausfuehrung - V 11 06 2021.x84",
        "52/Pruefdatei GAEB DA XML 3.3 - Bauausfuehrung - V 04 04 2024.x83",
    ),
)


def amount(text: str) -> Decimal:
    return Decimal(text.replace(".", "").replace(",", "."))


@cache
def lines(pdf: Path) -> tuple[str, ...]:
    reader = PdfReader(pdf)
    text = "\n".join(page.extract_text() or "" for page in reader.pages)
    return tuple(" ".join(line.split()) for line in text.splitlines())


def key(oz: str) -> tuple[int | str, ...]:
    """Compare printed and declared numbers without leading zeros."""
    return tuple(int(p) if p.isdigit() else p for p in oz.split("."))


def numbered(tree: ET._ElementTree, tag: str) -> dict[tuple[int | str, ...], str]:
    """IDs of categories or items by OZ, read from the GAEB file."""
    found = {}
    for node in tree.iter(tag):
        parts = [
            str(a.get("RNoPart"))
            for a in reversed(list(node.iterancestors("{*}BoQCtgy")))
        ]
        parts.append(str(node.get("RNoPart")))
        if node.get("RNoIndex"):
            parts.append(str(node.get("RNoIndex")))
        found[key(".".join(parts))] = str(node.get("ID"))
    return found


def sums(
    pdf: Path, tree: ET._ElementTree, *, prefix: bool
) -> Iterator[tuple[str, Decimal]]:
    """Printed category sums as (category ID, amount)."""
    categories = numbered(tree, "{*}BoQCtgy")
    for line in lines(pdf):
        match = SUM.match(line)
        if match and key(match["oz"]) in categories and (match["prefix"] or not prefix):
            yield categories[key(match["oz"])], amount(match["amount"])


def items(pdf: Path, tree: ET._ElementTree) -> Iterator[tuple[str, Decimal]]:
    positions = numbered(tree, "{*}Item")
    for line in lines(pdf):
        match = ITEM.match(line)
        if match and key(match["oz"]) in positions:
            yield positions[key(match["oz"])], amount(match["total"])


def totals(pdf: Path) -> Iterator[Decimal]:
    for line in lines(pdf):
        if not SUM.match(line) and (match := TOTAL.match(line)):
            yield amount(match["amount"])
