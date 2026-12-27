"""The calculation of prices (52), as the partners of the consortium have agreed on it."""

from collections.abc import Mapping, Sequence
from decimal import Decimal
from typing import NamedTuple

import bimrails_gaeb as gaeb
from shared.texts import text

COST_TYPES = (
    gaeb.CostType(key="W", description=text("Wages"), unit="h", markup="22"),
    gaeb.CostType(key="M", description=text("Material"), markup="12"),
    gaeb.CostType(key="P", description=text("Plant"), markup="10"),
)


class Cost(NamedTuple):
    """What one unit of an item costs: quantity x costs per unit / output."""

    cost_type: str
    quantity: str
    per_unit: str
    output: str = "1"


def calculate_costs(
    package: gaeb.WorkPackage,
    tender: gaeb.Document,
    costs_of_items: Mapping[str, Sequence[Cost]],
) -> gaeb.Document:
    """The calculation of one partner: what the items that it does cost."""
    calculation, _ = package.create_calculation(tender)
    bill = calculation.bill_of_quantities.__replace__(cost_types=COST_TYPES)
    calculation = calculation.__replace__(bill_of_quantities=bill)
    for item in gaeb.find_all(calculation, gaeb.Item):
        if item.full_number not in costs_of_items:
            calculation = calculation.remove_entry(item.id)

    def calculate(item: gaeb.Item) -> gaeb.Item:
        approaches = tuple(
            gaeb.CostApproach(
                cost_type=it.cost_type,
                quantity=it.quantity,
                output=it.output,
                value=str(
                    Decimal(it.quantity) * Decimal(it.per_unit) / Decimal(it.output)
                ),
            )
            for it in costs_of_items[item.full_number]
        )
        return item.__replace__(cost_approaches=approaches)

    return gaeb.edit(calculation, gaeb.Item, calculate)
