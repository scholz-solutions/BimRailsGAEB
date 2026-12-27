"""The cost groups and stages of DIN 276, and documents with costs."""

from collections.abc import Mapping
from itertools import groupby
from typing import Any

import bimrails_gaeb as gaeb
from shared.texts import text

VAT = "19"
EURO = gaeb.Currency(code="EUR", name="Euro")

# What DIN 276 calls each stage.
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
    "700": "Additional costs",
    "730": "Planning by the architect",
}
CATALOGUE = gaeb.Catalogue(
    id="DIN276", kind="cost group DIN 276 2018-12", name="DIN 276", assignment="Unique"
)


def cost_group(group: str) -> tuple[gaeb.CatalogueAssignment, ...]:
    """The cost group of an item, for its `catalogue_assignments`."""
    return (gaeb.CatalogueAssignment(catalogue_id=CATALOGUE.id, code=group),)


def _section(number: str, content: tuple[gaeb.CostEntry, ...]) -> gaeb.CostEntry:
    return gaeb.CostEntry.Section(
        gaeb.CostSection(
            id=f"group-{number}",
            full_number=number,
            title=text(GROUPS[number]),
            content=content,
        )
    )


def _element(number: str, fields: Mapping[str, Any]) -> gaeb.CostEntry:
    title = text(GROUPS[number])
    return gaeb.CostEntry.Element(
        gaeb.CostElement(
            id=f"group-{number}", full_number=number, title=title, **fields
        )
    )


def nest_groups(
    elements: Mapping[str, Mapping[str, Any]], digits: int = 1
) -> tuple[gaeb.CostEntry, ...]:
    """Puts each cost group into the ones above it, such as 363 into 360 into 300."""
    entries = []
    for prefix, below in groupby(sorted(elements), key=lambda it: it[:digits]):
        group, numbers = prefix.ljust(3, "0"), list(below)
        if numbers == [group]:
            entries.append(_element(group, elements[group]))
        else:
            content = {number: elements[number] for number in numbers}
            entries.append(_section(group, nest_groups(content, digits + 1)))
    return tuple(entries)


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
        content=nest_groups(elements),
    )
    return gaeb.Document(version="3.4", kind=kind, cost_determination=determination)
