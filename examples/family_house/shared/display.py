"""Everything that is printed. Nothing here changes a document."""

from collections import Counter, defaultdict
from collections.abc import Callable, Iterable, Mapping, Sequence
from decimal import Decimal
from inspect import getdoc
from pathlib import Path

import bimrails_gaeb as gaeb
from rich.console import Console
from rich.markup import escape
from rich.panel import Panel
from rich.table import Table
from shared.costs import GROUPS, STAGES, VAT

console = Console(width=110, highlight=False)

OLD_HOUSE = r"""
       ~  ~    ___     ~  ~
         ~   _/  .\_  ~
           _/ .    \_
        __/    [ ]  .\__
       /_________________\
     ~  | [ ]   .   [ ] | ~
    ~   |  .   ___    . |  ~
     ~  | [ ] |  .| [ ] | ~
"""
NEW_HOUSE = r"""
               ___
             _/###\_
           _/#######\_
        __/##_[=]_####\__
       /_#################_\
       || [=]  o   o [=] ||
       ||      ___       ||
       || [=] |  o|  [=] ||
"""


def euro(amount: Decimal | str | None) -> str:
    """An amount, or a dash."""
    return "–" if amount is None else f"{Decimal(amount):,.2f} €"


def cover(house: str, title: str, text: str, colour: str) -> None:
    """The house with a text below it."""
    console.print(
        Panel.fit(
            f"[{colour}]{escape(house)}[/]\n[bold]{title}[/]\n{text}", padding=(0, 4)
        )
    )


def chapter(title: str) -> None:
    """The heading of a chapter."""
    console.print()
    console.rule(f"[bold cyan]{title}", align="left")


def step(action: Callable[[], None]) -> None:
    """Who does what now, in the words of the docstring, and where its code is."""
    module = action.__module__.rsplit(".", 1)[-1]
    text = " ".join((getdoc(action) or "").split())
    console.print(f"\n[bold]{module}[/].{action.__name__}")
    console.print(escape(text))


def say(text: str) -> None:
    """Something that follows from the documents."""
    console.print(f" {text}")


def delivery(
    document: gaeb.Document,
    phase: str,
    date: str,
    sender: str,
    recipient: str,
    name: str,
) -> None:
    """One line for a file that was sent."""
    bill = document.bill_of_quantities
    costs = document.cost_determination
    totals = (bill and bill.totals) or (costs and costs.totals)
    net = totals.total_net if totals else None
    amount = euro(net) if net else ""
    console.print(
        f" [dim]{date}[/] [black on cyan] {phase:<4} [/] "
        f"{sender:>9} → {recipient:<9} [green]{name:<43}[/]"
        f"[dim]{document.version:<8}[/] {amount:>13}"
    )


def copies(names: Sequence[str], sender: str, recipient: str) -> None:
    """One line for copies of files."""
    numbers = ", ".join(name[:2] for name in names)
    console.print(f"   {sender} → {recipient}: copies of {numbers}")


def warning(text: str) -> None:
    """Something that the recipient of a file notices."""
    console.print(f"   [yellow]! {text}")


def _price(price: gaeb.OfferedPrice | None) -> str:
    """The unit price, the markup of a markup item, or both in a time contract."""
    if price is None:
        return "–"
    parts = [price.unit, price.markup and f"{Decimal(price.markup):+} %"]
    return " ".join(part for part in parts if part)


def comparison(result: gaeb.PriceComparison, title: str) -> None:
    """The prices of all bids side by side. The lowest total of a bid is green."""
    table = Table(title=title, title_justify="left")
    table.add_column("Item")
    table.add_column("Text", max_width=34, no_wrap=True)
    table.add_column("Quantity", justify="right")
    for offer in result.offers:
        name = "Estimate" if offer.kind == "cost estimate" else offer.bidder or "?"
        if offer.kind == "alternative bid":
            name += " (alternative)"
        table.add_column(name, justify="right", max_width=18)
    for item in result.items:
        prices = [_price(it) for it in item.prices]
        quantity = f"{item.quantity or ''} {item.unit or ''}"
        table.add_row(item.full_number, item.outline, quantity, *prices)
    totals = [it.total_net for it in result.offers]
    bids = [
        it.total_net
        for it in result.offers
        if it.kind != "cost estimate" and it.total_net
    ]
    if bids:  # a time contract has no quantities, so no totals
        cells = (
            f"[bold green]{euro(it)}[/]" if it == min(bids) else euro(it)
            for it in totals
        )
        table.add_section()
        table.add_row("", "[bold]Net total", "", *cells)
    console.print(table)


def costs(stages: Mapping[str, Mapping[str, Decimal]], budget: Decimal) -> None:
    """The costs at each stage by cost group, and with VAT as bars next to the budget."""
    table = Table(title="Net costs by cost group", title_justify="left")
    table.add_column("DIN 276")
    for name in stages:
        table.add_column(name, justify="right")
    sums = {name: _by_main_group(costs) for name, costs in stages.items()}
    for group in sorted({group for costs in sums.values() for group in costs}):
        cells = (euro(costs.get(group)) for costs in sums.values())
        table.add_row(f"{group} {GROUPS[group]}", *cells)
    table.add_section()
    table.add_row("[bold]Total", *(euro(sum(it.values())) for it in sums.values()))
    console.print(table)

    gross = {
        name: sum(costs.values()) * (1 + Decimal(VAT) / 100)
        for name, costs in sums.items()
    }
    bars = Table.grid(padding=(0, 2))
    scale = 50 / max(*gross.values(), budget)
    for name, amount in {**gross, "Budget": budget}.items():
        colour = "blue" if name == "Budget" else "green" if amount <= budget else "red"
        bar = "█" * round(float(amount * scale))
        bars.add_row(name, STAGES.get(name), f"[{colour}]{bar}[/]", euro(amount))
    console.print(Panel.fit(bars, title="Costs with VAT", title_align="left"))


