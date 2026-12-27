"""Spengler, the subcontractor of Holzer: installs the gutters."""

import bimrails_gaeb as gaeb
from shared.contacts import HOLZER, SPENGLER
from shared.measuring import calculation, measure
from shared.office import Office

OFFICE = Office(SPENGLER)


def measure_work() -> None:
    """Spengler installs and measures the gutters."""
    package = OFFICE.package("gutters")
    order = OFFICE.last("gutters", "order")
    period = ("2027-10-20", "2027-10-22")
    measured = measure(package, order, DONE, SPENGLER, period)
    OFFICE.send(measured, HOLZER, "gutters", "2027-10-22", "Measurement gutters")


def bill_work() -> None:
    """Between two companies, an e-invoice is the rule. It has no place for the bill of
    quantities, so a supplement goes with it.
    """
    package = OFFICE.package("gutters")
    order = OFFICE.last("gutters", "order")
    measured = OFFICE.last("gutters", "quantity determination")
    period = measured.bill_of_quantities.quantity_determination
    supplement, _ = package.create_invoice_supplement(order, [measured])
    details = (supplement.invoice or gaeb.Invoice()).__replace__(
        number="S-2027-412",
        service_start=period.service_start,
        service_end=period.service_end,
        issuer=SPENGLER.as_issuer(),
    )
    supplement = supplement.__replace__(invoice=details)
    OFFICE.send(supplement, HOLZER, "gutters", "2027-10-25", "Supplement gutters")


DONE = {
    "05.0020": (calculation("2*9.8", "0031A0"),),
    "05.0030": (calculation("4*5.1", "0032A0"),),
}
