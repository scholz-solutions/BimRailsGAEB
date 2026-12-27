"""Chapter 4: the work is done, measured, changed and paid."""

from decimal import ROUND_HALF_UP, Decimal

import bills
import bimrails_gaeb as gaeb
import costs
import display
import planning
from award import PERIODS, fill_in, sign
from measuring import PHOTO, calculation, measure, remark, with_shares
from project import (
    ARCHITECT,
    CONSORTIUM,
    HOLZER,
    KLAR,
    MAX,
    NORD,
    PUTZ,
    SPENGLER,
    Exchange,
    Party,
)

ROOF_IN_AUGUST = {
    "01.0010": (calculation("0.5", "0001A0"),),
    "01.0020": (calculation("2*(11+9)*5.9", "0002A0"),),
    "02.0010": (calculation("2*9.8*6.3", "0003A0"),),
    "02.0020": (remark("Weighing slips 1 and 2"), calculation("3.6+3.3", "0004A0")),
    "03.0010": (calculation("2*12*6.3", "0005A0"),),
}
# These rows go on, and some use results from August.
ROOF_UNTIL_OCTOBER = {
    "01.0010": (calculation("0.5", "0011A0"),),
    "01.0030": (remark("8 more weeks"), calculation("0002A0*8", "0012A0")),
    "03.0020": (calculation("2*8.9*5.7", "0013A0"),),
    "03.0030": (calculation("0013A0", "0014A0"),),
    "03.0040": (calculation("0003A0", "0015A0"),),
    "03.0050": (calculation("2*9.8", "0016A0"),),
    "04.0010": (calculation("0003A0", "0017A0"),),
    "04.0020": (remark("Less 2 windows"), calculation("0003A0-2*0.78*1.18", "0018A0")),
    "04.0030": (calculation("9.8", "0019A0"),),
    "04.0040": (calculation("2", "0020A0"),),
    "09.0010": (remark("Time sheets 1 to 3"), calculation("8+6+4", "0021A0")),
    "10.0010": (remark("#Bild rafter.png"), calculation("4+2", "0022A0")),
}
GUTTERS = {
    "05.0020": (calculation("2*9.8", "0031A0"),),
    "05.0030": (calculation("4*5.1", "0032A0"),),
}
WINDOWS = {
    "06.0010": (calculation("13", "0001A0"),),
    "06.0020": (calculation("12", "0002A0"),),
    "06.0030": (calculation("1", "0003A0"),),
    "06.0040": (calculation("12", "0004A0"),),
}
VENTILATION = {
    "08.0010": (calculation("8", "0001A0"),),
    "08.0020": (calculation("6", "0002A0"),),
    "08.0030": (calculation("2", "0003A0"),),
    "08.0040": (calculation("1", "0004A0"),),
    "08.0050": (calculation("1", "0005A0"),),
}
FACADE = {
    "07.0010": (
        remark("Walls and gables less windows"),
        calculation("36.2*4.9+8.9*3.6-12*1.3*1.4-2.0*2.15", "0001A0"),
    ),
    "07.0020": (remark("West side"), calculation("8.9*2.0", "0002A0")),
    "07.0030": (calculation("0001A0", "0003A0"),),
    "07.0040": (calculation("12*(2*1.4+1.3)+2*2.15+2.0", "0004A0"),),
    "07.0050": (calculation("36.2*0.5", "0005A0"),),
    "07.0060": (calculation("0001A0", "0006A0"),),
    "07.0070": (calculation("0001A0", "0007A0"),),
}


def _order_tiles(exchange: Exchange) -> None:
    """Holzer orders the tiles, with some more for breakage."""
    (quotation,) = exchange.documents(HOLZER, "roof", "quotation")
    purchase, _ = exchange.package(HOLZER, "roof").create_purchase_order(quotation)
    purchase = gaeb.edit(
        purchase, gaeb.OrderItem, lambda it: it.__replace__(quantity="1560")
    )
    order = purchase.order.__replace__(
        order_number="B-27-201",
        delivery_kind="fixed",
        delivery=gaeb.DueDate(date="2027-08-23"),
        delivery_place=gaeb.NamedAddress(address=MAX.address),
    )
    purchase = purchase.__replace__(order=order)
    purchase = exchange.send(
        purchase, HOLZER, NORD, "roof", "2027-07-12", "Purchase of tiles"
    )

    confirmation, _ = exchange.package(NORD, "roof").create_purchase_order_confirmation(
        purchase
    )
    order = confirmation.order.__replace__(confirmation_number="C-9034")
    exchange.send(
        confirmation.__replace__(order=order),
        NORD,
        HOLZER,
        "roof",
        "2027-07-14",
        "Confirmation of tiles",
    )


