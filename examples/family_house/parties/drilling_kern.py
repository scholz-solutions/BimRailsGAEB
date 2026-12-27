"""Kern, the partner of Brise: drills the holes for the ventilation."""

from shared import display
from shared.calculating import Cost, calculate_costs
from shared.contacts import BRISE, KERN
from shared.office import Office

OFFICE = Office(KERN)
# Kern drills 0.8 holes per hour.
COSTS = {
    "08.0010": (
        Cost("W", "1", "48.00", output="0.8"),
        Cost("M", "1", "24.00"),
        Cost("P", "1", "22.00", output="0.8"),
    ),
}


def calculate() -> None:
    """Kern calculates the drilling in its own program, and sends the costs to Brise as a
    calculation (52).
    """
    tender = OFFICE.last("ventilation", "tender")
    drilling = calculate_costs(OFFICE.package("ventilation"), tender, COSTS)
    subject = "Calculation core drilling"
    OFFICE.send(drilling, BRISE, "ventilation", "2027-06-02", subject)
    display.calculation("Calculated by Kern", drilling)
