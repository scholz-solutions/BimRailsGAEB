"""Spengler, the subcontractor of Holzer: installs the gutters."""

import bimrails_gaeb as gaeb
from shared.contacts import HOLZER, SPENGLER
from shared.measuring import calculation, measure
from shared.office import Office

OFFICE = Office(SPENGLER)
DONE = {
    "05.0020": (calculation("2*9.8", "0031A0"),),
    "05.0030": (calculation("4*5.1", "0032A0"),),
}


def bill() -> None:
    """Spengler measures the gutters and bills them to Holzer. Between two companies, an e-invoice
    is the rule. It has no place for the bill of quantities, so a supplement goes with it.
    """
    package = OFFICE.package("gutters")
    order = OFFICE.last("gutters", "order")
    start, end = period = ("2027-10-20", "2027-10-22")
    measured = measure(package, order, DONE, SPENGLER, period)
    OFFICE.send(measured, HOLZER, "gutters", "2027-10-22", "Measurement gutters")

    measured = OFFICE.last("gutters", "quantity determination")
    supplement, _ = package.create_invoice_supplement(order, [measured])
    details = (supplement.invoice or gaeb.Invoice()).__replace__(
        number="S-2027-412",
        service_start=start,
        service_end=end,
        issuer=SPENGLER.as_issuer(),
    )
    supplement = supplement.__replace__(invoice=details)
    OFFICE.send(supplement, HOLZER, "gutters", "2027-10-25", "Supplement gutters")
