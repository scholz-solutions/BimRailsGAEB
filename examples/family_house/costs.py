"""Costs by the cost groups of DIN 276, the thread from the first estimate to the end."""

from collections import defaultdict
from decimal import Decimal
from typing import TypeAlias

import bimrails_gaeb as gaeb

# Net costs by cost group.
Costs: TypeAlias = dict[str, Decimal]

BUDGET = Decimal(125_000)
VAT = "19"
# The architect gets a fixed fee. It is in no bill of quantities.
FEE: Costs = {"730": Decimal(11_000)}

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
