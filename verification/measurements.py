"""BVBS Mengenermittlung 3.3, 11.06.2021 §§1.1–2.10, Ausdruck 55/56."""

from collections import defaultdict
from decimal import ROUND_HALF_UP, Decimal, localcontext
from pathlib import Path
from random import Random

import bimrails_gaeb as gaeb
from mapping_keys import reject_keys
from tender import DATE, xml

EARTH, AREA = "001.002.0010", "001.002.0030"
IMAGE = "musterzeichnung.jpg"
PROGRAM = f"bimrails-gaeb {gaeb.version()}"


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

    def append(rows):
        return doc.add_takeoffs(schema, DATE, PROGRAM, rows=rows)

    key = next(iter(additions))
    reject_keys(append, key, additions[key], [])
    output = append(dict(additions))
    assert (
        doc.to_bytes() == raw and not output.diagnostics and not schema.validate(output)
    )
    header = xml(output.to_bytes()).find("{*}GAEBInfo")
    assert (
        header.findtext("{*}Date") == DATE
        and header.findtext("{*}ProgSystem") == PROGRAM
    )
    assert output.version == header.findtext("{*}Version") == "3.3"
    assert header.findtext("{*}VersDate") == "2021-05"
    return output


# REB-VB 23.003 (2009) §§2.1.4, 2.4. The printed cube root examples
# agree at three places, but only the second input uses an exact third.
def powers():
    for base, exponent, factor in (
        ("125", "0.33333", 1),
        ("125", "(1/3)", 1),
        ("125", "0.33333", 100000),
        ("32", "0.2", 10000),
        ("16", "0.75", 1),
        ("27", "(2/3)", 1000),
        ("2", "1.25", 1),
        ("2", "(-2.75)", 1000),
        ("81", "(-0.25)", 1),
        ("0.0075", "0.1", 10000),
        ("0.00000000000000003125", "0.2", 1),
        ("0", "0.25", 1),
        ("2.25", "0.5", 1),
    ):
        with localcontext() as context:
            context.prec = 160
            numerator, _, denominator = exponent.strip("()").partition("/")
            value = Decimal(numerator) / Decimal(denominator or "1")
            total = (Decimal(base) ** value * factor).quantize(
                Decimal("0.001"), rounding=ROUND_HALF_UP
            )
        product = f"*{factor}" if factor != 1 else ""
        expression = f"{base}**{exponent}{product}=".replace(".", ",")
        yield str(total), row("0001D0", " " * 17 + "91" + expression)

    # After scaling, the fourth root exceeds a half-thousandth by about 10^-16.
    with localcontext() as context:
        context.prec = 200
        context.rounding = ROUND_HALF_UP
        near = Decimal(1) + Decimal("2e-99") + Decimal("4e-112")
        square = round(Decimal(2).sqrt().scaleb(96), 3)
        fourth = round(near.sqrt().sqrt().scaleb(96), 3)
    yield str(square), row("0001D0", " " * 17 + "912**0,5*10**96=")
    expression = "(1+2/10**99+4/10**112)**0,25*10**96="
    yield str(fourth), row("0001D0", " " * 17 + "91" + expression)


# REB-VB 23.003 (2009) §§2.1.3–4, 2.2.5–6, 2.4. Equivalent formulas
# must preserve the amount printed by BVBS for 0001D0, including cancellation.
def mutations():
    yield from powers()
    expected = references()["55"]["0001D0"]
    for expression in (
        "(2**(-333)*2**333-1)*10**110+0,25=",
        "(1/(2**333)*2**333-1)*10**110+0,25=",
        "2**333-2**332*2+0,25=",
        "(2**1000)**0,5-2**500+0,25=",
        "(5**1000)**0,2-5**200+0,25=",
        "(5**900)**(1/3)-5**300+0,25=",
        "2**(-2)=",
        "2**1024/2**1023/8=",
        "((10**819)**5+1)**0/4=",
        "Sin(100)/4=",
        "(" * 16 + "0.25" + ")" * 16 + "=",
    ):
        yield expected, row("0001D0", " " * 17 + "91" + expression)
    for expression in (
        "1/(2**333-2**332*2)=",
        "0**(-2)=",
        "125**1/3=",
        "(-1)**(1/2)=",
        "(-125)**(1/3)=",
        "1/(1-1)=",
        "tan(100)=",
        "asin(2)=",
        "acos(-2)=",
        "0001D0=",
        "9999Z9=",
        "3*-4=",
        "1+2",
        "(" * 35 + "1=",
    ):
        yield "reject", row("0001D0", " " * 17 + "91" + expression)
    fixed = row("0001D0", " " * 17 + "00      250")
    yield expected, fixed
    yield "reject", fixed.replace("0001D0", "   1C0")
    rng = Random(23003)
    for column in (22, 23, 29, 30, 31, 40, 47, 54, 61, 68, 69, 72, 73, 74):
        char = rng.choice("€Üπ")
        yield "reject", fixed[:column] + char + fixed[column + 1 :]
    for invalid in (fixed[:-1], fixed + " ", "1" + fixed[1:]):
        yield "schema", invalid


def probes(out, sources, stream):
    expected = []
    original = row("0001D0", " " * 17 + "910,25=").encode()
    for name, version in (("57", "3.3"), ("76", "3.2")):
        xsd, source = sources[name]
        data = source.read_bytes()
        assert data.count(original) == 1
        for index, (result, replacement) in enumerate(mutations()):
            path = out / f"reb-{name}-{index}.x31"
            path.write_bytes(data.replace(original, replacement.encode()))
            print(
                xsd,
                path,
                version,
                "31",
                "QtyDeterm",
                "reb",
                result,
                sep="\t",
                file=stream,
            )
            expected.append("invalid" if result == "schema" else "valid")
    return expected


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
        outcomes = probes(out, sources, stream)
    answers = [v.partition("\t")[0] for v in verdicts(root, manifest)]
    assert answers == ["valid"] * 7 + outcomes, answers
    print(
        f"BVBS 3.2/3.3 and Sortsys X31, four extensions and {len(outcomes)} REB mutations checked by System.Xml"
    )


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


def check_probes(out):
    cases = (out / "probe.tsv").read_text(encoding="utf-8").splitlines()[7:]
    assert len(cases) == 2 * len(list(mutations()))
    schemas = {}
    for case in cases:
        xsd, path, _, _, _, kind, result = case.split("\t")
        assert kind == "reb"
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        data = Path(path).read_bytes()
        doc = gaeb.Document(data)
        assert bool(schemas[xsd].validate(doc)) == (result == "schema"), path
        if result in ("schema", "reject"):
            try:
                doc.measurements()
            except ValueError as exc:
                assert str(exc).startswith("measurement.row at "), exc
            else:
                raise AssertionError(path)
        else:
            item = doc.measurements()[0]
            assert number(item) == "001.001.0010"
            exact(item.total, result)
        assert doc.to_bytes() == data


def check(root):
    out = root / "measurements"
    check_probes(out)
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
