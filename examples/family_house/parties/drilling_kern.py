"""Kern, the partner of Brise: drills the holes for the ventilation."""

import bimrails_gaeb as gaeb
from shared import display
from shared.calculating import Cost, calculate_costs
from shared.contacts import BRISE, KERN
from shared.office import Office
from shared.texts import text

OFFICE = Office(KERN)


def calculate() -> None:
    """Kern calculates the drilling in its own program, and sends the costs to Brise as a
    calculation (52).
    """
    tender = OFFICE.last("ventilation", "tender")
    drilling = calculate_costs(OFFICE.package("ventilation"), tender, COSTS, COST_TYPES)
    subject = "Calculation core drilling"
    OFFICE.send(drilling, BRISE, "ventilation", "2027-06-02", subject)
    display.calculation("Calculated by Kern", drilling)


COST_TYPES = (
    gaeb.CostType(key="W", description=text("Wages"), unit="h", markup="22"),
    gaeb.CostType(key="M", description=text("Material"), markup="12"),
    gaeb.CostType(key="P", description=text("Plant"), markup="10"),
)
# Kern drills 0.8 holes per hour.
COSTS = {
    "08.0010": (
        Cost("W", "1", "48.00", output="0.8"),
        Cost("M", "1", "24.00"),
        Cost("P", "1", "22.00", output="0.8"),
    ),
}
