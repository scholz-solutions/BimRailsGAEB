"""Chapter 3: who does it? Bids, price comparisons and the orders."""

from collections.abc import Mapping, Sequence
from decimal import Decimal

import bills
import bimrails_gaeb as gaeb
import costs
import display
import prices
from bills import describe, text
from project import (
    ARCHITECT,
    BRISE,
    CONSORTIUM,
    EURO,
    HOLZER,
    KERN,
    KESSLER,
    KLAR,
    MAX,
    NORD,
    PUTZ,
    SPAN,
    Exchange,
    Party,
)

# When each trade works. The scaffold of the roof stays until all is ready.
PERIODS = {
    "roof": ("2027-08-02", "2027-10-29"),
    "windows": ("2027-09-06", "2027-09-10"),
    "ventilation": ("2027-09-13", "2027-09-24"),
    "facade": ("2027-09-20", "2027-10-15"),
}


def fill_in(document: gaeb.Document, answers: Mapping[str, str]) -> gaeb.Document:
    """The bidder enters the unit prices."""

    def price(item: gaeb.Item) -> gaeb.Item:
        answer = answers.get(item.full_number)
        return item.__replace__(price=gaeb.Price(unit=answer)) if answer else item

    return gaeb.edit(document, gaeb.Item, price)


def sign(
    bid: gaeb.Document, bidder: Party, product: str = "", discount: str | None = None
) -> gaeb.Document:
    """The bidder names the product and itself, and adds the VAT and a discount."""

    def name(gap: gaeb.TextComplement) -> gaeb.TextComplement:
        return gap.__replace__(body=text(product), empty=None)

    bid = gaeb.edit(bid, gaeb.TextComplement, name)
    bill = bid.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=costs.VAT, discount_percent=discount)
    return bid.__replace__(
        contractor=bidder.as_partner(),
        bill_of_quantities=bill.__replace__(totals=totals),
    )


def _estimate(exchange: Exchange, party: Party, trade: str) -> gaeb.Document:
    """The part of a trade in the priced bill of the house."""
    (estimate,) = exchange.documents(party, "house", "cost estimate")
    return bills.only_titles(estimate, bills.TRADES[trade])


def _tender(exchange: Exchange, trade: str) -> gaeb.Document:
    """The tender of Max for a trade. It has no prices."""
    package = exchange.package(MAX, trade)
    tender, _ = package.create_tender(_estimate(exchange, MAX, trade))
    bill = tender.bill_of_quantities.__replace__(name=trade, title=f"House: {trade}")
    return tender.__replace__(
        client=MAX.as_partner(trade),
        bill_of_quantities=bill,
        award=gaeb.AwardInfo(
            procedure="NegCont",
            currency=EURO,
            opening_date="2027-06-15",
            opening_time="10:00:00",
            award_period_end="2027-07-15",
            submission_place="Max Mustermann",
        ),
        sites=(gaeb.Site(construction=gaeb.NamedAddress(address=MAX.address)),),
    )


def _compare(exchange: Exchange, trade: str, title: str) -> None:
    """The architect compares the bids with each other and with the usual prices."""
    copies = exchange.package(ARCHITECT, trade).documents
    package = gaeb.WorkPackage([_estimate(exchange, ARCHITECT, trade), *copies])
    display.comparison(package.compare_bids(), title)


def _conclude(
    exchange: Exchange, bid: gaeb.Document, contractor: Party, trade: str
) -> gaeb.Document:
    """Max accepts a bid. Returns the order as the contractor reads it."""
    order, _ = exchange.package(MAX, trade).create_order(bid)

    def decide(item: gaeb.Item) -> gaeb.Item:
        if item.alternative is None:
            return item
        awarded = "BasReject" if item.alternative.number == "0" else "AltAccept"
        alternative = item.alternative.__replace__(awarded=awarded)
        return item.__replace__(alternative=alternative)

    order = gaeb.edit(order, gaeb.Item, decide)
    award = order.award or gaeb.AwardInfo()
    start, end = PERIODS[trade]
    order = order.__replace__(
        client=MAX.as_partner(trade),
        award=award.__replace__(
            contract_number=f"M-{trade}",
            contract_date="2027-07-01",
            construction_start=start,
            construction_end=end,
            warranty_duration="5",
            warranty_unit="Years",
        ),
    )
    return exchange.send(order, MAX, contractor, trade, "2027-07-01", f"Order {trade}")


