"""What a unit price is made of, for a calculation (52)."""

from collections.abc import Mapping, Sequence
from decimal import Decimal
from typing import NamedTuple

import bimrails_gaeb as gaeb
from shared.bills import change, only_items


class Approach(NamedTuple):
    """The costs of one type for one unit: quantity x costs per unit / output."""

    cost_type: str
    quantity: str
    per_unit: str
    output: str = "1"


def enter_approaches(
    draft: gaeb.Document,
    approaches: Mapping[str, Sequence[Approach]],
    cost_types: Sequence[gaeb.CostType],
) -> gaeb.Document:
    """Enters the costs of the items that one partner does, and removes the other items."""

    def enter(item: gaeb.Item) -> gaeb.Item:
        costs = tuple(
            gaeb.CostApproach(
                cost_type=it.cost_type,
                quantity=it.quantity,
                output=it.output,
                value=str(
                    Decimal(it.quantity) * Decimal(it.per_unit) / Decimal(it.output)
                ),
            )
            for it in approaches[item.full_number]
        )
        return item.__replace__(cost_approaches=costs)

    document = change(draft, gaeb.BillOfQuantities, cost_types=cost_types)
    return gaeb.edit(only_items(document, approaches), gaeb.Item, enter)
