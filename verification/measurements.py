"""BVBS Mengenermittlung 3.3, 11.06.2021 §§1.1–2.10, Ausdruck 55/56."""

from collections import defaultdict
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from tender import DATE, PROGRAM, xml

EARTH, AREA = "001.002.0010", "001.002.0030"
IMAGE = "musterzeichnung.jpg"


def references():
    result = defaultdict(dict)
    data = Path(__file__).with_name("measurements.tsv").read_text(encoding="utf-8")
    for line in data.splitlines():
        source, key, value = line.split("\t")
        result[source][key] = value
    assert len(result["55"]) == 63 and len(result["sortsys"]) == 30
    return result


def steps():
    refs = references()
    base = refs["55"]
    for original in ("57", "76", "sortsys"):
        yield original, None, {}, refs["sortsys"] if original == "sortsys" else base
    printed = base | refs["56"]
    first = base | {key: printed[key] for key in (EARTH, "0003D0")}
    yield (
        "2-4",
        "57",
        {EARTH: [row("0003D0", " neu             04    14500   6000   3000")]},
        first,
    )
    comment = row("0004O0", "*Berechnung von Teilflächen")
    helper = row("0004P0", "Hneu             04   155000  99000")
    yield "2-5", "2-4", {AREA: [comment, helper]}, first | {"0004P0": printed["0004P0"]}
    # §2.6 asks for 999 and "neu", neither appears in the printout for 0004O5.
    factor = row("0004O5", " neu       999000910004P0=")
    yield "2-6", "2-5", {AREA: [factor]}, printed | refs["54"]
    plain = row("0004O5", "                 910004P0=")
    yield (
        "print",
        "2-4",
        {AREA: [comment, plain, helper.replace("neu", "Neu")]},
        printed,
    )


def row(address, body):
    return f"{'':12}{body:<57}{address}     "


def key(item):
    path = [n.get("RNoPart") for n in item.iterancestors("{*}BoQCtgy")]
    return ".".join(
        filter(None, [*reversed(path), item.get("RNoPart"), item.get("RNoIndex")])
    )


def listed(data):
    return {
        key(item): (
            item.get("ID"),
            item.findtext("{*}QtyDeterm/{*}Qty", ""),
            [n.get("Row") for n in item.findall(".//{*}QTakeoff")],
        )
        for item in xml(data).findall(".//{*}Itemlist/{*}Item")
    }


def expectations(path, items, values):
    with path.open("w", encoding="utf-8") as stream:
        for oz, (item, stated, rows) in items.items():
            print(
                item, oz, values.get(oz, ""), stated, len(rows), sep="\t", file=stream
            )
            for raw in rows:
                assert len(raw) == 80
                address = raw[69:75]
                note = raw[13 : 69 if raw[12] == "*" else 22].strip()
                image = IMAGE if address == "0004I0" else ""
                if image:
                    assert oz == AREA and note == "#Bild " + IMAGE
                print(
                    address,
                    note,
                    image,
                    values.get(address, ""),
                    raw,
                    sep="\t",
                    file=stream,
                )


def extend(out, source, kind, changes):
    items = listed(source.read_bytes())
    additions = {}
    for oz, new in changes.items():
        item, _, rows = items[oz]
        rows.extend(new)
        rows.sort(key=lambda s: s[69:75])
        additions[item] = new
    with (out / f"{kind}.add").open("w", encoding="utf-8") as stream:
        for item, rows in additions.items():
            for text in rows:
                print(item, text, sep="\t", file=stream)
    return items


def apply(schema, source, edits):
    raw = source.read_bytes()
    doc = gaeb.Document(raw)
    assert not doc.diagnostics and doc.phase == "31" and not schema.validate(doc)
    additions = defaultdict(list)
    for line in edits.read_text(encoding="utf-8").splitlines():
        item, text = line.split("\t")
        additions[item].append(text)
    if not additions:
        return doc
    output = doc.add_takeoffs(schema, DATE, PROGRAM, rows=dict(additions))
    assert (
        doc.to_bytes() == raw and not output.diagnostics and not schema.validate(output)
    )
    header = xml(output.to_bytes()).find("{*}GAEBInfo")
    assert (
        header.findtext("{*}Date") == DATE
        and header.findtext("{*}ProgSystem") == PROGRAM
    )
    assert output.version == "3.3" and header.findtext("{*}VersDate") == "2021-05"
    return output