def _ask_for_tiles(exchange: Exchange, tender: gaeb.Document) -> gaeb.Document:
    """Holzer needs the price of the tiles. Returns the quotation of the supplier."""
    (tiles,) = (
        it for it in gaeb.find_all(tender, gaeb.Item) if it.full_number == "04.0020"
    )
    article = gaeb.OrderItem(
        id="tiles",
        quantity=str(Decimal(tiles.quantity) * prices.TILES_PER_M2),
        unit="St",
        description=describe(
            "Roof tile, natural red", "Roof tile of clay, 28 x 46 cm."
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
            customer=gaeb.NamedAddress(address=HOLZER.address),
            supplier=gaeb.NamedAddress(address=NORD.address),
            items=(article,),
        ),
    )
    inquiry = exchange.send(
        inquiry, HOLZER, NORD, "roof", "2027-05-24", "Inquiry tiles"
    )

    quotation, _ = exchange.package(NORD, "roof").create_quotation(inquiry)

    def offer(item: gaeb.OrderItem) -> gaeb.OrderItem:
        return item.__replace__(
            article_number="ZR-2846",
            list_price="160.00",
            net_price="135.00",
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
        "roof",
        "2027-05-31",
        "Quotation tiles",
    )


def _roof(exchange: Exchange) -> None:
    display.say("[bold]The roof.[/] Two companies are asked for bids.")
    tender = _tender(exchange, "roof")
    for_holzer = exchange.send(tender, MAX, HOLZER, "roof", "2027-05-20", "Tender roof")
    for_kessler = exchange.send(
        tender, MAX, KESSLER, "roof", "2027-05-20", "Tender roof"
    )

    quotation = _ask_for_tiles(exchange, for_holzer)
    (article,) = quotation.order.items
    per_tile = Decimal(article.net_price) / Decimal(article.price_basis)
    tiles = per_tile * prices.TILES_PER_M2
    display.say(
        f"One square metre needs {prices.TILES_PER_M2} tiles, so {display.euro(tiles)}. "
        f"Holzer adds {prices.MARKUP_ON_TILES} % and the work."
    )
    work = Decimal(prices.HOLZER["04.0020"])
    price = work + tiles * (1 + Decimal(prices.MARKUP_ON_TILES) / 100)
    bid, _ = exchange.package(HOLZER, "roof").create_bid(for_holzer)
    bid = fill_in(bid, prices.HOLZER | {"04.0020": f"{price:.2f}"})
    bid = gaeb.edit(bid, gaeb.MarkupItem, lambda it: it.__replace__(markup="2.5"))
    bid = sign(bid, HOLZER, "Nord ZR-2846, natural red", discount="2")
    best = exchange.send(bid, HOLZER, MAX, "roof", "2027-06-14", "Bid roof Holzer")

    bid, _ = exchange.package(KESSLER, "roof").create_bid(for_kessler)
    bid = gaeb.edit(bid, gaeb.MarkupItem, lambda it: it.__replace__(markup="1.5"))
    bid = sign(fill_in(bid, prices.KESSLER), KESSLER, "Red clay tile, own stock")
    exchange.send(bid, KESSLER, MAX, "roof", "2027-06-14", "Bid roof Kessler")

    display.say(
        "Max gives the bids to the architect, who compares the prices item by item "
        "(Preisspiegel)."
    )
    _compare(exchange, "roof", "Bids for the roof")
    display.say(
        "Holzer is cheaper. Max takes the alternative with gutters of copper, because he "
        "likes them better."
    )
    order = _conclude(exchange, best, HOLZER, "roof")
    confirmation, _ = exchange.package(HOLZER, "roof").create_order_confirmation(order)
    exchange.send(confirmation, HOLZER, MAX, "roof", "2027-07-05", "Confirmation roof")


