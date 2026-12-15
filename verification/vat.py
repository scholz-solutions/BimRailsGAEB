"""Mixed-rate X86 cases based on the BVBS quantity survey bills."""

from copy import deepcopy
from decimal import Decimal
from itertools import groupby
from pathlib import Path

from lxml import etree as ET
from profiles import entries


def section(template, index, rate, amount):
    group = deepcopy(template)
    group.set("ID", f"group{index}")
    group.set("RNoPart", str(index))
    item = group.find(".//{*}Itemlist/{*}Item")
    item.getparent()[:] = [item]
    item.set("ID", f"position{index}")
    item.set("RNoPart", "1")
    item.find("{*}Qty").text = "1.000"
    item.find("{*}UP").text = amount
    item.find("{*}IT").text = amount
    totals = group.find("{*}Totals")
    totals.find("{*}Total").text = amount
    ET.SubElement(totals, f"{{{ET.QName(group).namespace}}}VAT").text = rate
    return group


def populate(bill, summary, parts):
    key, total, field, change, net, _ = summary
    ns = ET.QName(bill).namespace
    group = bill.find("{*}BoQBody/{*}BoQCtgy")
    group.getparent()[:] = [group]
    group.set("RNoPart", "1")
    body = group.find("{*}BoQBody")
    template = body.find("{*}BoQCtgy")
    body[:] = [
        section(template, i, rate, amount)
        for i, (*_, rate, amount) in enumerate(parts, 1)
    ]
    subgroup = group.find("{*}Totals")
    subgroup.find("{*}Total").text = total
    totals = ET.SubElement(bill.find("{*}BoQInfo"), f"{{{ns}}}Totals")
    at_bill = key in {"1", "2"}
    ET.SubElement(totals, f"{{{ns}}}Total").text = total if at_bill else net
    target = totals if at_bill else subgroup
    ET.SubElement(target, f"{{{ns}}}{field}").text = change
    ET.SubElement(target, f"{{{ns}}}TotAfterDisc").text = net


def variants(samples, root):
    sources = {path.parent.name: path for _, path, *_ in samples}
    lines = Path(__file__).with_name("vat.tsv").read_text(encoding="utf-8").splitlines()
    rows = [line.split("\t") for line in lines]
    (root / "prices").mkdir(exist_ok=True)
    for xsd, version, phase, namespace, family in entries(root / "files"):
        if phase != "86" or version == "3.1":
            continue
        source = sources["77" if version == "3.2" else "58"]
        tree = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
        tree.find("{*}GAEBInfo/{*}Version").text = version
        tree.find("{*}GAEBInfo/{*}VersDate").text = xsd.stem.split("_")[-1]
        ns = ET.QName(tree.getroot()).namespace
        for summary, parts in groupby(rows, key=lambda row: row[:6]):
            document = deepcopy(tree)
            bill = document.find("{*}Award/{*}BoQ")
            populate(bill, summary, parts)
            target = root / "generated" / f"vat-{version}-{summary[0]}.xml"
            data = ET.tostring(document, encoding="utf-8")
            target.write_bytes(data.replace(ns.encode(), namespace.encode(), 1))
            reference = "\t".join((bill.attrib["ID"], *summary[-2:]))
            (root / "prices" / f"{target.stem}.bill").write_text(
                reference, encoding="utf-8"
            )
            yield xsd, target, version, phase, family, "vat"

            net = document.find(".//{*}TotAfterDisc")
            net.text = str(Decimal(net.text) + Decimal("0.01"))
            altered = target.with_name("cent-" + target.name)
            data = ET.tostring(document, encoding="utf-8")
            altered.write_bytes(data.replace(ns.encode(), namespace.encode(), 1))
            yield xsd, altered, version, phase, family, "wrong-discount"
