"""Chapter 3: who does it? Bids, a price comparison and the orders."""

from collections.abc import Mapping
from decimal import Decimal
from typing import NamedTuple

import bimrails_gaeb as gaeb
import costs
import display
import prices
from bills import SITE, describe, text
from project import (
    EURO,
    HOLZER,
    KESSLER,
    KLAR,
    NORD,
    SPAN,
    SPENGLER,
    TOWN,
    Exchange,
    Party,
)
from tendering import Tenders


def fill_in(document: gaeb.Document, answers: Mapping[str, str]) -> gaeb.Document:
    """The bidder enters the unit prices."""

    def price(item: gaeb.Item) -> gaeb.Item:
        answer = answers.get(item.full_number)
        return item.__replace__(price=gaeb.Price(unit=answer)) if answer else item

    return gaeb.edit(document, gaeb.Item, price)


def answer(document: gaeb.Document, product: str) -> gaeb.Document:
    """The bidder names the product that the tender asks for."""

    def name(gap: gaeb.TextComplement) -> gaeb.TextComplement:
        return gap.__replace__(body=text(product), empty=None)

    return gaeb.edit(document, gaeb.TextComplement, name)


def sign(
    bid: gaeb.Document, bidder: Party, discount: str | None = None
) -> gaeb.Document:
    """The bidder adds the VAT, a discount on the whole bill, and the own name."""
    bill = bid.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=costs.VAT, discount_percent=discount)
    return bid.__replace__(
        contractor=bidder.as_partner(),
        bill_of_quantities=bill.__replace__(totals=totals),
    )


def _tender(
    package: gaeb.WorkPackage, number: str, opening: str, period_end: str
) -> gaeb.Document:
    """The town turns the priced bill into a tender, which has no prices."""
    tender, _ = package.create_tender(package.documents[-1])
    tender = tender.__replace__(
        client=TOWN.as_partner(number),
        award=gaeb.AwardInfo(
            procedure="OpenCall",
            currency=EURO,
            opening_date=opening,
            opening_time="10:00:00",
            award_period_end=period_end,
            submission_place="Town hall, room 12",
        ),
        sites=(gaeb.Site(construction=gaeb.NamedAddress(address=SITE)),),
    )
    package.add(tender)
    return tender


def _ask_for_tiles(exchange: Exchange, tender: gaeb.Document) -> gaeb.Document:
    """Holzer needs the price of the tiles. Returns the quotation of the supplier."""
    tiles = next(
        it for it in gaeb.find_all(tender, gaeb.Item) if it.full_number == "04.0020"
    )
    article = gaeb.OrderItem(
        id="tiles",
        quantity=str(Decimal(tiles.quantity) * prices.TILES_PER_M2),
        unit="St",
        description=describe(
            "Plain tile, natural red", "Plain tile of clay, 18 x 38 cm, round cut."
        ),
        references=(gaeb.OrderItemReference(customer_number=tiles.full_number),),
    )
    inquiry = gaeb.Document(
        version=HOLZER.version,
        kind="price inquiry",
        order=gaeb.Order(
            inquiry_kind="project-inquires",
            inquiry_number="A-27-118",
            quotation_due=gaeb.DueDate(date="2027-06-04"),
            currency=EURO,
            customer=HOLZER.as_issuer(),
            supplier=NORD.as_issuer(),
            items=(article,),
        ),
    )
    inquiry = exchange.send(inquiry, HOLZER, NORD, "2027-05-24", "Inquiry tiles")

    quotation, _ = gaeb.WorkPackage().create_quotation(inquiry)

    def offer(item: gaeb.OrderItem) -> gaeb.OrderItem:
        return item.__replace__(
            article_number="BS-1838-NR",
            list_price="124.00",
            net_price="104.00",
            price_basis="100",
        )

    quotation = gaeb.edit(quotation, gaeb.OrderItem, offer)
    order = quotation.order.__replace__(
        quotation_number="Q-5521", quotation_due=gaeb.DueDate(date="2027-09-30")
    )
    return exchange.send(
        quotation.__replace__(order=order),
        NORD,
        HOLZER,
        "2027-05-31",
        "Quotation tiles",
    )


COST_TYPES = (
    gaeb.CostType(key="W", description=text("Wages"), unit="h", markup="22"),
    gaeb.CostType(key="M", description=text("Material"), markup="12"),
    gaeb.CostType(key="P", description=text("Plant"), markup="10"),
)
HOURLY_WAGE = Decimal(44)


