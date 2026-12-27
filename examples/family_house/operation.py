"""Chapter 5: Max lives in the house, and the ventilation needs service."""

import bills
import bimrails_gaeb as gaeb
import costs
import display
import planning
from bills import text
from measuring import calculation, measure, remark, with_shares
from project import ARCHITECT, BRISE, EURO, INSTITUTE, MAX, Exchange

# The usual quantities of one service.
SERVICE = {"08.0060": "8", "08.0070": "6", "09.0010": "2"}
DONE = {
    "08.0060": (calculation("6+2", "0001A0"),),
    "08.0070": (calculation("6", "0002A0"),),
    "09.0010": (remark("Unit in the bedroom was noisy"), calculation("1.5", "0003A0")),
}


def _share_costs(exchange: Exchange) -> None:
    """The next client of the architect profits from what this house has cost."""
    final = exchange.documents(ARCHITECT, "house", "cost determination")[-1]
    actual = costs.add(
        *(
            {f"{group[:2]}0": amount}
            for group, amount in costs.of_elements(final).items()
        )
    )
    elements = {
        group: {
            "unit": unit,
            "price_range": gaeb.PriceRange(
                average=f"{actual[group] / int(planning.SIZES[group]):.2f}"
            ),
        }
        for group, (unit, *_) in planning.USUAL_PRICES.items()
    }
    catalogue, _ = exchange.package(ARCHITECT, "house").create_cost_catalogue(final)
    determination = catalogue.cost_determination.__replace__(
        title="Costs of house Mustermann", content=planning.tree(elements)
    )
    catalogue = catalogue.__replace__(cost_determination=determination)
    exchange.send(
        catalogue, ARCHITECT, INSTITUTE, "house", "2028-01-10", "Costs per unit"
    )


def _agree(exchange: Exchange) -> None:
    """Max finds somebody for the service."""
    display.say(
        "Every year, the filters have to be replaced and the units cleaned. Max wants one "
        "contract for four years. The prices come from the standard items, and Brise only "
        "says how many percent more or less it wants (Auf- und Abgebotsverfahren). The "
        "architect prepares the tender, and Max sends it."
    )
    (library,) = exchange.documents(ARCHITECT, "house", "catalogue")
    source = bills.select(library, "service", "Service of the ventilation", SERVICE)
    source = bills.with_quantities(source, SERVICE)
    source = gaeb.edit(source, gaeb.Item, bills.enter_usual_price)
    tender, _ = exchange.package(ARCHITECT, "service").create_time_contract_tender(
        source
    )

    def ask(category: gaeb.Category) -> gaeb.Category:
        """Asks for one markup on a whole title, or for hourly rates."""
        if category.number != "09":
            return category.__replace__(markup_requested="Yes")
        hours = tuple(
            gaeb.Entry.Hourly(
                it.value.__replace__(
                    price=None, markup_requested=None, predicted_quantity="8"
                )
            )
            for it in category.content.value
        )
        return category.__replace__(
            content=gaeb.Content.Items(hours), markup_requested="No"
        )

    tender = gaeb.edit(
        tender, gaeb.Item, lambda it: it.__replace__(markup_requested="No")
    )
    tender = gaeb.edit(tender, gaeb.Category, ask).__replace__(
        client=MAX.as_partner("service"),
        award=gaeb.AwardInfo(
            procedure="NegCont",
            currency=gaeb.Currency(code=EURO.code),
            master_agreement=gaeb.MasterAgreement(
                name=text("Service of the ventilation"),
                description=text("One service per year, and small repairs"),
                bidding_up_down="Yes",
                start="2028-03-01",
                end="2032-02-29",
                minimum_value="100.00",
                minimum_markup="10",
            ),
            opening_date="2028-01-31",
            opening_time="10:00:00",
        ),
    )
    tender = exchange.send(
        tender, ARCHITECT, MAX, "service", "2028-01-12", "Draft tender service"
    )
    received = exchange.send(
        tender, MAX, BRISE, "service", "2028-01-14", "Tender service"
    )

    bid, _ = exchange.package(BRISE, "service").create_bid(received)

    def offer(item: gaeb.Item) -> gaeb.Item:
        if item.full_number == "09.0010":
            return item.__replace__(price=gaeb.Price(unit="58.00"))
        return item.__replace__(markup="0")

    bid = gaeb.edit(bid, gaeb.Item, offer)
    bid = gaeb.edit(
        bid,
        gaeb.Category,
        lambda it: it.__replace__(markup="-4" if it.number == "08" else "0"),
    )
    bid = bid.__replace__(
        contractor=BRISE.as_partner(),
        award=bid.award.__replace__(bid_date="2028-01-28"),
    )
    bid = exchange.send(bid, BRISE, MAX, "service", "2028-01-28", "Bid service")
    comparison = exchange.package(ARCHITECT, "service").compare_bids()
    display.comparison(comparison, "Bid for the service")

    contract, _ = exchange.package(MAX, "service").create_order(bid)
    agreement = contract.award.master_agreement.__replace__(date="2028-02-14")
    award = contract.award.__replace__(master_agreement=agreement)
    contract = contract.__replace__(award=award)
    exchange.send(contract, MAX, BRISE, "service", "2028-02-14", "Time contract")


