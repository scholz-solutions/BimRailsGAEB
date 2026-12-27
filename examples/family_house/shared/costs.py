"""The cost groups and stages of DIN 276, and documents with costs."""

from collections import defaultdict
from collections.abc import Iterable, Mapping
from typing import Any

import bimrails_gaeb as gaeb
from shared.texts import text

VAT = "19"
EURO = gaeb.Currency(code="EUR", name="Euro")

# How DIN 276 calls each stage.
STAGES = {
    "Rough estimate": "Kostenschätzung",
    "Cost calculation": "Kostenberechnung",
    "Priced bill": "Kostenvoranschlag",
    "Contracts": "Kostenanschlag",
    "Final costs": "Kostenfeststellung",
}
GROUPS = {
    "300": "Building construction",
    "330": "Outer walls",
    "334": "Windows and doors",
    "335": "Facade insulation",
    "360": "Roof",
    "361": "Roof structure",
    "362": "Roof windows",
    "363": "Roof covering",
    "390": "Other measures",
    "391": "Site setup",
    "392": "Scaffolding",
    "394": "Demolition",
    "395": "Repairs",
    "396": "Disposal",
    "400": "Technical systems",
    "430": "Ventilation",
    "431": "Ventilation systems",
    "700": "Fees",
    "730": "Architect",
}
CATALOGUE = gaeb.Catalogue(
    id="DIN276", kind="cost group DIN 276 2018-12", name="DIN 276", assignment="Unique"
)


def assign(group: str) -> tuple[gaeb.CatalogueAssignment, ...]:
    """The assignment of an item to a cost group."""
    return (gaeb.CatalogueAssignment(catalogue_id=CATALOGUE.id, code=group),)


def _section(number: str, entries: Iterable[gaeb.CostEntry]) -> gaeb.CostEntry:
    """A cost group with what is in it."""
    return gaeb.CostEntry.Section(
        gaeb.CostSection(
            id=f"group-{number}",
            full_number=number,
            title=text(GROUPS[number]),
            content=tuple(entries),
        )
    )


def _element(number: str, fields: Mapping[str, Any]) -> gaeb.CostEntry:
    """A cost group with a price."""
    title = text(GROUPS[number])
    return gaeb.CostEntry.Element(
        gaeb.CostElement(
            id=f"group-{number}", full_number=number, title=title, **fields
        )
    )


def tree(elements: Mapping[str, Mapping[str, Any]]) -> tuple[gaeb.CostEntry, ...]:
    """The elements in the cost groups above them, such as 363 in 360 in 300."""
    entries = {number: _element(number, it) for number, it in elements.items()}
    for zeros in (1, 2):
        above = defaultdict(list)
        for number, entry in entries.items():
            above[number[:-zeros] + "0" * zeros].append((number, entry))
        entries = {
            # An element of this level has nothing below it.
            group: below[0][1]
            if below[0][0] == group
            else _section(group, (entry for _, entry in below))
            for group, below in above.items()
        }
    return tuple(entries.values())


def cost_document(
    kind: str, title: str, date: str, elements: Mapping[str, Mapping[str, Any]]
) -> gaeb.Document:
    """A document with costs by DIN 276."""
    determination = gaeb.CostDetermination(
        id="costs",
        numbers="full",
        name="Costs",
        title=title,
        method="cost by elements",
        date=date,
        price_date=date,
        currency=EURO,
        totals=gaeb.Totals(vat_percent=VAT),
        content=tree(elements),
    )
    return gaeb.Document(version="3.4", kind=kind, cost_determination=determination)
