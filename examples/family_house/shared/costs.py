"""Costs by the cost groups of DIN 276, the thread from the first estimate to the end."""

from collections import defaultdict
from collections.abc import Iterable, Mapping
from decimal import Decimal
from typing import Any, TypeAlias

import bimrails_gaeb as gaeb
from shared.texts import text

# Net costs by cost group.
Costs: TypeAlias = dict[str, Decimal]

BUDGET = Decimal(125_000)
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


def title(stage: str) -> str:
    """The title of a document with the costs at a stage."""
    return f"{stage} ({STAGES[stage]})"


def assign(group: str) -> tuple[gaeb.CatalogueAssignment, ...]:
    """The assignment of an item to a cost group."""
    return (gaeb.CatalogueAssignment(catalogue_id=CATALOGUE.id, code=group),)


def add(*parts: Costs) -> Costs:
    """The sum of several costs, group by group."""
    result: Costs = defaultdict(Decimal)
    for part in parts:
        for group, amount in part.items():
            result[group] += amount
    return dict(result)


def of_elements(document: gaeb.Document) -> Costs:
    """The costs of the elements of a cost determination."""
    elements = gaeb.find_all(document, gaeb.CostElement)
    return {it.full_number: Decimal(it.total) for it in elements}


def of_bill(document: gaeb.Document) -> Costs:
    """The costs of a bill. Each group bears its share of a discount on the whole bill."""
    entries = (
        *gaeb.find_all(document, gaeb.Item),
        *gaeb.find_all(document, gaeb.MarkupItem),
    )
    result = add(
        *({it.catalogue_assignments[0].code: it.total} for it in entries if it.total)
    )
    totals = document.bill_of_quantities.totals
    factor = totals.total_net / totals.total
    result = {group: round(amount * factor, 2) for group, amount in result.items()}
    # What rounding leaves over goes to the largest group.
    largest = max(result, key=lambda group: result[group])
    result[largest] += totals.total_net - sum(result.values())
    return result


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


def lump_sums(amounts: Costs) -> dict[str, Mapping[str, Any]]:
    """An element for each amount."""
    return {
        group: {
            "unit": "psch",
            "quantity": "1",
            "price": gaeb.Price(unit=str(amount)),
        }
        for group, amount in sorted(amounts.items())
    }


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
