"""The renovation of a family house: every step, in the order in which it happens."""

import shutil

from check import check
from parties import (
    architect_linden,
    client_max,
    drilling_kern,
    facade_putz,
    gutters_spengler,
    institute,
    roof_holzer,
    roof_kessler,
    tiles_nord,
    ventilation_brise,
    windows_klar,
    windows_span,
)
from shared import display
from shared.folders import OUTPUT

STORY = {
    "1  Planning and tenders (LPH 2 to 6): what is to be done, and what will it cost?": (
        institute.send_usual_costs,
        architect_linden.estimate_costs,
        architect_linden.calculate_costs,
        institute.send_standard_items,
        architect_linden.plan_quantities,
        architect_linden.describe_work,
        architect_linden.enter_usual_prices,
    ),
    "2  Bids and award (LPH 7): who does it?": (
        client_max.ask_for_bids,
        roof_holzer.ask_for_tiles,
        ventilation_brise.ask_partner,
        tiles_nord.quote,
        drilling_kern.calculate,
        roof_holzer.bid,
        roof_kessler.bid,
        windows_klar.bid,
        windows_span.bid,
        ventilation_brise.bid,
        facade_putz.bid,
        client_max.give_copies,
        architect_linden.compare_bids,
        client_max.give_orders,
        roof_holzer.confirm_order,
        client_max.give_copies,
        architect_linden.compare_contracts,
    ),
    "3  Construction (LPH 8): the work is done, measured and paid": (
        roof_holzer.order_tiles,
        tiles_nord.confirm,
        roof_holzer.order_gutters,
        architect_linden.describe_change,
        client_max.ask_for_change,
        roof_holzer.bid_for_change,
        client_max.order_change,
        roof_holzer.measure_august,
        roof_holzer.send_first_invoice,
        windows_klar.measure_work,
        windows_klar.send_invoice,
        ventilation_brise.measure_work,
        ventilation_brise.send_invoice,
        facade_putz.measure_work,
        facade_putz.send_invoice,
        gutters_spengler.measure_work,
        gutters_spengler.send_invoice_supplement,
        roof_holzer.measure_rest,
        roof_holzer.send_final_invoice,
        client_max.give_copies,
        architect_linden.check_invoice,
        client_max.return_checked_invoice,
        architect_linden.determine_final_costs,
    ),
    "4  After the project: the first service": (
        architect_linden.share_costs,
        architect_linden.prepare_service,
        client_max.ask_for_service,
        ventilation_brise.bid_for_service,
        client_max.give_copies,
        architect_linden.compare_service,
        client_max.agree_on_service,
        client_max.call_service,
        ventilation_brise.measure_service,
        ventilation_brise.send_service_invoice,
        client_max.give_copies,
    ),
}


def main() -> None:
    """Runs all steps and checks the result."""
    shutil.rmtree(OUTPUT, ignore_errors=True)
    display.cover(
        display.OLD_HOUSE,
        "The house of Max Mustermann, built in 1974",
        f"Loses heat everywhere. Budget: {display.euro(architect_linden.BUDGET)}",
        "yellow",
    )
    for title, steps in STORY.items():
        display.chapter(title)
        for step in steps:
            display.step(step)
            step()

    check()
    files = [*OUTPUT.glob("*/*/*")]
    documents = {file.name for file in files}
    display.folders(files)
    display.cover(
        display.NEW_HOUSE,
        "The same house with roof, windows, facade and ventilation, 2028",
        f"{len(documents)} documents, all complete, and the totals are right",
        "green",
    )


if __name__ == "__main__":
    main()