def _windows(exchange: Exchange) -> None:
    display.say("[bold]The windows.[/] Again, two companies are asked for bids.")
    tender = _tender(exchange, "windows")
    received = exchange.send(
        tender, MAX, KLAR, "windows", "2027-05-20", "Tender windows"
    )
    bid, _ = exchange.package(KLAR, "windows").create_bid(received)
    bid = sign(fill_in(bid, prices.KLAR), KLAR, "Klar Therm 3, Uw 0.85")
    best = exchange.send(bid, KLAR, MAX, "windows", "2027-06-14", "Bid windows Klar")

    received = exchange.send(
        tender, MAX, SPAN, "windows", "2027-05-20", "Tender windows"
    )
    bid, _ = exchange.package(SPAN, "windows").create_bid(received)
    exchange.send(
        sign(fill_in(bid, prices.SPAN), SPAN, "Span Wood, Uw 0.92"),
        SPAN,
        MAX,
        "windows",
        "2027-06-14",
        "Bid windows Span",
        damage=lambda xml: xml.replace(b"9660.00", b"9060.00"),
    )
    display.say(
        "The old program of Span multiplies wrong: 12 windows for 805 € are not 9,060 €. "
        "The comparison uses the calculated amount."
    )
    _compare(exchange, "windows", "Bids for the windows")
    _conclude(exchange, best, KLAR, "windows")


COST_TYPES = (
    gaeb.CostType(key="W", description=text("Wages"), unit="h", markup="22"),
    gaeb.CostType(key="M", description=text("Material"), markup="12"),
    gaeb.CostType(key="P", description=text("Plant"), markup="10"),
)


def _calculate(
    package: gaeb.WorkPackage,
    tender: gaeb.Document,
    costs_of_items: Mapping[str, Sequence[prices.Cost]],
) -> gaeb.Document:
    """The calculation of one partner: what the items that it does cost."""
    calculation, _ = package.create_calculation(tender)
    bill = calculation.bill_of_quantities.__replace__(cost_types=COST_TYPES)
    calculation = calculation.__replace__(bill_of_quantities=bill)
    for item in gaeb.find_all(calculation, gaeb.Item):
        if item.full_number not in costs_of_items:
            calculation = calculation.remove_entry(item.id)

    def calculate(item: gaeb.Item) -> gaeb.Item:
        approaches = tuple(
            gaeb.CostApproach(
                cost_type=it.cost_type,
                quantity=it.quantity,
                output=it.output,
                value=str(
                    Decimal(it.quantity) * Decimal(it.per_unit) / Decimal(it.output)
                ),
            )
            for it in costs_of_items[item.full_number]
        )
        return item.__replace__(cost_approaches=approaches)

    return gaeb.edit(calculation, gaeb.Item, calculate)


def _prices(*calculations: gaeb.Document) -> dict[str, str]:
    """The unit prices that follow from the calculations of all partners."""
    result = {}
    for calculation in calculations:
        markups = {
            it.key: 1 + Decimal(it.markup) / 100
            for it in calculation.bill_of_quantities.cost_types
        }
        for item in gaeb.find_all(calculation, gaeb.Item):
            price = sum(
                Decimal(it.value) * markups[it.cost_type] for it in item.cost_approaches
            )
            result[item.full_number] = f"{price:.2f}"
    return result


