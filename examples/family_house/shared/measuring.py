"""Formulas for a quantity determination (31), by the German rules REB 23.003."""

from collections.abc import Mapping, Sequence

import bimrails_gaeb as gaeb
from shared.bills import change, only_items
from shared.contacts import Party


def row(number: int, formula: str, remark: str = "") -> gaeb.QuantityDetermination:
    """The quantity of an item, as a formula with an optional remark.

    Row 3 has the address `0003A0`. Other formulas can use it instead of the result of row 3.
    A remark `#Bild name.png` refers to a photo.
    """
    # REB prescribes rows of 80 columns. A remark has a * in column 13. A free formula has
    # the number 91 in columns 30 and 31, and the address starts in column 70.
    takeoffs = [f"{'':12}*{remark:<67}"] if remark else []
    takeoffs.append(f"{'':29}91{formula + '=':<38}{f'{number:04}A0':<11}")
    lines = tuple(gaeb.QuantityDeterminationLine(takeoff=it) for it in takeoffs)
    return gaeb.QuantityDetermination(lines=lines)


def enter_measurements(
    draft: gaeb.Document,
    rows: Mapping[str, gaeb.QuantityDetermination],
    creator: Party,
    period: tuple[str, str] | tuple[None, None] = (None, None),
    photos: Sequence[gaeb.Attachment] = (),
) -> gaeb.Document:
    """Enters the row of each item, who wrote them, and when the work was done.

    Items without a row are removed.
    """
    start, end = period
    info = gaeb.QuantityDeterminationInfo(
        method="REB23003-2009",
        project=draft.project.name if draft.project else None,
        service_start=start,
        service_end=end,
        creator=creator.address,
    )
    document = gaeb.edit(
        only_items(draft, rows),
        gaeb.Item,
        lambda it: it.__replace__(quantity_determination=rows[it.full_number]),
    )
    return change(
        document,
        gaeb.BillOfQuantities,
        quantity_determination=info,
        attachments=photos,
    )
