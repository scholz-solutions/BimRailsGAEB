"""GAEB 3.1 §9.1, 3.2/3.3 §11.4.2, 3.4 §12.4.2 and tgVATPart."""

from copy import deepcopy
from decimal import Decimal
from itertools import groupby
from pathlib import Path

from award_pairs import locations
from foreign import entry
from lxml import etree as ET
from tender import name, xml


def fields(parent, **values):
    ns = ET.QName(parent).namespace
    for key, value in values.items():
        if value is not None:
            ET.SubElement(parent, f"{{{ns}}}{key}").text = str(value)


def bill(path, lines, lot):
    doc = xml(path.read_bytes())
    levels = doc.findall(".//{*}BoQBkdn")
    for level in (levels[0], levels[2], levels[-1]):
        level.getparent().remove(level)
    if lot:
        levels[1].find("{*}Type").text = "Lot"
        levels[1].remove(levels[1].find("{*}LblBoQBkdn"))
    group = doc.find(".//{*}BoQCtgy")
    group.getparent()[:] = [group]
    group.set("RNoPart", "10")
    items = group.find(".//{*}Itemlist")
    group.find("{*}BoQBody")[:] = [items]
    template = items.find("{*}Item")
    items[:] = []
    for i, (qty, price, amount, rate) in enumerate(lines, 1):
        item = deepcopy(template)
        item.set("ID", f"item{i}")
        item.set("RNoPart", str(i * 10))
        if path.suffix == ".X83":
            item.remove(item.find("{*}LumpSumItem"))
            item.find("{*}Qty").text = qty
            item.find("{*}QU").text = "St"
        else:
            item[:] = []
            fields(item, UP=price, IT=amount, VAT=rate)
        items.append(item)
    return doc


def totals(bid):
    header = bid.find(".//{*}BoQInfo/{*}Totals")
    group = bid.find(".//{*}BoQCtgy/{*}Totals")
    header[:] = []
    group[:] = []
    return header, group


def lot_taxes(bid, version, split=False):
    # GAEB 3.4, p. 136. Two independent tax bases after lot and bill discounts.
    header, group = totals(bid)
    rate = None if split else "19"
    fields(group, Total="1600", DiscountPcnt="10", TotAfterDisc="1440", VAT=rate)
    fields(header, Total="1440", DiscountPcnt="5", TotAfterDisc="1368", VAT=rate)
    if split:
        for scope, bases in [
            (group, [("19", "540", "102.60"), ("7", "900", "63")]),
            (header, [("19", "513", "97.47"), ("7", "855", "59.85")]),
        ]:
            for pct, net, tax in bases:
                part = ET.SubElement(scope, f"{{{ET.QName(scope).namespace}}}VATPart")
                part.set("VATPcnt", pct)
                fields(part, TotalNetPart=net, VATAmount=tax)
    if version != "3.1":
        fields(group, VATAmount="165.60")
        fields(header, VATAmount="157.32")
    fields(group, TotalGross="1605.60")
    fields(header, TotalGross="1525.32")


def variants(x, y, version):
    lines = [
        ("2", "150", "300", None),
        ("5", "200", "1000", "7"),
        ("3", "100", "300", None),
    ]
    yield bill(x, lines, True), None
    bid = bill(y, lines, True)
    lot_taxes(bid, version)
    yield bid, ("{*}VATAmount", "{*}TotalGross")
    for rate in bid.findall(".//{*}Totals/{*}VAT"):
        rate.getparent().remove(rate)
    if version == "3.1":
        yield bid, ()
        return
    yield bid, ("{*}TotalGross",)
    explicit = deepcopy(bid)
    for item in explicit.iter("{*}Item"):
        if item.find("{*}VAT") is None:
            fields(item, VAT="19")
    lot_taxes(explicit, version, split=True)
    yield explicit, ("{*}TotalNetPart",)
    rate = bid.find(".//{*}Item/{*}VAT")
    rate.getparent().remove(rate)
    lot_taxes(bid, version, split=True)
    yield bid, ("{*}VATAmount", "{*}TotalGross")

    # DuckDB DECIMAL reference, including a tie in the residual cent allocation.
    rows = Path(__file__).with_name("vat.tsv").read_text(encoding="utf-8").splitlines()
    for summary, parts in groupby((r.split("\t") for r in rows), key=lambda r: r[:6]):
        _, total, field, change, net, gross = summary
        lines = [("1", amount, amount, rate) for *_, rate, amount in parts]
        yield bill(x, lines, False), None
        bid = bill(y, lines, False)
        header, group = totals(bid)
        fields(group, Total=total)
        fields(header, Total=total, **{field: change}, TotAfterDisc=net)
        fields(header, VATAmount=Decimal(gross) - Decimal(net), TotalGross=gross)
        yield bid, ("{*}VATAmount", "{*}TotalGross")


def changed(bid, tags):
    nodes = list(bid.iter(*tags))
    for i, node in enumerate(nodes):
        # Shift a cent between 19 % and 7 %. Both rounded taxes and the net stay unchanged.
        sign = -1 if name(node) == "TotalNetPart" and i % 2 else 1
        node.text = str(Decimal(node.text) + sign * Decimal("0.01"))
    raw = ET.tostring(bid, encoding="utf-8")
    points = locations(raw, bid)
    codes = {
        "TotalNetPart": "bid.vat-base",
        "VATAmount": "bid.vat",
        "TotalGross": "bid.gross",
    }
    return raw, ",".join(f"{codes[name(n)]}@{points[n]}" for n in nodes)


def probes(out, files, catalog):
    source = next((files / "71").glob("*.[Xx]83"))
    xsd, _ = entry(catalog, "72", "3.2", "84")
    for key in ("VATAmount", "TotalGross"):
        bid = xml(next((files / "72").glob("*.[Xx]84")).read_bytes())
        yield xsd, "3.2", source, *changed(bid, ("{*}" + key,))
    rows = (out / "probe.tsv").read_text(encoding="utf-8").splitlines()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        xsd, x, version, *_ = a.split("\t")
        ysd, y, *_ = b.split("\t")
        for i, (doc, mutate) in enumerate(variants(Path(x), Path(y), version)):
            raw = ET.tostring(doc, encoding="utf-8")
            if mutate is None:
                source = out / f"tax-{version}-{i}.X83"
                yield xsd, version, source, raw, "request"
                continue
            yield ysd, version, source, raw, "-"
            if mutate:
                yield (
                    ysd,
                    version,
                    source,
                    *changed(deepcopy(doc), mutate),
                )