def _ventilation(exchange: Exchange) -> None:
    display.say(
        "[bold]The ventilation.[/] Six units work in pairs for the living room and the "
        "bedrooms. Kitchen and bathroom get exhaust fans, because units that change their "
        "direction would spread the smells."
    )
    tender = _tender(exchange, "ventilation")
    received = exchange.send(
        tender, MAX, BRISE, "ventilation", "2027-05-20", "Tender ventilation"
    )
    display.say(
        "Brise cannot drill the holes through the wall. So it bids together with Kern, as a "
        "consortium (Bietergemeinschaft) that Brise leads. Kern gets the tender, calculates "
        "the drilling in its own program, and sends the costs to Brise as a calculation (52)."
    )
    for_kern = exchange.send(
        received, BRISE, KERN, "ventilation", "2027-05-24", "Tender for partner Kern"
    )
    drilling = exchange.send(
        _calculate(exchange.package(KERN, "ventilation"), for_kern, prices.KERN),
        KERN,
        BRISE,
        "ventilation",
        "2027-06-02",
        "Calculation core drilling",
    )
    display.calculation("Calculated by Kern", drilling)
    display.say(
        "Brise takes this into its own calculation. It checks two things: do both use the "
        "same cost types and markups? And is nothing counted twice? Kern has the sleeves in "
        "its material, so Brise leaves them out."
    )
    package = exchange.package(BRISE, "ventilation")
    units = _calculate(package, received, prices.BRISE)
    display.calculation("Calculated by Brise", units)

    bid, _ = package.create_bid(received)
    bid = fill_in(bid, _prices(drilling, units))
    bid = sign(bid, CONSORTIUM, "Brise Duo, heat recovery 82 %")
    display.say(
        "The unit price of an item is the sum of its last column. Only these prices go into "
        "the bid. The costs stay in the packages of Brise and Kern. Max and the architect "
        "never see them."
    )
    bid = exchange.send(bid, BRISE, MAX, "ventilation", "2027-06-14", "Bid ventilation")
    _compare(exchange, "ventilation", "Bid for the ventilation")
    _conclude(exchange, bid, BRISE, "ventilation")


def _facade(exchange: Exchange) -> None:
    display.say(
        "[bold]The facade.[/] Putz has another idea: boards of EPS insulate as well with "
        "160 mm as mineral wool with 180 mm, and they are cheaper. This is an alternative "
        "bid (Nebenangebot)."
    )
    tender = _tender(exchange, "facade")
    received = exchange.send(tender, MAX, PUTZ, "facade", "2027-05-20", "Tender facade")
    bid, _ = exchange.package(PUTZ, "facade").create_alternative_bid(received)

    def change(item: gaeb.Item) -> gaeb.Item:
        if item.full_number != "07.0030":
            return item.__replace__(alternative_bid_status="Identical")
        boards = describe(
            "Insulation of EPS, 160 mm",
            "Boards of EPS, 0.032 W/(mK), glued and dowelled, so that the U-value of the "
            "wall is at most 0.20 W/(m2K).",
        )
        return item.__replace__(alternative_bid_status="Modified", description=boards)

    bid = gaeb.edit(fill_in(bid, prices.PUTZ), gaeb.Item, change)
    bid = exchange.send(
        sign(bid, PUTZ), PUTZ, MAX, "facade", "2027-06-14", "Alternative bid facade"
    )
    _compare(exchange, "facade", "Bid for the facade")
    display.say("The U-value stays the same, so Max accepts the idea.")
    _conclude(exchange, bid, PUTZ, "facade")


def award(exchange: Exchange, stages: dict[str, costs.Costs]) -> None:
    """Max gives an order for each trade."""
    display.chapter("3  Bids and award (LPH 7): who does it?")
    display.say(
        "Max is the client, so he sends the tenders and gets the bids, and every contract is "
        "his. The architect advises him and gets a copy of each file."
    )
    _roof(exchange)
    _windows(exchange)
    _ventilation(exchange)
    _facade(exchange)
    display.say(
        "The prices are agreed now. The contracts replace the estimated prices."
    )
    orders = [
        order
        for trade in bills.TRADES
        for order in exchange.documents(ARCHITECT, trade, "order")
    ]
    stages["Contracts"] = costs.add(costs.FEE, *map(costs.of_bill, orders))
    display.costs(stages, costs.BUDGET)