def _first_invoice(exchange: Exchange) -> None:
    """Holzer measures the work of the first month and bills it."""
    display.say(
        "Holzer sets up the scaffold and opens the roof. At the end of the month, Holzer "
        "and the architect measure what is done (Aufmaß). This is again a 31, but now with "
        "the work that was done instead of the drawings. The contract says that Max keeps 5 % as "
        "security until all is ready."
    )
    period = ("2027-08-02", "2027-08-27")
    package = exchange.package(HOLZER, "roof")
    order = exchange.documents(HOLZER, "roof", "order")[0]
    measured = measure(package, order, ROOF_IN_AUGUST, HOLZER, period)
    measured = exchange.send(
        measured, HOLZER, MAX, "roof", "2027-08-30", "Measurement roof 1"
    )
    display.quantities("Measured by Holzer", measured)

    invoice, _ = package.create_invoice(order, [measured])
    gross = invoice.bill_of_quantities.totals.total_gross
    security = (gross / 20).quantize(Decimal("0.01"), ROUND_HALF_UP)
    invoice = with_shares(
        invoice,
        "deduction",
        gaeb.InvoiceShare(
            kind="security deposit",
            name="Security deposit 5 %",
            amount=str(security),
            counterclaim="Yes",
        ),
        number="H-27-088",
        date="2027-08-31",
        sequence_number="1",
        service_start=period[0],
        service_end=period[1],
        issuer=HOLZER.as_issuer(),
        recipient=MAX.as_issuer(),
    )
    invoice = exchange.send(
        invoice, HOLZER, MAX, "roof", "2027-08-31", "Invoice roof 1"
    )
    display.shares(invoice.invoice)


def _change(exchange: Exchange) -> None:
    """Other work is needed than planned, so Max gives another order."""
    display.say(
        "Below the old tiles, the ends of 6 rafters are rotten. Nobody could see that "
        "before. Max wants them repaired, Holzer offers a price, and Max agrees "
        "(change order, Nachtrag, § 650b BGB)."
    )
    repair = gaeb.ChangeOrder(
        number="1",
        phase="CallChangOrder",
        status="Filed",
        initiator="Owner",
        reasons=bills.text("Rotten rafter ends, found after the tiles were removed"),
    )
    entry = bills.LIBRARY["03"][1]["0060"]
    item = gaeb.Item(
        number="0010",
        quantity="6",
        unit=entry.unit,
        change_order=gaeb.ChangeOrderMark(number="1", status="Filed"),
        description=bills.describe(entry.outline, entry.detail),
        catalogue_assignments=costs.assign(entry.group),
    )
    package = exchange.package(MAX, "roof")
    (order,) = exchange.documents(MAX, "roof", "order")
    tender, _ = package.create_tender(order)
    title = bills.category("10", "Change orders", gaeb.Entry.Item(item))
    tender = bills.only_titles(tender, ()).insert_entry(title)
    tender = tender.__replace__(award=tender.award.__replace__(change_orders=(repair,)))
    received = exchange.send(tender, MAX, HOLZER, "roof", "2027-08-16", "Tender change")

    bid, _ = exchange.package(HOLZER, "roof").create_bid(received)
    bid = sign(fill_in(bid, {"10.0010": "268.00"}), HOLZER)
    bid = exchange.send(bid, HOLZER, MAX, "roof", "2027-08-17", "Bid change")

    decision, _ = package.create_order(bid)
    approved = gaeb.ChangeOrderMark(number="1", status="Approved")
    decision = gaeb.edit(
        decision, gaeb.Item, lambda it: it.__replace__(change_order=approved)
    )
    repair = repair.__replace__(
        phase="SupplAgree", status="Approved", date="2027-08-18"
    )
    decision = decision.__replace__(
        client=order.client,
        award=order.award.__replace__(change_orders=(repair,)),
    )
    exchange.send(decision, MAX, HOLZER, "roof", "2027-08-18", "Order change")


def _bill(
    exchange: Exchange,
    trade: str,
    rows: dict[str, tuple[gaeb.QuantityDeterminationLine, ...]],
    contractor: Party,
    date: str,
) -> None:
    """A contractor measures all its work and sends one invoice."""
    package = exchange.package(contractor, trade)
    (order,) = exchange.documents(contractor, trade, "order")
    period = PERIODS[trade]
    measured = measure(package, order, rows, contractor, period)
    measured = exchange.send(
        measured, contractor, MAX, trade, date, f"Measurement {trade}"
    )
    invoice, _ = package.create_invoice(order, [measured])
    invoice = with_shares(
        invoice,
        "final account",
        number=f"{contractor.short}-{date[:4]}-1",
        date=date,
        sequence_number="1",
        service_start=period[0],
        service_end=period[1],
        issuer=contractor.as_issuer(),
        recipient=MAX.as_issuer(),
    )
    exchange.send(invoice, contractor, MAX, trade, date, f"Invoice {trade}")


