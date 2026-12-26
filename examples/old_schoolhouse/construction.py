"""Chapter 4: the work is done, measured, changed and paid."""

from decimal import ROUND_HALF_UP, Decimal

import bills
import bimrails_gaeb as gaeb
import costs
import display
import planning
from award import Contracts, fill_in, sign
from measuring import PHOTO, calculation, measure, remark, with_shares
from project import ARCHITECT, HOLZER, KLAR, NORD, TOWN, Exchange

FIRST_MONTH = {
    "01.0010": (calculation("0.5", "0001A0"),),
    "01.0020": (calculation("(2*24.0+2*12.5)*9.0", "0002A0"),),
    "02.0010": (calculation("2*25.0*9.1", "0003A0"),),
    "02.0020": (remark("Weighing slips 1 to 3"), calculation("8.4+9.1+6.9", "0004A0")),
    "03.0010": (calculation("2*20*8.0", "0005A0"),),
}
# These rows go on, and some use results from the first month.
UNTIL_THE_END = {
    "01.0010": (calculation("0.5", "0011A0"),),
    "01.0030": (remark("4 more weeks"), calculation("0002A0*4", "0012A0")),
    "03.0020": (calculation("2*24.0*8.95", "0013A0"),),
    "03.0030": (calculation("0013A0", "0014A0"),),
    "03.0040": (calculation("0003A0", "0015A0"),),
    "03.0050": (remark("Next to the chimney"), calculation("12.5*1.2", "0016A0")),
    "04.0010": (calculation("0003A0", "0017A0"),),
    "04.0020": (remark("Less 4 windows"), calculation("0003A0-4*0.78*1.18", "0018A0")),
    "04.0030": (calculation("25.0", "0019A0"),),
    "04.0040": (calculation("4", "0020A0"),),
    "05.0020": (calculation("2*25.0", "0021A0"),),
    "05.0030": (calculation("4*9.0", "0022A0"),),
    "06.0010": (remark("Time sheets 1 to 3"), calculation("8+8+10", "0023A0")),
    "07.0010": (remark("#Bild rafter.png"), calculation("9+5", "0024A0")),
}
ALL_WINDOWS = {
    "01.0010": (calculation("30", "0001A0"),),
    "01.0020": (calculation("30", "0002A0"),),
    "01.0035": (calculation("6", "0003A0"),),
    "01.0040": (calculation("36", "0004A0"),),
    "01.0050": (calculation("36", "0005A0"),),
}


def _order_tiles(exchange: Exchange, quotation: gaeb.Document) -> None:
    """Holzer orders the tiles, with some more for breakage."""
    trade = gaeb.WorkPackage([quotation])
    purchase, _ = trade.create_purchase_order(quotation)
    purchase = gaeb.edit(
        purchase, gaeb.OrderItem, lambda it: it.__replace__(quantity="16800")
    )
    order = purchase.order.__replace__(
        order_number="B-27-201",
        delivery_kind="fixed",
        delivery=gaeb.DueDate(date="2027-09-06"),
        delivery_place=gaeb.NamedAddress(address=bills.SITE),
    )
    purchase = purchase.__replace__(order=order)
    purchase = exchange.send(purchase, HOLZER, NORD, "2027-07-12", "Purchase of tiles")

    confirmation, _ = trade.create_purchase_order_confirmation(purchase)
    order = confirmation.order.__replace__(confirmation_number="C-9034")
    exchange.send(
        confirmation.__replace__(order=order),
        NORD,
        HOLZER,
        "2027-07-14",
        "Confirmation of tiles",
    )


def _first_invoice(
    exchange: Exchange, package: gaeb.WorkPackage, order: gaeb.Document
) -> gaeb.Document:
    """Measures the work of the first month and bills it. Returns the measurement."""
    period = ("2027-08-02", "2027-08-27")
    measured = measure(package, order, FIRST_MONTH, HOLZER, period)
    measured = exchange.send(
        measured, HOLZER, ARCHITECT, "2027-08-30", "Measurement roof 1"
    )
    display.measurement(measured)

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
        recipient=TOWN.as_issuer(),
    )
    invoice = exchange.send(invoice, HOLZER, TOWN, "2027-08-31", "Invoice roof 1")
    display.shares(invoice.invoice)
    package.add(invoice)
    return measured