def _call(exchange: Exchange) -> None:
    """Max orders the first service under the time contract."""
    display.say(
        "In October, before the windows stay closed, Max wants the first service. A call "
        "order is enough, because the prices are clear."
    )
    (contract,) = exchange.documents(MAX, "service", "time contract")
    planned = bills.with_quantities(contract, SERVICE)
    call, _ = exchange.package(MAX, "service").create_call_order(planned)
    call = call.__replace__(
        bill_of_quantities=call.bill_of_quantities.__replace__(date="2028-10-02"),
        sites=(gaeb.Site(construction=gaeb.NamedAddress(address=MAX.address)),),
        award=call.award.__replace__(
            contract_number="M-service/1", contract_date="2028-10-02"
        ),
        call_order=gaeb.CallOrder(),
    )
    exchange.send(call, MAX, BRISE, "service", "2028-10-02", "Call order service")


def _with_titles_of(contract: gaeb.Document, invoice: gaeb.Document) -> gaeb.Document:
    """Adds the titles, for which the file of a call order has no place."""
    titles = {it.number: it.title for it in gaeb.find_all(contract, gaeb.Category)}
    bill = invoice.bill_of_quantities.__replace__(text_completeness="AllTxt")
    return gaeb.edit(
        invoice.__replace__(bill_of_quantities=bill),
        gaeb.Category,
        lambda category: category.__replace__(title=titles[category.number]),
    )


def operate(exchange: Exchange) -> gaeb.Document:
    """Returns the invoice for the service."""
    display.chapter("5  Operation (LPH 9): the first service")
    _share_costs(exchange)
    _agree(exchange)
    _call(exchange)

    package = exchange.package(BRISE, "service")
    (contract,) = exchange.documents(BRISE, "service", "time contract")
    (call,) = exchange.documents(BRISE, "service", "call order")
    period = ("2028-10-12", "2028-10-12")
    measured = measure(package, call, DONE, BRISE, period)
    measured = exchange.send(
        measured, BRISE, MAX, "service", "2028-10-13", "Measurement service"
    )
    invoice, _ = package.create_invoice(call, [measured])
    invoice = with_shares(
        _with_titles_of(contract, invoice),
        "final account",
        number="Brise-2028-1",
        date="2028-10-16",
        sequence_number="1",
        service_start=period[0],
        service_end=period[1],
        issuer=BRISE.as_issuer(),
        recipient=MAX.as_issuer(),
    )
    invoice = exchange.send(
        invoice, BRISE, MAX, "service", "2028-10-16", "Invoice service"
    )
    display.invoice(invoice)
    return invoice
