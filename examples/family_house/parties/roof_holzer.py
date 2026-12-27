"""Holzer, a carpenter: buys the tiles, builds the roof, and has a subcontractor."""

from decimal import Decimal

import bimrails_gaeb as gaeb
from shared import display
from shared.bills import change, complete_bid, find_item, only_titles
from shared.contacts import HOLZER, MAX, NORD, SPENGLER
from shared.costs import EURO, VAT
from shared.folders import Folder
from shared.invoicing import complete_invoice
from shared.measuring import enter_measurements, row
from shared.texts import describe

ROOF = Folder(HOLZER, "roof")
GUTTERS = Folder(HOLZER, "gutters")


def ask_for_tiles() -> None:
    """Holzer asks its supplier for the price of the roof tiles: 12 for each square metre of the
    tender.
    """
    tiles = find_item(ROOF.last("tender"), ROOF_TILES)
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
    ROOF.send(inquiry, NORD, "2027-05-24", "Inquiry tiles")


def bid() -> None:
    """Holzer puts the tiles, a markup and its own work into one unit price. It gives a discount
    of 2 %, and a cash discount (Skonto) of 3 % on every invoice that is paid within 14 days.
    """
    (article,) = ROOF.last("quotation").order.items
    per_tile = Decimal(article.net_price) / Decimal(article.price_basis)
    tiles = per_tile * TILES_PER_M2
    work = Decimal(PRICES[ROOF_TILES])
    price = work + tiles * (1 + MARKUP_ON_TILES)
    display.say(
        f"{TILES_PER_M2} tiles per square metre: {display.euro(tiles)}, plus "
        f"{MARKUP_ON_TILES:.0%} and {display.euro(work)} for the work: {display.euro(price)}"
    )

    tender = ROOF.last("tender")
    draft, _ = ROOF.package().create_bid(tender)
    offer = complete_bid(
        draft,
        HOLZER,
        PRICES | {ROOF_TILES: f"{price:.2f}"},
        product="Nord ZR-2846, natural red",
        discount="2",
    )
    offer = change(offer, gaeb.MarkupItem, markup="2.5")
    offer = change(offer, gaeb.AwardInfo, cash_discounts=CASH_DISCOUNT)
    ROOF.send(offer, MAX, "2027-06-14", "Bid roof Holzer")


def confirm_order() -> None:
    """Holzer confirms that it accepts the order without changes (Auftragsbestätigung)."""
    order = ROOF.last("order")
    confirmation, _ = ROOF.package().create_order_confirmation(order)
    ROOF.send(confirmation, MAX, "2027-07-05", "Confirmation roof")


def order_tiles() -> None:
    """Holzer orders the tiles, and some more because a few will break."""
    quotation = ROOF.last("quotation")
    draft, _ = ROOF.package().create_purchase_order(quotation)
    purchase = change(draft, gaeb.OrderItem, quantity="1560")
    purchase = change(
        purchase,
        gaeb.Order,
        order_number="B-27-201",
        delivery_kind="fixed",
        delivery=gaeb.DueDate(date="2027-08-23"),
        delivery_place=gaeb.NamedAddress(address=MAX.address),
    )
    ROOF.send(purchase, NORD, "2027-07-12", "Purchase of tiles")


def order_gutters() -> None:
    """Spengler installs the gutters as a subcontractor (Nachunternehmer), for the prices of the
    main contract. Max gets no file of this contract. The order contains no VAT, because between
    two building companies the customer pays it to the state (§ 13b UStG).
    """
    main = _main_order()
    bill = main.bill_of_quantities
    order = main.__replace__(
        client=HOLZER.as_partner("gutters"),
        contractor=SPENGLER.as_partner(),
        award=main.award.__replace__(
            contract_number="H-gutters", contract_date="2027-07-19", cash_discounts=()
        ),
        bill_of_quantities=bill.__replace__(
            name="gutters",
            title="House: gutters",
            totals=bill.totals.__replace__(vat_percent=None),
        ),
    )
    order = only_titles(order, ["05"])
    GUTTERS.send(order, SPENGLER, "2027-07-19", "Order gutters")


def bid_for_change() -> None:
    """Holzer offers a price for the repair of the rafters."""
    tender = ROOF.last("tender")
    draft, _ = ROOF.package().create_bid(tender)
    offer = complete_bid(draft, HOLZER, {"10.0010": "268.00"})
    ROOF.send(offer, MAX, "2027-08-17", "Bid change")


def measure_august() -> None:
    """Holzer and Linden measure together what was done in August (Aufmaß). This is a quantity
    determination (31) again, now with the finished work instead of the drawings.
    """
    draft, _ = ROOF.package().create_quantity_determination(_main_order())
    measured = enter_measurements(
        draft, DONE_IN_AUGUST, HOLZER, ("2027-08-02", "2027-08-27")
    )
    ROOF.send(measured, MAX, "2027-08-30", "Measurement roof 1")
    display.quantities("Measured by Holzer", measured)


