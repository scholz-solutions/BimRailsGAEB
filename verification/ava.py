# /// script
# requires-python = ">=3.12"
# dependencies = ["gaebboss==0.4.0"]
# ///
"""Generate offline BVBS price references with gaebboss 0.4.0 (MIT OR Apache-2.0)."""

import sys
from decimal import Decimal
from pathlib import Path

import gaebboss as ref


def source(root, number, phase):
    (path,) = (
        p
        for p in (root / "files" / str(number)).iterdir()
        if p.suffix.upper() == phase and not p.name.startswith("._")
    )
    return ref.Document(path)


def calculate(tender, prices, first=None):
    assert tender.phase == "X83" and prices.phase in {"X84", "X86"}
    assert tender.boq.total is None
    assert all(c.total is None for c in tender.categories())
    draft = ref.Bid.from_tender(
        tender, {"name1": "Test", "street": "Weg 1", "pcode": "12345", "city": "Berlin"}
    )
    for n, (item, offer) in enumerate(zip(tender.items(), prices.items(), strict=True)):
        assert item.oz == offer.oz and item.total is None and item.unit_price is None
        draft.price(
            item.id, first if n == 0 and first is not None else offer.unit_price
        )
    for item, offer in zip(tender.markup_items(), prices.markup_items(), strict=True):
        assert item.oz == offer.oz and item.total is None
        draft.markup(item.id, offer.base, offer.percent)
    return draft.finish()


def totals(doc):
    return {"": doc.boq.total, **{c.oz: c.total for c in doc.categories()}}


def table(path, result):
    (width,) = (level.length for level in result.boq.breakdown if level.type == "Item")
    with path.open("w", encoding="utf-8") as out:
        for item in result.entries():
            if isinstance(item, (ref.Item, ref.MarkupItem)):
                prefix, part = item.oz.rsplit(".", 1)
                amount = item.total
                if isinstance(item, ref.Item) and not item.counts_towards_total:
                    assert amount is None
                    amount = Decimal(0)
                assert amount is not None
                print(
                    "item",
                    prefix,
                    part[:width],
                    part[width:],
                    amount,
                    sep="\t",
                    file=out,
                )
        for group, amount in totals(result).items():
            print("sum", group, amount, sep="\t", file=out)


def main(root):
    if not __debug__ or ref.__version__ != "0.4.0":
        raise RuntimeError("expected gaebboss 0.4.0 and enabled assertions")
    output = root / "ava"
    output.mkdir(exist_ok=True)
    for n in (91, 71, 52):
        tender = source(root, n, ".X83")
        offer = source(root, n + 1, ".X84")
        result = calculate(tender, offer)
        assert totals(result) == totals(offer)
        table(output / f"{n}-0.tsv", result)
        print(
            n, result.boq.total, len(result.categories()), "category totals match BVBS"
        )
        if n != 91:
            (output / f"{n}-0.X84").write_bytes(result.write())
            second = calculate(tender, offer, Decimal("5000.025"))
            table(output / f"{n}-1.tsv", second)
            (output / f"{n}-1.X84").write_bytes(second.write())
            print(n, second.boq.total, "alternative offer")
    for n in (58, 77, "dangl-avacloud"):
        order = source(root, n, ".X86")
        exported = order.write(phase="X83")
        (output / f"{n}.X83").write_bytes(exported)
        tender = ref.Document(data=exported)
        result = calculate(tender, order)
        with (output / f"{n}.tsv").open("w", encoding="utf-8") as out:
            for priced, original in zip(result.items(), order.items(), strict=True):
                assert priced.oz == original.oz and priced.total == original.total
                print(original.id, priced.total, sep="\t", file=out)
        print(n, result.boq.total, len(result.items()), "recalculated X86 items")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
