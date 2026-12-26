"""Quantities by the rules REB 23.003, and the invoices that follow from them."""

from collections.abc import Mapping
from decimal import Decimal
from typing import Any

import bimrails_gaeb as gaeb
import costs
from project import Party

# A small photo. A real one would come from the camera of the site manager.
PHOTO = gaeb.Attachment(
    name="rafter.png",
    description="Rotten end of a rafter",
    format="image/png",
    data="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAA"
    "AABJRU5ErkJggg==",
)


def calculation(expression: str, address: str) -> gaeb.QuantityDeterminationLine:
    """A row with a free expression, which has the number 91.

    Other rows can use its result by the address.
    """
    row = f"{'':29}91{expression + '=':<38}{address:<11}"
    return gaeb.QuantityDeterminationLine(takeoff=row)


def remark(text: str) -> gaeb.QuantityDeterminationLine:
    """A row with a text."""
    return gaeb.QuantityDeterminationLine(takeoff=f"{'':12}*{text:<67}")


def measure(
    package: gaeb.WorkPackage,
    source: gaeb.Document,
    rows: Mapping[str, tuple[gaeb.QuantityDeterminationLine, ...]],
    creator: Party,
    period: tuple[str | None, str | None] = (None, None),
    photos: tuple[gaeb.Attachment, ...] = (),
) -> gaeb.Document:
    """A quantity determination with the items of the source that have rows.

    The source is the specification when the quantities are planned, and the order when
    they are measured. A row names a photo with `#Bild`.
    """
    document, _ = package.create_quantity_determination(source, version="3.3-2023")
    for item in gaeb.find_all(document, gaeb.Item):
        if item.full_number not in rows:
            document = document.remove_entry(item.id)

    def enter(item: gaeb.Item) -> gaeb.Item:
        determination = gaeb.QuantityDetermination(lines=rows[item.full_number])
        return item.__replace__(quantity_determination=determination)

    document = gaeb.edit(document, gaeb.Item, enter)
    start, end = period
    info = gaeb.QuantityDeterminationInfo(
        method="REB23003-2009",
        project="House Mustermann",
        service_start=start,
        service_end=end,
        creator=creator.address,
    )
    bill = document.bill_of_quantities.__replace__(
        quantity_determination=info, attachments=photos
    )
    return document.__replace__(bill_of_quantities=bill)


def with_shares(
    document: gaeb.Document, kind: str, *deductions: gaeb.InvoiceShare, **fields: Any
) -> gaeb.Document:
    """Fills in how the invoice comes to its total, less the deductions."""
    bill = document.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=costs.VAT)
    bill = bill.__replace__(totals=totals)
    document = document.__replace__(bill_of_quantities=bill)
    totals = document.bill_of_quantities.totals
    shares = (
        gaeb.InvoiceShare(
            kind="basic amount", name="Work done", amount=str(totals.total_net)
        ),
        gaeb.InvoiceShare(
            kind="VAT",
            name=f"VAT {costs.VAT} %",
            amount=str(totals.vat_amount),
        ),
        *deductions,
    )
    deducted = sum(Decimal(it.amount) for it in deductions)
    invoice = document.invoice or gaeb.Invoice()
    invoice = invoice.__replace__(
        kind=kind,
        settlement="accumulated",
        shares=shares,
        total_gross=str(totals.total_gross - deducted),
        **fields,
    )
    return document.__replace__(invoice=invoice)