def send_first_invoice() -> None:
    """Holzer sends an interim invoice (Abschlagsrechnung). As agreed, Max keeps 5 % as security
    until the end. The cash discount comes from the order.
    """
    measured = ROOF.last("quantity determination")
    draft, _ = ROOF.package().create_invoice(_main_order(), [measured])
    gross = draft.bill_of_quantities.totals.total_gross
    security = gaeb.InvoiceShare(
        kind="security deposit",
        name="Security deposit 5 %",
        amount=str(round(gross * 5 / 100, 2)),
        counterclaim="Yes",
    )
    invoice = complete_invoice(
        draft,
        HOLZER,
        [measured],
        "H-27-088",
        "2027-08-31",
        kind="deduction",  # the name that GAEB gives an interim invoice
        less=security,
    )
    ROOF.send(invoice, MAX, "2027-08-31", "Invoice roof 1")
    display.shares(invoice.invoice)


def measure_rest() -> None:
    """Holzer measures the rest of the roof. Some rows use the results of August, such as the area
    of the roof.
    """
    # The photo needs this version. The older ones have no place for it.
    draft, _ = ROOF.package().create_quantity_determination(
        _main_order(), version="3.3-2023"
    )
    measured = enter_measurements(
        draft, DONE_LATER, HOLZER, ("2027-08-30", "2027-10-29"), [PHOTO]
    )
    ROOF.send(measured, MAX, "2027-11-02", "Measurement roof 2")


def send_final_invoice() -> None:
    """Max has accepted the roof (Abnahme). The final invoice (Schlussrechnung) contains all
    measured work, also the gutters and the change order, less the first invoice.
    """
    measured = [
        *ROOF.documents("quantity determination"),
        *GUTTERS.documents("quantity determination"),
    ]
    draft, _ = ROOF.package().create_invoice(_main_order(), measured)
    # The full amount is deducted, even if Max has used the cash discount:
    # https://www.bauprofessor.de/schlussrechnung/
    first = ROOF.last("invoice").invoice
    vat = round(Decimal(first.total_gross) * int(VAT) / (100 + int(VAT)), 2)
    paid = gaeb.InvoiceShare(
        kind="amount payments received",
        name=f"Paid for {first.number}, with {vat} € VAT",
        amount=first.total_gross,
        counterclaim="Yes",
    )
    invoice = complete_invoice(
        draft,
        HOLZER,
        measured,
        "H-27-131",
        "2027-11-05",
        sequence_number="2",
        less=paid,
    )
    ROOF.send(invoice, MAX, "2027-11-05", "Invoice roof 2")
    display.invoice(invoice)


def _main_order() -> gaeb.Document:
    """The first order. A later one is only for a change."""
    return ROOF.documents("order")[0]


ROOF_TILES = "04.0020"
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
    ROOF_TILES: "29.18",  # only the work
    "04.0030": "62.79",
    "04.0040": "1101.48",
    "05.0010": "45.59",
    "05.0020": "73.54",
    "05.0030": "35.69",
    "09.0010": "55.36",
}
TILES_PER_M2 = 12
MARKUP_ON_TILES = Decimal("0.12")
CASH_DISCOUNT = [gaeb.CashDiscount(days="14", day_kind="calendar days", percent="3")]
DONE_IN_AUGUST = {
    "01.0010": row(1, "0.5"),
    "01.0020": row(2, "2*(11+9)*5.9"),
    "02.0010": row(3, "2*9.8*6.3"),
    "02.0020": row(4, "3.6+3.3", "Weighing slips 1 and 2"),
    "03.0010": row(5, "2*12*6.3"),
}
DONE_LATER = {
    "01.0010": row(11, "0.5"),
    "01.0030": row(12, "0002A0*8", "8 more weeks"),
    "03.0020": row(13, "2*8.9*5.7"),
    "03.0030": row(14, "0013A0"),
    "03.0040": row(15, "0003A0"),
    "03.0050": row(16, "2*9.8"),
    "04.0010": row(17, "0003A0"),
    "04.0020": row(18, "0003A0-2*0.78*1.18", "Less 2 windows"),
    "04.0030": row(19, "9.8"),
    "04.0040": row(20, "2"),
    "09.0010": row(21, "8+6+4", "Time sheets 1 to 3"),
    "10.0010": row(22, "4+2", "#Bild rafter.png"),
}
# One pixel stands for the photo of the site manager.
PHOTO = gaeb.Attachment(
    name="rafter.png",
    description="Rotten end of a rafter",
    format="image/png",
    data="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAA"
    "AABJRU5ErkJggg==",
)