def _calculate(
    document: gaeb.Document, efforts: Mapping[str, prices.Effort], tiles: Decimal
) -> gaeb.Document:
    """One of the partners enters what its items cost, and the prices that follow."""
    markups = {it.key: 1 + Decimal(it.markup) / 100 for it in COST_TYPES}

    def calculate(item: gaeb.Item) -> gaeb.Item:
        effort = efforts.get(item.full_number)
        if effort is None:
            return item
        material = Decimal(effort.material)
        if item.full_number == "04.0020":
            material += tiles
        values = {
            "W": Decimal(effort.hours) * HOURLY_WAGE,
            "M": material,
            "P": Decimal(effort.plant),
        }
        approaches = tuple(
            gaeb.CostApproach(
                cost_type=key,
                quantity=effort.hours if key == "W" else "1",
                value=str(value),
            )
            for key, value in values.items()
            if value
        )
        price = sum(value * markups[key] for key, value in values.items())
        return item.__replace__(
            cost_approaches=approaches, price=gaeb.Price(unit=f"{price:.2f}")
        )

    return gaeb.edit(document, gaeb.Item, calculate)


def _bid_of_holzer(
    exchange: Exchange, tender: gaeb.Document, quotation: gaeb.Document
) -> gaeb.Document:
    """Holzer calculates together with Spengler."""
    (article,) = quotation.order.items
    per_tile = Decimal(article.net_price) / Decimal(article.price_basis)
    tiles = per_tile * prices.TILES_PER_M2

    display.say(
        f"One square metre needs {prices.TILES_PER_M2} tiles, so {display.euro(tiles)}. "
        "Holzer calculates all wood and tiles, the partner Spengler the gutters."
    )
    package = gaeb.WorkPackage([tender])
    calculation, _ = package.create_calculation(tender)
    bill = calculation.bill_of_quantities.__replace__(cost_types=COST_TYPES)
    calculation = calculation.__replace__(bill_of_quantities=bill)
    calculation = _calculate(calculation, prices.HOLZER, tiles)
    calculation = exchange.send(
        calculation, HOLZER, SPENGLER, "2027-06-02", "Calculation roof"
    )
    calculation = _calculate(calculation, prices.SPENGLER, tiles)
    calculation = exchange.send(
        calculation, SPENGLER, HOLZER, "2027-06-07", "Calculation roof with gutters"
    )
    cost_types = calculation.bill_of_quantities.cost_types
    display.say(
        ", ".join(f"{it.description}: {display.euro(it.total)}" for it in cost_types)
    )

    bid, _ = package.create_bid(calculation)
    bid = gaeb.edit(bid, gaeb.MarkupItem, lambda it: it.__replace__(markup="2.5"))
    bid = answer(bid, "Nord BS-1838-NR, natural red")
    return sign(bid, HOLZER, discount="2")


def _roof(
    exchange: Exchange, package: gaeb.WorkPackage
) -> tuple[gaeb.Document, gaeb.Document]:
    """Returns the order, and the quotation for the tiles."""
    tender = _tender(package, "2027-R-01", "2027-06-15", "2027-07-15")
    display.say("[bold]The roof.[/] The town asks two companies for bids.")
    for_holzer = exchange.send(tender, TOWN, HOLZER, "2027-05-20", "Tender roof")
    for_kessler = exchange.send(tender, TOWN, KESSLER, "2027-05-20", "Tender roof")

    quotation = _ask_for_tiles(exchange, for_holzer)
    bid = _bid_of_holzer(exchange, for_holzer, quotation)
    package.add(exchange.send(bid, HOLZER, TOWN, "2027-06-14", "Bid roof Holzer"))

    bid, _ = gaeb.WorkPackage().create_bid(for_kessler)
    bid = answer(fill_in(bid, prices.KESSLER), "Red clay tile, own stock")
    bid = gaeb.edit(bid, gaeb.MarkupItem, lambda it: it.__replace__(markup="1.5"))
    bid = sign(bid, KESSLER)
    package.add(exchange.send(bid, KESSLER, TOWN, "2027-06-14", "Bid roof Kessler"))

    display.say("The architect compares the prices item by item (Preisspiegel).")
    display.comparison(package.compare_bids(), "Bids for the roof")

    display.say(
        "Holzer is cheaper. The monument authority now prefers copper, so the town "
        "awards the alternative instead of the gutter of zinc."
    )
    order, _ = package.create_order(package.documents[-2])

    def decide(item: gaeb.Item) -> gaeb.Item:
        if item.alternative is None:
            return item
        awarded = "BasReject" if item.alternative.number == "0" else "AltAccept"
        alternative = item.alternative.__replace__(awarded=awarded)
        return item.__replace__(alternative=alternative)

    order = gaeb.edit(order, gaeb.Item, decide)
    order = _conclude(exchange, package, order, HOLZER, "2027-R-01", "roof")
    return order, quotation