def _by_main_group(costs: Mapping[str, Decimal]) -> Mapping[str, Decimal]:
    sums: dict[str, Decimal] = defaultdict(Decimal)
    for group, amount in costs.items():
        sums[group[:2] + "0"] += amount
    return sums


def calculation(title: str, document: gaeb.Document) -> None:
    """How the unit prices come about: quantity x costs per unit / output, plus a markup."""
    kinds = {it.key: it for it in document.bill_of_quantities.cost_types}
    table = Table(title=title, title_justify="left")
    table.add_column("Item")
    table.add_column("Text", max_width=24)
    table.add_column("Cost type")
    for name in ("Quantity", "Per unit", "Output", "Costs", "Markup", "In the price"):
        table.add_column(name, justify="right")
    for item in gaeb.find_all(document, gaeb.Item):
        cells = (item.full_number, str(item.description.outline))
        for approach in item.cost_approaches:
            kind = kinds[approach.cost_type]
            markup = 1 + Decimal(kind.markup) / 100
            table.add_row(
                *cells,
                str(kind.description),
                f"{Decimal(approach.quantity):f} {kind.unit or ''}",
                euro(approach.cost_per_unit),
                approach.output,
                euro(approach.value),
                f"{kind.markup} %",
                euro(Decimal(approach.value) * markup),
            )
            cells = ("", "")
    console.print(table)


def quantities(title: str, document: gaeb.Document) -> None:
    """The planned or measured quantities, and the rows they follow from."""
    table = Table(title=title, title_justify="left")
    table.add_column("Item")
    table.add_column("Calculation")
    table.add_column("Quantity", justify="right")
    for item in gaeb.find_all(document, gaeb.Item):
        determination = item.quantity_determination
        rows = [line.takeoff for line in determination.lines]
        # The columns 14 to 69 contain the text or the calculation.
        text = "\n".join(
            f"[dim]{row[13:].strip()}[/]" if row[12] == "*" else row[31:69].rstrip(" =")
            for row in rows
        )
        table.add_row(item.full_number, text, determination.quantity)
    console.print(table)


def invoice(document: gaeb.Document) -> None:
    """The billed items, and how the invoice comes to its total."""
    table = Table(title="Billed", title_justify="left")
    table.add_column("Item")
    table.add_column("Text")
    table.add_column("Quantity", justify="right")
    table.add_column("Unit price", justify="right")
    table.add_column("Discount", justify="right")
    table.add_column("Total", justify="right")
    table.add_column("Change order")
    for item in gaeb.find_all(document, gaeb.Item):
        if not item.total:
            continue
        mark = item.change_order
        discount = item.price.discount_percent
        table.add_row(
            item.full_number,
            str(item.description.outline),
            f"{item.billed_quantity} {item.unit}",
            item.price.unit,
            f"{Decimal(discount):.2f} %" if discount else "",
            euro(item.total),
            f"No. {mark.number}: {mark.status}" if mark else "",
        )
    for item in gaeb.find_all(document, gaeb.MarkupItem):
        table.add_row(
            item.full_number,
            str(item.description.outline),
            f"{item.markup} %",
            "",
            "",
            euro(item.total),
        )
    console.print(table)
    shares(document.invoice)


def shares(invoice: gaeb.Invoice) -> None:
    """How an invoice comes to its total."""
    table = Table(title=f"Invoice {invoice.number}", title_justify="left")
    table.add_column("Share")
    table.add_column("Amount", justify="right")
    for share in invoice.shares:
        sign = "-" if share.counterclaim == "Yes" else ""
        table.add_row(share.name, sign + euro(share.amount))
    table.add_section()
    table.add_row("[bold]To be paid", f"[bold]{euro(invoice.total_gross)}")
    for terms in invoice.cash_discounts:
        reduced = Decimal(invoice.total_gross) * (1 - Decimal(terms.percent) / 100)
        table.add_row(
            f"Within {terms.days} days, less {terms.percent} %", euro(reduced)
        )
    console.print(table)


def folders(files: Iterable[Path]) -> None:
    """The kinds of the files that each party has, by the work."""
    phases = defaultdict(list)
    for file in sorted(files):
        *_, party, work, _ = file.parts
        phases[party, work].append(file.suffix[2:])
    table = Table(title="Each party has its own files", title_justify="left")
    for name in ("Party", "Work", "Files"):
        table.add_column(name)
    shown = ""
    for (party, work), numbers in phases.items():
        if party != shown:
            table.add_section()
        table.add_row(party if party != shown else "", work, " ".join(numbers))
        shown = party
    console.print(table)


def phases(files: Iterable[str], numbers: Mapping[str, str]) -> None:
    """All kinds of documents and how often each was sent."""
    count = Counter(name.rsplit(".x")[-1] for name in files)
    table = Table.grid(padding=(0, 3))
    cells = [
        f"[{'green' if count[number] else 'red'}]{'✓' if count[number] else '✗'}[/] "
        f"[bold]{number:<5}[/]{kind} [dim]×{count[number]}[/]"
        for kind, number in numbers.items()
    ]
    for row in _rows(cells, 3):
        table.add_row(*row)
    console.print(Panel(table, title="All kinds of documents", title_align="left"))


def _rows(cells: Sequence[str], width: int) -> Iterable[Sequence[str]]:
    return (cells[i : i + width] for i in range(0, len(cells), width))