def _gutters(exchange: Exchange) -> None:
    """Spengler does its part and bills it to Holzer."""
    display.say(
        "The gutters come last. Spengler does them for Holzer, for the prices of the main "
        "contract. Between two companies, an e-invoice is the rule. It has no place for "
        "the bill of quantities, so a supplement goes with it. This is a contract of its own. "
        "Max gets no file of it."
    )
    order = exchange.documents(HOLZER, "roof", "order")[0]
    part = bills.only_titles(order, ("05",)).__replace__(
        client=HOLZER.as_partner("gutters"), contractor=SPENGLER.as_partner()
    )
    part = exchange.send(
        part, HOLZER, SPENGLER, "gutters", "2027-10-18", "Order gutters"
    )
    package = exchange.package(SPENGLER, "gutters")
    period = ("2027-10-20", "2027-10-22")
    measured = measure(package, part, GUTTERS, SPENGLER, period)
    measured = exchange.send(
        measured, SPENGLER, HOLZER, "gutters", "2027-10-22", "Measurement gutters"
    )
    supplement, _ = package.create_invoice_supplement(part, [measured])
    details = (supplement.invoice or gaeb.Invoice()).__replace__(
        number="S-2027-412",
        service_start=period[0],
        service_end=period[1],
        issuer=SPENGLER.as_issuer(),
    )
    supplement = supplement.__replace__(invoice=details)
    exchange.send(
        supplement, SPENGLER, HOLZER, "gutters", "2027-10-25", "Supplement gutters"
    )


def _final_invoice(exchange: Exchange) -> None:
    """Holzer bills all work, and the architect checks the invoice for Max."""
    display.say(
        "The roof is ready too. The last rows use results of the first measurement, such "
        "as the area of the roof. The final invoice contains all rows and the change order, "
        "less what Max has paid."
    )
    period = ("2027-08-30", "2027-10-29")
    package = exchange.package(HOLZER, "roof")
    order = exchange.documents(HOLZER, "roof", "order")[0]
    last = measure(package, order, ROOF_UNTIL_OCTOBER, HOLZER, period, (PHOTO,))
    exchange.send(last, HOLZER, MAX, "roof", "2027-11-02", "Measurement roof 2")
    measured = [
        document
        for work in ("roof", "gutters")
        for document in exchange.documents(HOLZER, work, "quantity determination")
    ]
    invoice, _ = package.create_invoice(order, measured)
    paid = exchange.documents(HOLZER, "roof", "invoice")[0].invoice
    payment = gaeb.InvoiceShare(
        kind="amount payments received",
        name=f"Paid for {paid.number}",
        amount=paid.total_gross,
        counterclaim="Yes",
    )
    invoice = with_shares(
        invoice,
        "final account",
        payment,
        number="H-27-131",
        date="2027-11-05",
        sequence_number="2",
        service_start=paid.service_start,
        service_end=period[1],
        issuer=HOLZER.as_issuer(),
        recipient=MAX.as_issuer(),
    )
    invoice = exchange.send(
        invoice, HOLZER, MAX, "roof", "2027-11-05", "Invoice roof 2"
    )
    display.invoice(invoice)

    display.say(
        "The architect checks the invoice for Max. There are signed time sheets for 16 hours "
        "only, not for 18. Holzer gets the checked invoice back."
    )

    def check(item: gaeb.Item) -> gaeb.Item:
        if not item.flags.hourly:
            return item
        note = gaeb.AuditNote(
            status="partially approved",
            date="2027-11-12",
            text="16 of 18 hours are signed",
        )
        return item.__replace__(billed_quantity="16", audit_notes=(note,))

    copy = exchange.documents(ARCHITECT, "roof", "invoice")[-1]
    checked = gaeb.edit(copy, gaeb.Item, check)
    checked = with_shares(checked, "reviewed invoice", payment)
    checked = exchange.send(
        checked, MAX, HOLZER, "roof", "2027-11-12", "Checked invoice roof 2"
    )
    display.shares(checked.invoice)


def build(exchange: Exchange, stages: dict[str, costs.Costs]) -> None:
    """The companies do their work, and Max pays for it."""
    display.chapter("4  Construction (LPH 8): the work is done, measured and paid")
    _order_tiles(exchange)
    _change(exchange)
    _first_invoice(exchange)

    display.say(
        "The order of the work matters: first the windows, then the holes for the "
        "ventilation, and then the insulation around both. All use the scaffold of Holzer."
    )
    _bill(exchange, "windows", WINDOWS, KLAR, "2027-09-13")
    _bill(exchange, "ventilation", VENTILATION, CONSORTIUM, "2027-09-27")
    _bill(exchange, "facade", FACADE, PUTZ, "2027-10-18")
    _gutters(exchange)
    _final_invoice(exchange)

    display.say("Now it is clear what the renovation has really cost.")
    invoices = [
        exchange.documents(ARCHITECT, trade, "invoice")[-1] for trade in bills.TRADES
    ]
    actual = costs.add(costs.FEE, *map(costs.of_bill, invoices))
    final = planning.cost_document(
        "cost determination",
        costs.title("Final costs"),
        "2027-11-19",
        planning.lump_sums(actual),
    )
    final = exchange.send(final, ARCHITECT, MAX, "house", "2027-11-19", "Final costs")
    stages["Final costs"] = costs.of_elements(final)
    display.costs(stages, costs.BUDGET)
