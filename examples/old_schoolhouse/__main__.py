"""The renovation of the old schoolhouse, told by the files that the parties send."""

import shutil
from decimal import Decimal
from pathlib import Path

import award
import construction
import costs
import display
import operation
import planning
import tendering
from project import PHASES, Exchange

OUTPUT = Path(__file__).parent / "output"

# The net costs of each stage, and what the town pays after the storm. They were
# calculated from the quantities and prices without the library.
EXPECTED = {
    "Rough estimate": "198960.00",
    "Cost calculation": "202070.00",
    "Priced bills": "205157.19",
    "Contracts": "192056.15",
    "Final costs": "194997.80",
    "Repair": "689.15",
}


def check(exchange: Exchange, amounts: dict[str, Decimal]) -> None:
    """Stops with an error if an amount is wrong or a kind of document is missing."""
    wrong = [
        f"{name}: {amounts[name]} instead of {expected}"
        for name, expected in EXPECTED.items()
        if amounts[name] != Decimal(expected)
    ]
    sent = {document.kind for document in exchange.sent}
    wrong += [f"{kind}: not used" for kind in PHASES if kind not in sent]
    if wrong:
        raise RuntimeError("\n".join(wrong))


def main() -> None:
    """Tells the story from the first estimate to the maintenance."""
    shutil.rmtree(OUTPUT, ignore_errors=True)
    OUTPUT.mkdir()
    exchange = Exchange(OUTPUT)
    display.cover(
        display.OLD_HOUSE,
        "The old schoolhouse of Musterstadt, 1912",
        f"Needs a new roof and new windows. Budget: {display.euro(costs.BUDGET)}",
        "yellow",
    )
    stages = planning.plan(exchange)
    tenders = tendering.prepare(exchange, stages)
    contracts = award.award(exchange, tenders, stages)
    final = construction.build(exchange, contracts, stages)
    repair = operation.operate(exchange, tenders.library, final)

    amounts = {stage: sum(groups.values()) for stage, groups in stages.items()}
    check(exchange, amounts | {"Repair": Decimal(repair.invoice.total_gross)})
    display.phases(exchange.sent, PHASES)
    display.cover(
        display.NEW_HOUSE,
        "The community centre of Musterstadt, 2028",
        f"{len(exchange.sent)} files in {OUTPUT.name}/, all complete, all amounts right",
        "green",
    )


if __name__ == "__main__":
    main()
