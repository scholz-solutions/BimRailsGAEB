"""What an invoice (89) needs besides the items: amounts, dates and addresses."""

from collections.abc import Sequence
from decimal import Decimal

import bimrails_gaeb as gaeb
from shared.contacts import Party
from shared.costs import VAT


def complete_invoice(
    draft: gaeb.Document,
    issuer: Party,
    measured: Sequence[gaeb.Document],
    number: str,
    date: str,
    *,
    kind: str = "final account",
    sequence_number: str = "1",
    less: gaeb.InvoiceShare | None = None,
) -> gaeb.Document:
    """Enters what the draft of an invoice leaves open."""
    document = enter_shares(draft, less)
    periods = [it.bill_of_quantities.quantity_determination for it in measured]
    invoice = document.invoice.__replace__(
        kind=kind,
        number=number,
        date=date,
        sequence_number=sequence_number,
        settlement="accumulated",
        service_start=min(it.service_start for it in periods),
        service_end=max(it.service_end for it in periods),
        issuer=issuer.as_issuer(),
        recipient=gaeb.NamedAddress(address=draft.client.address),
    )
    return document.__replace__(invoice=invoice)


def enter_shares(
    document: gaeb.Document, less: gaeb.InvoiceShare | None = None
) -> gaeb.Document:
    """Enters how the invoice comes to its total: the work and the VAT, less a part."""
    # The invoice of a call order has no VAT yet, because the time contract contains none.
    bill = document.bill_of_quantities
    bill = bill.__replace__(totals=bill.totals.__replace__(vat_percent=VAT))
    document = document.__replace__(bill_of_quantities=bill)

    totals = document.bill_of_quantities.totals
    shares = [
        gaeb.InvoiceShare(
            kind="basic amount", name="Work done", amount=str(totals.total_net)
        ),
        gaeb.InvoiceShare(
            kind="VAT", name=f"VAT {VAT} %", amount=str(totals.vat_amount)
        ),
    ]
    to_pay = totals.total_gross
    if less:
        shares.append(less)
        to_pay -= Decimal(less.amount)
    invoice = (document.invoice or gaeb.Invoice()).__replace__(
        shares=tuple(shares), total_gross=str(to_pay)
    )
    return document.__replace__(invoice=invoice)
