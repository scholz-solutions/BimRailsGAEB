"""Chapter 5: the building is in use, and the town needs somebody for small repairs."""

import bills
import bimrails_gaeb as gaeb
import display
import planning
from bills import text
from measuring import calculation, measure, remark, with_shares
from project import (
    ARCHITECT,
    EURO,
    HOLZER,
    INSTITUTE,
    KESSLER,
    TOWN,
    Exchange,
    Party,
)

FIRE_STATION = gaeb.Address(
    name="Fire station",
    street="Spritzenweg 2",
    postal_code="99999",
    city="Musterstadt",
)
CALLED_OFF = {"01.0010": "20", "01.0030": "4", "02.0010": "3"}
REPAIRED = {
    "01.0010": (remark("South side"), calculation("11+7", "0001A0")),
    "01.0030": (calculation("3.5", "0002A0"),),
    "02.0010": (remark("Time sheet 1"), calculation("2*1.5", "0003A0")),
}


def _share_costs(exchange: Exchange, final: gaeb.Document) -> None:
    """The next architect starts with what this building has cost."""
    catalogue, _ = gaeb.WorkPackage().create_cost_catalogue(final)
    building = catalogue.cost_determination.content[0].value
    actual = {
        it.value.full_number: it.value.totals.total_net for it in building.content
    }
    elements = (
        planning.element(
            group,
            unit,
            price_range=gaeb.PriceRange(
                average=f"{actual[group] / int(planning.BUILT[group]):.2f}"
            ),
        )
        for group, (unit, *_) in planning.USUAL_PRICES.items()
    )
    determination = catalogue.cost_determination.__replace__(
        title="Costs of the old schoolhouse",
        content=(planning.section("300", elements),),
    )
    catalogue = catalogue.__replace__(cost_determination=determination)
    exchange.send(catalogue, ARCHITECT, INSTITUTE, "2028-01-10", "Costs per unit")


def _tender(library: gaeb.Document) -> gaeb.Document:
    """The town sets the prices itself, from its standard items."""
    source = bills.select(
        library, "repairs", "Small roof repairs 2028", bills.MAINTENANCE
    )
    source = gaeb.edit(source, gaeb.Item, bills.enter_usual_price)
    tender, _ = gaeb.WorkPackage().create_time_contract_tender(source)

    def ask(category: gaeb.Category) -> gaeb.Category:
        """Asks for one markup on a whole title, or for hourly rates."""
        if category.number != "02":
            return category.__replace__(markup_requested="Yes")
        entries = tuple(
            gaeb.Entry.Hourly(
                it.value.__replace__(
                    price=None, markup_requested=None, predicted_quantity="80"
                )
            )
            for it in category.content.value
        )
        return category.__replace__(
            content=gaeb.Content.Items(entries), markup_requested="No"
        )

    def ask_item(item: gaeb.Item) -> gaeb.Item:
        return item.__replace__(markup_requested="No")

    tender = gaeb.edit(gaeb.edit(tender, gaeb.Item, ask_item), gaeb.Category, ask)
    return tender.__replace__(
        client=TOWN.as_partner("2028-Z-01"),
        award=gaeb.AwardInfo(
            procedure="OpenCall",
            currency=gaeb.Currency(code=EURO.code),
            master_agreement=gaeb.MasterAgreement(
                name=text("Small roof repairs"),
                description=text("Roofs of the town, about 15,000 euros per year"),
                bidding_up_down="Yes",
                start="2028-03-01",
                end="2032-02-29",
                minimum_value="200.00",
                minimum_markup="10",
            ),
            opening_date="2028-01-31",
            opening_time="10:00:00",
        ),
    )


def _bid(tender: gaeb.Document, bidder: Party, markup: str, rate: str) -> gaeb.Document:
    """A markup on the prices of the town, and the own hourly rate."""
    bid, _ = gaeb.WorkPackage().create_bid(tender)

    def offer_title(category: gaeb.Category) -> gaeb.Category:
        return category.__replace__(markup=markup if category.number == "01" else "0")

    def offer(item: gaeb.Item) -> gaeb.Item:
        if item.full_number == "02.0010":
            return item.__replace__(price=gaeb.Price(unit=rate))
        return item.__replace__(markup="0")

    bid = gaeb.edit(gaeb.edit(bid, gaeb.Item, offer), gaeb.Category, offer_title)
    return bid.__replace__(
        contractor=bidder.as_partner(),
        award=bid.award.__replace__(bid_date="2028-01-28"),
    )