def run(root, rows, verdicts):
    out = root / "measurements"
    out.mkdir(exist_ok=True)
    sources = {
        p.parent.name: (x, p)
        for x, p, _, phase, _, k, ok in rows
        if phase == "31" and k == "foreign" and ok
    }
    (contract,) = [
        p
        for _, p, _, phase, _, k, ok in rows
        if phase == "86" and p.parent.name == "58" and k == "foreign" and ok
    ]
    (out / "contract").write_text(str(contract), encoding="utf-8")
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as stream,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for kind, parent, changes, values in steps():
            xsd, source = sources[parent or kind]
            expected = extend(out, source, kind, changes)
            expectations(out / f"{kind}.expected", expected, values)
            doc = apply(gaeb.Schema(xsd), source, out / f"{kind}.add")
            assert listed(doc.to_bytes()) == expected
            target = source
            if changes:
                target = (
                    out / ("Ex" + sources["57"][1].name)
                    if kind == "2-6"
                    else out / f"Ex-{kind}.X31"
                )
                target.write_bytes(doc.to_bytes())
                sources[kind] = (xsd, target)
            print(
                xsd,
                target,
                doc.version,
                "31",
                "QtyDeterm",
                "measurement" if changes else "foreign",
                sep="\t",
                file=stream,
            )
            print(kind, xsd, source, target, sep="\t", file=cases)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 7, answers
    print("BVBS 3.2/3.3 and Sortsys X31, four extensions checked by System.Xml")


def number(value):
    return ".".join(filter(None, [*value.categories, value.item, value.index]))


def contract(doc):
    order = doc.reconcile_items(doc)
    oz = list(map(number, order))
    assert {
        "001.001.0010.1",
        "001.001.0010.A",
        "999.999.9999",
        "999.999.9999.z",
    } <= set(oz)
    qty = [n.value for n in doc.decimals if n.name == "Qty"]
    assert qty[oz.index(AREA)] == Decimal("12345678.012")
    assert doc.bill_totals()[0].net == Decimal("1956485.20")
    return oz


def exact(value, expected):
    if expected:
        assert isinstance(value, Decimal) and value == Decimal(expected), (
            value,
            expected,
        )
    else:
        assert value is None


def verify(lines, measure):
    item, oz, total, stated, count = next(lines).split("\t")
    assert (measure.id, number(measure), len(measure.rows)) == (item, oz, int(count))
    assert not measure.estimated
    exact(measure.total, total)
    exact(measure.stated, stated)
    for row in measure.rows:
        address, note, image, amount, raw = next(lines).split("\t")
        assert (row.address, row.explanation, row.image, row.row) == (
            address,
            note,
            image or None,
            raw,
        )
        exact(row.value, amount)


def check(root):
    out = root / "measurements"
    path = Path((out / "contract").read_text(encoding="utf-8"))
    ordered = contract(gaeb.Document(path.read_bytes()))
    image = root / "files/59/Musterzeichnung.jpg"
    assert image.name.lower() == IMAGE and image.read_bytes().startswith(b"\xff\xd8")
    cases = (out / "cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 7
    for line in cases:
        kind, xsd, source, target = line.split("\t")
        doc = apply(gaeb.Schema(Path(xsd)), Path(source), out / f"{kind}.add")
        assert doc.to_bytes() == Path(target).read_bytes()
        measures = doc.measurements()
        if kind == "sortsys":
            assert len(measures) == 6
        else:
            assert list(map(number, measures)) == ordered
        lines = iter(
            (out / f"{kind}.expected").read_text(encoding="utf-8").splitlines()
        )
        for measure in measures:
            verify(lines, measure)
        assert next(lines, None) is None
