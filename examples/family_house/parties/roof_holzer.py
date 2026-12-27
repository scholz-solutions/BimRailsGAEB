"""Holzer, the carpenter: buys the tiles, builds the roof, and has a subcontractor."""

from decimal import ROUND_HALF_UP, Decimal

import bimrails_gaeb as gaeb
from shared import display
from shared.bills import fill_in, find_item, only_titles, sign
from shared.contacts import HOLZER, MAX, NORD, SPENGLER
from shared.costs import EURO
from shared.measuring import calculation, measure, remark, with_details, with_shares
from shared.office import Office
from shared.texts import describe

OFFICE = Office(HOLZER)


def ask_for_tiles() -> None:
    """Holzer needs the price of the tiles before it can bid. The square metres of the tender
    become a number of tiles, and Holzer asks its supplier.
    """
    tiles = find_item(OFFICE.last("roof", "tender"), "04.0020")
    article = gaeb.OrderItem(
        id="tiles",
        quantity=str(Decimal(tiles.quantity) * TILES_PER_M2),
        unit="St",
        description=describe(
            "Roof tile, natural red", "Roof tile of clay, 28 x 46 cm."
        ),
        references=(gaeb.OrderItemReference(customer_number=tiles.full_number),),
    )
    inquiry = gaeb.Document(
        version=NORD.version,
        kind="price inquiry",
        order=gaeb.Order(
            inquiry_kind="project-inquires",
            inquiry_number="A-27-118",
            quotation_due=gaeb.DueDate(date="2027-06-04"),
            currency=EURO,
            customer=gaeb.NamedAddress(address=HOLZER.address),
            supplier=gaeb.NamedAddress(address=NORD.address),
            items=(article,),
        ),
    )
    OFFICE.send(inquiry, NORD, "roof", "2027-05-24", "Inquiry tiles")


def bid() -> None:
    """Holzer adds a markup and its own work to the price of the tiles. That is one unit price
    in the bid. Max does not see what the tiles cost. Holzer also offers a cash discount
    (Skonto) of 3 % if Max pays an invoice within 14 days.
    """
    (article,) = OFFICE.last("roof", "quotation").order.items
    per_tile = Decimal(article.net_price) / Decimal(article.price_basis)
    tiles = per_tile * TILES_PER_M2
    work = Decimal(PRICES["04.0020"])
    price = work + tiles * (1 + Decimal(MARKUP_ON_TILES) / 100)
    display.say(
        f"{TILES_PER_M2} tiles per square metre: {display.euro(tiles)}, plus "
        f"{MARKUP_ON_TILES} % and {display.euro(work)} for the work: {display.euro(price)}"
    )
    offer, _ = OFFICE.package("roof").create_bid(OFFICE.last("roof", "tender"))
    offer = fill_in(offer, PRICES | {"04.0020": f"{price:.2f}"})
    offer = gaeb.edit(offer, gaeb.MarkupItem, lambda it: it.__replace__(markup="2.5"))
    offer = sign(offer, HOLZER, "Nord ZR-2846, natural red", discount="2")
    award = (offer.award or gaeb.AwardInfo()).__replace__(cash_discounts=TERMS)
    offer = offer.__replace__(award=award)
    OFFICE.send(offer, MAX, "roof", "2027-06-14", "Bid roof Holzer")


def confirm_order() -> None:
    """Holzer confirms the order."""
    order = OFFICE.last("roof", "order")
    confirmation, _ = OFFICE.package("roof").create_order_confirmation(order)
    OFFICE.send(confirmation, MAX, "roof", "2027-07-05", "Confirmation roof")


def order_tiles() -> None:
    """Holzer orders the tiles, with some more for breakage."""
    quotation = OFFICE.last("roof", "quotation")
    purchase, _ = OFFICE.package("roof").create_purchase_order(quotation)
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
    OFFICE.send(purchase, NORD, "roof", "2027-07-12", "Purchase of tiles")


def bid_for_change() -> None:
    """Holzer offers a price for the repair of the rafters. The cash discount is agreed already,
    so it is not in this bid again.
    """
    offer, _ = OFFICE.package("roof").create_bid(OFFICE.last("roof", "tender"))
    offer = sign(fill_in(offer, {"10.0010": "268.00"}), HOLZER)
    OFFICE.send(offer, MAX, "roof", "2027-08-17", "Bid change")