def _change(exchange: Exchange, order: gaeb.Document) -> gaeb.Document:
    """Other work is needed than planned. Returns the order for the change."""
    display.say(
        "Below the old tiles, the ends of 14 rafters are rotten. Nobody could see that "
        "before. The town asks Holzer for a price (VOB/B § 2)."
    )
    reasons = bills.text("Rotten rafter ends, found after the tiles were removed")
    rafters = gaeb.ChangeOrder(
        number="1",
        phase="CallChangOrder",
        status="Filed",
        initiator="Owner",
        reasons=reasons,
    )
    entry = bills.LIBRARY["30"][1]["0060"]
    item = gaeb.Item(
        number="0010",
        quantity="14",
        unit=entry.unit,
        change_order=gaeb.ChangeOrderMark(number="1", status="Filed"),
        description=bills.describe(entry.outline, entry.detail),
        catalogue_assignments=costs.assign(entry.group),
    )
    change = gaeb.WorkPackage()
    tender, _ = change.create_tender(order)
    tender = bills.with_titles(
        tender, [bills.category("Change orders", (gaeb.Entry.Item(item),), "07")]
    )
    tender = tender.__replace__(
        award=tender.award.__replace__(change_orders=(rafters,))
    )
    change.add(tender)
    received = exchange.send(tender, TOWN, HOLZER, "2027-09-01", "Tender change 1")

    display.say(
        "Holzer offers a price, and also wants money for a longer way to the landfill. "
        "Nobody has asked for that, so it is an alternative bid with a new item."
    )
    bid, _ = gaeb.WorkPackage().create_alternative_bid(received)
    bid = gaeb.edit(
        fill_in(bid, {"07.0010": "268.00"}),
        gaeb.Item,
        lambda it: it.__replace__(alternative_bid_status="Identical"),
    )
    landfill = gaeb.Item(
        number="0020",
        alternative_bid_status="New",
        quantity="25",
        unit="t",
        price=gaeb.Price(unit="18.00"),
        description=bills.describe(
            "Longer way to the landfill", "The landfill in Musterstadt was closed."
        ),
        catalogue_assignments=costs.assign("396"),
    )
    (title,) = gaeb.find_all(bid, gaeb.Category)
    bid = bid.insert_entry(gaeb.Entry.Item(landfill), into=title.id)
    bid = exchange.send(sign(bid, HOLZER), HOLZER, TOWN, "2027-09-03", "Bid change 1")

    display.say(
        "The town approves the rafters. It rejects the landfill: the way there is the "
        "risk of the contractor."
    )
    decision, _ = change.create_order(bid)
    status = {"0010": ("1", "Approved"), "0020": ("2", "Rejected")}

    def decide(item: gaeb.Item) -> gaeb.Item:
        number, result = status[item.number]
        mark = gaeb.ChangeOrderMark(number=number, status=result)
        return item.__replace__(change_order=mark)

    decision = gaeb.edit(decision, gaeb.Item, decide)
    changes = (
        rafters.__replace__(phase="SupplAgree", status="Approved", date="2027-09-06"),
        gaeb.ChangeOrder(
            number="2",
            phase="SupplBid",
            status="Rejected",
            initiator="Contractor",
            reasons=bills.text("Longer way to the landfill"),
        ),
    )
    decision = decision.__replace__(
        client=TOWN.as_partner("2027-R-01"),
        award=order.award.__replace__(change_orders=changes),
    )
    return exchange.send(decision, TOWN, HOLZER, "2027-09-06", "Order change 1")