def _agree(exchange: Exchange, library: gaeb.Document) -> gaeb.Document:
    """The town finds a company for four years. Returns the time contract."""
    display.say(
        "Roofs need small repairs again and again, and nobody knows when. So the town "
        "looks for one company for four years. It sets the prices from its standard items, "
        "and the bidders only say how many percent more or less they want "
        "(Auf- und Abgebotsverfahren)."
    )
    tender = _tender(library)
    package = gaeb.WorkPackage([tender])
    for bidder, markup, rate in ((KESSLER, "-4", "58.00"), (HOLZER, "3", "55.36")):
        received = exchange.send(tender, TOWN, bidder, "2028-01-14", "Tender repairs")
        bid = _bid(received, bidder, markup, rate)
        subject = f"Bid repairs {bidder.short}"
        package.add(exchange.send(bid, bidder, TOWN, "2028-01-28", subject))
    display.comparison(package.compare_bids(), "Bids for the repairs")

    display.say(
        "Kessler wants 4 % less than the prices of the town and gets the contract."
    )
    contract, _ = package.create_order(package.documents[1])
    agreement = contract.award.master_agreement.__replace__(date="2028-02-14")
    contract = contract.__replace__(
        award=contract.award.__replace__(master_agreement=agreement)
    )
    return exchange.send(contract, TOWN, KESSLER, "2028-02-14", "Time contract")


def _call(exchange: Exchange, contract: gaeb.Document) -> gaeb.Document:
    """After a storm, the town orders a repair under the time contract."""
    display.say(
        "On 10 October, a storm breaks some tiles and a part of the gutter of the fire station. A "
        "call order is enough now, because the prices are clear."
    )

    def call_off(item: gaeb.Item) -> gaeb.Item:
        if quantity := CALLED_OFF.get(item.full_number):
            return item.__replace__(quantity=quantity)
        flags = item.flags.__replace__(not_applicable="Yes")
        return item.__replace__(flags=flags)

    call, _ = gaeb.WorkPackage([contract]).create_call_order(
        gaeb.edit(contract, gaeb.Item, call_off)
    )
    bill = call.bill_of_quantities.__replace__(date="2028-10-11")
    call = call.__replace__(
        bill_of_quantities=bill,
        sites=(gaeb.Site(construction=gaeb.NamedAddress(address=FIRE_STATION)),),
        award=call.award.__replace__(
            contract_number="2028-Z-01/1", contract_date="2028-10-11"
        ),
        call_order=gaeb.CallOrder(),
    )
    return exchange.send(call, TOWN, KESSLER, "2028-10-11", "Call order storm")


def _with_titles_of(contract: gaeb.Document, invoice: gaeb.Document) -> gaeb.Document:
    """Adds the titles, for which the file of a call order has no place."""
    titles = {it.number: it.title for it in gaeb.find_all(contract, gaeb.Category)}
    bill = invoice.bill_of_quantities.__replace__(text_completeness="AllTxt")
    return gaeb.edit(
        invoice.__replace__(bill_of_quantities=bill),
        gaeb.Category,
        lambda category: category.__replace__(title=titles[category.number]),
    )


def operate(
    exchange: Exchange, library: gaeb.Document, final: gaeb.Document
) -> gaeb.Document:
    """Returns the invoice for the repair."""
    display.chapter("5  Operation (LPH 9): small repairs")
    _share_costs(exchange, final)
    contract = _agree(exchange, library)
    call = _call(exchange, contract)

    package = gaeb.WorkPackage([contract, call])
    period = ("2028-10-12", "2028-10-13")
    measured = measure(package, call, REPAIRED, KESSLER, period)
    measured = exchange.send(measured, KESSLER, TOWN, "2028-10-16", "Measurement storm")
    invoice, _ = package.create_invoice(call, [measured])
    invoice = _with_titles_of(contract, invoice)
    invoice = with_shares(
        invoice,
        "final account",
        number="KE-28-377",
        date="2028-10-20",
        sequence_number="1",
        service_start=period[0],
        service_end=period[1],
        issuer=KESSLER.as_issuer(),
        recipient=TOWN.as_issuer(),
    )
    invoice = exchange.send(invoice, KESSLER, TOWN, "2028-10-20", "Invoice storm")
    display.invoice(invoice)
    return invoice