def measure_first_month() -> None:
    """The scaffold is up and the old roof is open. At the end of the month, Holzer and the
    architect measure what is done (Aufmaß). This is again a 31, but now with the work that was
    done instead of the drawings.
    """
    package = OFFICE.package("roof")
    order = OFFICE.documents("roof", "order")[0]
    period = ("2027-08-02", "2027-08-27")
    measured = measure(package, order, ROOF_IN_AUGUST, HOLZER, period)
    OFFICE.send(measured, MAX, "roof", "2027-08-30", "Measurement roof 1")
    display.quantities("Measured by Holzer", measured)


def bill_first_month() -> None:
    """The contract says that Max keeps 5 % as security until all is ready. The invoice contains
    the cash discount of the order.
    """
    package = OFFICE.package("roof")
    order = OFFICE.documents("roof", "order")[0]
    measured = OFFICE.last("roof", "quantity determination")
    invoice, _ = package.create_invoice(order, [measured])
    gross = invoice.bill_of_quantities.totals.total_gross
    security = gaeb.InvoiceShare(
        kind="security deposit",
        name="Security deposit 5 %",
        amount=str((gross / 20).quantize(Decimal("0.01"), ROUND_HALF_UP)),
        counterclaim="Yes",
    )
    invoice = with_shares(invoice, "deduction", security)
    invoice = with_details(invoice, HOLZER, [measured], "H-27-088", "2027-08-31")
    OFFICE.send(invoice, MAX, "roof", "2027-08-31", "Invoice roof 1")
    display.shares(invoice.invoice)


def order_gutters() -> None:
    """The gutters come last. Spengler does them for Holzer, for the prices of the main contract.
    This is a contract of its own. Max gets no file of it.
    """
    order = OFFICE.documents("roof", "order")[0]
    part = only_titles(order, ("05",)).__replace__(
        client=HOLZER.as_partner("gutters"),
        contractor=SPENGLER.as_partner(),
        award=order.award.__replace__(cash_discounts=()),
    )
    OFFICE.send(part, SPENGLER, "gutters", "2027-10-18", "Order gutters")


def measure_rest() -> None:
    """The roof is ready too. The last rows use results of the first measurement, such as the
    area of the roof.
    """
    package = OFFICE.package("roof")
    order = OFFICE.documents("roof", "order")[0]
    period = ("2027-08-30", "2027-10-29")
    last = measure(package, order, ROOF_UNTIL_OCTOBER, HOLZER, period, (PHOTO,))
    OFFICE.send(last, MAX, "roof", "2027-11-02", "Measurement roof 2")


def bill_all() -> None:
    """The final invoice contains all rows, those of Spengler too, and the change order, less the
    first invoice, which Max has paid. The cash discount also applies to the change order.
    """
    package = OFFICE.package("roof")
    order = OFFICE.documents("roof", "order")[0]
    measured = [
        document
        for work in ("roof", "gutters")
        for document in OFFICE.documents(work, "quantity determination")
    ]
    invoice, _ = package.create_invoice(order, measured)
    paid = OFFICE.last("roof", "invoice").invoice
    # This is the full amount, even if Max has deducted the cash discount.
    payment = gaeb.InvoiceShare(
        kind="amount payments received",
        name=f"Paid for {paid.number}",
        amount=paid.total_gross,
        counterclaim="Yes",
    )
    invoice = with_shares(invoice, "final account", payment)
    invoice = with_details(invoice, HOLZER, measured, "H-27-131", "2027-11-05", "2")
    OFFICE.send(invoice, MAX, "roof", "2027-11-05", "Invoice roof 2")
    display.invoice(invoice)


PRICES = {
    "01.0010": "1753.80",
    "01.0020": "9.46",
    "01.0030": "0.33",
    "02.0010": "14.86",
    "02.0020": "105.54",
    "03.0010": "18.48",
    "03.0020": "35.30",
    "03.0030": "10.43",
    "03.0040": "51.99",
    "03.0050": "57.95",
    "04.0010": "13.07",
    # Only the work. The tiles come on top, with the price of the supplier.
    "04.0020": "29.18",
    "04.0030": "62.79",
    "04.0040": "1101.48",
    "05.0010": "45.59",
    "05.0020": "73.54",
    "05.0030": "35.69",
    "09.0010": "55.36",
}
TILES_PER_M2 = 12
MARKUP_ON_TILES = 12
# Whoever pays an invoice of Holzer within 14 days may deduct 3 % (Skonto).
TERMS = (gaeb.CashDiscount(days="14", day_kind="calendar days", percent="3"),)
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
# A small photo. A real one would come from the camera of the site manager.
PHOTO = gaeb.Attachment(
    name="rafter.png",
    description="Rotten end of a rafter",
    format="image/png",
    data="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAA"
    "AABJRU5ErkJggg==",
)