def _final_invoice(
    exchange: Exchange,
    package: gaeb.WorkPackage,
    order: gaeb.Document,
    first: gaeb.Document,
) -> gaeb.Document:
    """Bills all work. Returns the invoice that the architect has checked."""
    display.say(
        "The roof is ready. The last rows use results from the first measurement, such as "
        "the area of the roof. The final invoice contains all rows and the change order."
    )
    period = ("2027-08-30", "2027-10-15")
    second = measure(package, order, UNTIL_THE_END, HOLZER, period, (PHOTO,))
    second = exchange.send(
        second, HOLZER, ARCHITECT, "2027-10-18", "Measurement roof 2"
    )
    invoice, _ = package.create_invoice(order, [first, second])
    (paid,) = (it.invoice for it in package.documents if it.kind == "invoice")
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
        date="2027-10-29",
        sequence_number="2",
        service_start=first.bill_of_quantities.quantity_determination.service_start,
        service_end=period[1],
        issuer=HOLZER.as_issuer(),
        recipient=TOWN.as_issuer(),
    )
    invoice = exchange.send(invoice, HOLZER, ARCHITECT, "2027-10-29", "Invoice roof 2")
    display.invoice(invoice)

    display.say(
        "The architect checks the invoice. There are signed time sheets for 24 hours only, "
        "not for 26."
    )

    def check(item: gaeb.Item) -> gaeb.Item:
        if not item.flags.hourly:
            return item
        note = gaeb.AuditNote(
            status="partially approved",
            date="2027-11-05",
            text="24 of 26 hours are signed",
        )
        return item.__replace__(billed_quantity="24", audit_notes=(note,))

    checked = gaeb.edit(invoice, gaeb.Item, check)
    checked = with_shares(checked, "reviewed invoice", payment)
    checked = exchange.send(
        checked, ARCHITECT, TOWN, "2027-11-05", "Checked invoice roof 2"
    )
    display.shares(checked.invoice)
    return checked


def _bill_windows(exchange: Exchange, order: gaeb.Document) -> gaeb.Document:
    """Klar sends an XRechnung, and the bill in a supplement to it."""
    display.say(
        "The windows are ready too. Klar sends an XRechnung. It has no place for the bill, so "
        "a supplement goes with it."
    )
    package = gaeb.WorkPackage([order])
    period = ("2027-09-13", "2027-10-08")
    measured = measure(package, order, ALL_WINDOWS, KLAR, period)
    measured = exchange.send(
        measured, KLAR, ARCHITECT, "2027-10-11", "Measurement windows"
    )
    supplement, _ = package.create_invoice_supplement(order, [measured])
    details = supplement.invoice or gaeb.Invoice()
    details = details.__replace__(
        number="K-2027-412",
        service_start=period[0],
        service_end=period[1],
        issuer=KLAR.as_issuer(),
    )
    return exchange.send(
        supplement.__replace__(invoice=details),
        KLAR,
        TOWN,
        "2027-10-12",
        "Supplement windows",
    )


def _final_costs(exchange: Exchange, actual: costs.Costs) -> gaeb.Document:
    """The architect determines what the building has really cost."""
    sections = {}
    for group, amount in sorted(actual.items()):
        price = gaeb.Price(unit=str(amount))
        entry = planning.element(group, "psch", quantity="1", price=price)
        sections.setdefault(f"{group[:2]}0", []).append(entry)
    fee = planning.section("700", sections.pop("730"))
    groups = [planning.section(group, entries) for group, entries in sections.items()]
    final = planning.cost_document(
        "cost determination",
        "Final costs (Kostenfeststellung)",
        "2027-11-19",
        [planning.section("300", groups), fee],
    )
    return exchange.send(final, ARCHITECT, TOWN, "2027-11-19", "Final costs")


def build(
    exchange: Exchange, contracts: Contracts, stages: dict[str, costs.Costs]
) -> gaeb.Document:
    """Returns the final costs of the project."""
    display.chapter("4  Construction (LPH 8): the work is done, measured and paid")
    _order_tiles(exchange, contracts.quotation)
    package = gaeb.WorkPackage([contracts.roof])
    first = _first_invoice(exchange, package, contracts.roof)
    package.add(_change(exchange, contracts.roof))
    roof = _final_invoice(exchange, package, contracts.roof, first)
    windows = _bill_windows(exchange, contracts.windows)

    display.say("Now it is clear what the building has really cost.")
    actual = costs.add(costs.FEE, costs.of_bill(roof), costs.of_bill(windows))
    final = _final_costs(exchange, actual)
    stages["Final costs"] = costs.of_elements(final)
    display.costs(stages, costs.BUDGET)
    return final