def _conclude(
    exchange: Exchange,
    package: gaeb.WorkPackage,
    order: gaeb.Document,
    contractor: Party,
    number: str,
    trade: str,
) -> gaeb.Document:
    """The town sends the order, and the contractor confirms it."""
    award = order.award or gaeb.AwardInfo()
    order = order.__replace__(
        client=TOWN.as_partner(number),
        award=award.__replace__(
            contract_number=number,
            contract_date="2027-07-01",
            construction_start="2027-08-02",
            construction_end="2027-10-29",
            warranty_duration="4",
            warranty_unit="Years",
        ),
    )
    received = exchange.send(order, TOWN, contractor, "2027-07-01", f"Order {trade}")
    confirmation, _ = gaeb.WorkPackage().create_order_confirmation(received)
    exchange.send(confirmation, contractor, TOWN, "2027-07-05", f"Confirmation {trade}")
    package.add(order)
    return received


def _alternative_bid_of_klar(tender: gaeb.Document) -> gaeb.Document:
    """Klar repairs the old staircase windows instead of replacing them."""
    bid, _ = gaeb.WorkPackage().create_alternative_bid(tender)
    bid = answer(fill_in(bid, prices.KLAR), "Klar Therm 3, Ug 0.6")

    def change(item: gaeb.Item) -> gaeb.Item:
        match item.full_number:
            case "01.0010":  # the old windows of the staircase stay
                return item.__replace__(
                    alternative_bid_status="Modified", quantity="30"
                )
            case "01.0030":
                return item.__replace__(alternative_bid_status="N/A")
        return item.__replace__(alternative_bid_status="Identical")

    bid = gaeb.edit(bid, gaeb.Item, change)
    repair = gaeb.Item(
        number="0035",
        alternative_bid_status="New",
        quantity="6",
        unit="St",
        price=gaeb.Price(unit="1240.00"),
        description=describe(
            "Repair of the staircase windows",
            "Repair the six old oak windows, new seals and a second pane inside.",
        ),
        catalogue_assignments=costs.assign("334"),
    )
    (title,) = gaeb.find_all(bid, gaeb.Category)
    return bid.insert_entry(gaeb.Entry.Item(repair), into=title.id)


def _windows(exchange: Exchange, package: gaeb.WorkPackage) -> gaeb.Document:
    tender = _tender(package, "2027-R-02", "2027-06-17", "2027-07-15")
    display.say("[bold]The windows.[/] Alternative bids are allowed.")
    for_klar = exchange.send(tender, TOWN, KLAR, "2027-05-20", "Tender windows")
    for_span = exchange.send(tender, TOWN, SPAN, "2027-05-20", "Tender windows")

    bid, _ = gaeb.WorkPackage().create_bid(for_span)
    bid = answer(fill_in(bid, prices.SPAN), "Triple glazing")
    bid = sign(bid, SPAN)
    display.say(
        "The old program of Span adds up wrong. The unit price counts (VOB/A § 16c)."
    )
    bid = exchange.send(
        bid,
        SPAN,
        TOWN,
        "2027-06-16",
        "Bid windows Span",
        damage=lambda xml: xml.replace(b"35550.00", b"33550.00"),
    )
    package.add(bid)

    display.say(
        "Klar does not want to throw the old staircase windows away. They can be "
        "repaired, and that is cheaper. This is an alternative bid (Nebenangebot)."
    )
    bid = _alternative_bid_of_klar(for_klar)
    bid = sign(bid, KLAR)
    bid = exchange.send(bid, KLAR, TOWN, "2027-06-16", "Alternative bid windows Klar")
    package.add(bid)
    display.comparison(package.compare_bids(), "Bids for the windows")

    display.say("The monument authority likes the idea, and the town accepts it.")
    order, _ = package.create_order(bid)
    return _conclude(exchange, package, order, KLAR, "2027-R-02", "windows")


class Contracts(NamedTuple):
    """The orders as the contractors have received them."""

    roof: gaeb.Document
    windows: gaeb.Document
    # The price of the tiles for the roof.
    quotation: gaeb.Document


def award(
    exchange: Exchange, tenders: Tenders, stages: dict[str, costs.Costs]
) -> Contracts:
    """The town gives the work to two companies."""
    display.chapter("3  Bids and award (LPH 7): who does it?")
    roof, quotation = _roof(exchange, tenders.roof)
    windows = _windows(exchange, tenders.windows)
    stages["Contracts"] = costs.add(
        costs.FEE, costs.of_bill(roof), costs.of_bill(windows)
    )
    display.costs(stages, costs.BUDGET)
    return Contracts(roof, windows, quotation)
