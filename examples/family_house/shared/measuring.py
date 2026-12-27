"""Quantities by the rules of REB 23.003, and the invoices that follow from them."""

from collections.abc import Mapping, Sequence
from decimal import Decimal

import bimrails_gaeb as gaeb
from shared.contacts import Party
from shared.costs import VAT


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
    period: tuple[str, str] | None = None,
    photos: tuple[gaeb.Attachment, ...] = (),
) -> gaeb.Document:
    """A quantity determination with the items of the source that have rows.

    The source is the specification when the quantities are planned, and the order when
    they are measured. The work was done in the period of the order, unless another one is
    given. A row names a photo with `#Bild`.
    """
    document, _ = package.create_quantity_determination(source, version="3.3-2023")
    for item in gaeb.find_all(document, gaeb.Item):
        if item.full_number not in rows:
            document = document.remove_entry(item.id)

    def enter(item: gaeb.Item) -> gaeb.Item:
        determination = gaeb.QuantityDetermination(lines=rows[item.full_number])
        return item.__replace__(quantity_determination=determination)

    document = gaeb.edit(document, gaeb.Item, enter)
    award = source.award or gaeb.AwardInfo()
    start, end = period or (award.construction_start, award.construction_end)
    info = gaeb.QuantityDeterminationInfo(
        method="REB23003-2009",
        project=source.project.name if source.project else None,
        service_start=start,
        service_end=end,
        creator=creator.address,
    )
    bill = document.bill_of_quantities.__replace__(
        quantity_determination=info, attachments=photos
    )
    return document.__replace__(bill_of_quantities=bill)


def with_shares(
    document: gaeb.Document, kind: str, *deductions: gaeb.InvoiceShare
) -> gaeb.Document:
    """Fills in how the invoice comes to its total, less the deductions."""
    bill = document.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=VAT)
    document = document.__replace__(bill_of_quantities=bill.__replace__(totals=totals))
    totals = document.bill_of_quantities.totals
    shares = (
        gaeb.InvoiceShare(
            kind="basic amount", name="Work done", amount=str(totals.total_net)
        ),
        gaeb.InvoiceShare(
            kind="VAT", name=f"VAT {VAT} %", amount=str(totals.vat_amount)
        ),
        *deductions,
    )
    deducted = sum(Decimal(it.amount) for it in deductions)
    invoice = (document.invoice or gaeb.Invoice()).__replace__(
        kind=kind,
        settlement="accumulated",
        shares=shares,
        total_gross=str(totals.total_gross - deducted),
    )
    return document.__replace__(invoice=invoice)


def with_details(
    document: gaeb.Document,
    issuer: Party,
    measured: Sequence[gaeb.Document],
    number: str,
    date: str,
    sequence_number: str = "1",
) -> gaeb.Document:
    """Fills in who bills whom, and when the measured work was done."""
    periods = [it.bill_of_quantities.quantity_determination for it in measured]
    invoice = document.invoice.__replace__(
        number=number,
        date=date,
        sequence_number=sequence_number,
        service_start=min(it.service_start for it in periods),
        service_end=max(it.service_end for it in periods),
        issuer=issuer.as_issuer(),
        recipient=gaeb.NamedAddress(address=document.client.address),
    )
    return document.__replace__(invoice=invoice)
