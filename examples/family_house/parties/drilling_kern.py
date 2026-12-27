"""Kern, the partner of Brise in a consortium: drills the holes for the ventilation."""

import bimrails_gaeb as gaeb
from shared import display
from shared.approaches import Approach, enter_approaches
from shared.contacts import BRISE, KERN
from shared.folders import Folder
from shared.texts import text

VENTILATION = Folder(KERN, "ventilation")


def calculate() -> None:
    """Kern calculates what it costs to drill one hole, and sends the costs to Brise."""
    tender = VENTILATION.last("tender")
    draft, _ = VENTILATION.package().create_calculation(tender)
    calculation = enter_approaches(draft, APPROACHES, COST_TYPES)
    VENTILATION.send(calculation, BRISE, "2027-06-02", "Calculation core drilling")
    display.calculation("Calculated by Kern", calculation)


COST_TYPES = (
    gaeb.CostType(key="W", description=text("Wages"), unit="h", markup="22"),
    gaeb.CostType(key="M", description=text("Material"), markup="12"),
    gaeb.CostType(key="P", description=text("Plant"), unit="h", markup="10"),
)
# Kern drills 0.8 holes per hour.
APPROACHES = {
    "08.0010": (
        Approach("W", "1", "48.00", output="0.8"),
        Approach("M", "1", "24.00"),
        Approach("P", "1", "22.00", output="0.8"),
    ),
}
