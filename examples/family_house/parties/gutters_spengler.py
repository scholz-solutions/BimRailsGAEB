"""Spengler, a subcontractor of Holzer: installs the gutters."""

import bimrails_gaeb as gaeb
from shared.contacts import HOLZER, SPENGLER
from shared.folders import Folder
from shared.measuring import enter_measurements, row

GUTTERS = Folder(SPENGLER, "gutters")


def measure_work() -> None:
    """Spengler mounts the gutters before the tiles, and the downpipes at the end, because they are
    fixed to the insulated wall.
    """
    order = GUTTERS.last("order")
    draft, _ = GUTTERS.package().create_quantity_determination(order)
    measured = enter_measurements(draft, DONE, SPENGLER, ("2027-08-30", "2027-10-22"))
    GUTTERS.send(measured, HOLZER, "2027-10-22", "Measurement gutters")


def send_invoice_supplement() -> None:
    """Spengler sends an e-invoice, which is not a GAEB file and not part of this example. It has
    no place for the bill of quantities, so this supplement goes with it.
    """
    order = GUTTERS.last("order")
    measured = GUTTERS.last("quantity determination")
    draft, _ = GUTTERS.package().create_invoice_supplement(order, [measured])
    period = measured.bill_of_quantities.quantity_determination
    invoice = gaeb.Invoice(
        number="S-2027-412",
        service_start=period.service_start,
        service_end=period.service_end,
        issuer=SPENGLER.as_issuer(),
    )
    supplement = draft.__replace__(invoice=invoice)
    GUTTERS.send(supplement, HOLZER, "2027-10-25", "Supplement gutters")


# Holzer uses the numbers up to 22. Both measurements go into the same invoice.
DONE = {
    "05.0020": row(31, "2*9.8"),
    "05.0030": row(32, "4*5.1"),
}
