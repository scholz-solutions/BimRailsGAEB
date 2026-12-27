"""The integration test: are all files there, and are the amounts right?"""

from decimal import Decimal

from parties import architect_linden, client_max
from shared.office import OUTPUT, PHASES

# The net costs of each stage, and what Max pays for the first service. They were
# calculated from the quantities and prices without the library.
EXPECTED = {
    "Rough estimate": "97530.00",
    "Cost calculation": "95876.64",
    "Priced bill": "98384.63",
    "Contracts": "91690.30",
    "Final costs": "93295.88",
    "Service": "409.69",
}


def check() -> None:
    """Stops with an error if an amount is wrong or a kind of document is missing."""
    stages = architect_linden.costs_at_each_stage()
    amounts = {stage: sum(groups.values()) for stage, groups in stages.items()}
    service = client_max.OFFICE.last("service", "invoice").invoice
    amounts["Service"] = Decimal(service.total_gross)
    wrong = [
        f"{name}: {amounts[name]} instead of {expected}"
        for name, expected in EXPECTED.items()
        if amounts[name] != Decimal(expected)
    ]
    wrong += [
        f"{kind}: not used"
        for kind, phase in PHASES.items()
        if not any(OUTPUT.glob(f"*/*/*.x{phase}"))
    ]
    if wrong:
        raise RuntimeError("\n".join(wrong))
