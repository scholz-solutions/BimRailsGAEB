"""GAEB §7. REB-VB 23.003 (2009) §4.1 compares both editions, pp. 28–30."""

from pathlib import Path

import bimrails_gaeb as gaeb
from measurements import exact, references, row


def take(address, fn, values, mark=" ", index=" "):
    raw = row(address, mark + " " * 16 + f"{fn:02}" + values)
    assert len(raw) == 80
    return raw[:11] + index + raw[12:]


def cells(*values, end=" "):
    fields = [f"{value:>{9 if i == 0 else 6}}" for i, value in enumerate(values)]
    return " ".join(fields) + end


def fixed_fields():
    # REB-VB 23.003 (2009) §§2.1.2–3, 2.2.8 and §2.5.1 table 1 pp. 18–20.
    a, b = "0001A0", "0001B0"
    for sign in ("-1000", "+1000"):
        yield [take(a, 0, cells(sign, end="="))], "sign"
        yield [take(a, 4, cells(2000, sign))], "sign"
    for fn in (0, 30):
        yield [take(a, fn, "     2000^  3000=")], "operator"
    yield [take(a, 0, "     2000+ -1000=")], "sign"
    for fn, data, value in (
        (0, cells(1000, end="="), "negative"),
        (4, cells(1000, 2000), "negative_product"),
    ):
        line = take(a, fn, data)
        yield [line[:22] + "-" + line[23:]], value
    expr = "     2000+  3000*  4000/  6000-  2000="
    yield [take(a, 0, expr)], "fixed_math"
    yield [take(a, 91, "2**3=")], "free_power"
    yield [take(a, 21, cells("", -3000, 0, 0, "+4000", end="="))], "distance"
    yield [take(a, 21, cells(-1000, 0, 0, 3000, 4000, end="="))], "sign"
    start = take(a, 22, cells("", -1000, 0, -1000, 1000))
    for depth, result in (("", "triangle"), ("+1000", "sign")):
        yield [start, take(b, 22, cells(depth, 0, 1000, -1000, 0, end="="))], result
    for fn, fields, result in ((23, (), "profile"), (25, (2000, 2000), "trapezoid")):
        start = take(a, fn, cells("-0,5", 1000, *fields))
        station = "+1,5" if fn == 23 else "+0,5"
        for height, expected in ((1000, result), (-1000, "sign")):
            yield (
                [start, take(b, fn, cells(station, height, *fields, end="="))],
                expected,
            )


def fixed_cases(out, xsd, template, table):
    for i, (lines, expected) in enumerate(fixed_fields()):
        target = out / f"{xsd.stem}-fixed-{i}.X31"
        data = document(template, 2009, {1: lines})
        target.write_bytes(data.encode())
        if expected in {"sign", "operator"}:
            prefix = data[: data.rindex("<QTakeoff ")].splitlines()
            site = f"{len(prefix)}:{len(prefix[-1]) + 1}"
            expected = f"measurement.{expected}@{site}"
        yield target, table.get(expected, expected)


def references_by_oz():
    # MWM, Das Freie REB Buch (2019), §2.8 and p. 16. Position 2 precedes
    # position 10 numerically even if its XML and sheet address come later.
    stored = take("0006C0", 91, "(1,45*7,45)+(5,45*8,23)=", "E")
    reuse = take("0001A0", 91, "0006C0*0,30=")
    yield {10: [reuse], 2: [stored]}, "volume,area", "reject"
    plain = stored.replace("E", " ")
    yield {10: [reuse], 2: [plain]}, "reject", "volume,area"
    helper = stored.replace("E", "H")
    yield {10: [helper], 2: [reuse]}, "reject", "-,volume"
    yield {10: [reuse], 2: [helper]}, "volume,-", "volume,-"


# §4.1 p. 28, MWM pp. 12–13. FN 30–32 previously limited to 30 values.
def lengths():
    for fn in (0, 30, 31, 32, 91):
        operator = "+" if fn in (0, 30, 91) else " "
        data = "0" if fn == 91 else operator.join(["        0", *(["     0"] * 4)])
        for count in (6, 7):
            rows = [
                take(f"0001A{i}", fn, data + ("=" if i + 1 == count else operator))
                for i in range(count)
            ]
            yield rows, "reject" if count > 6 else "0", "0"


def lines():
    # MWM §2.7 and the official REB-VB §2.4 rounding example.
    a, b, c = "0001A0", "0001B0", "0001C0"
    yield (
        [take(a, 4, cells(2980, 4770, 365)), take(b, 4, cells(7169, 2000, 365), "Z")],
        "sum79",
        "sum09",
    )
    yield (
        [take(a, 91, "123456789/100000000=", "H"), take(b, 91, "0001A0*100000000=")],
        "helper79",
        "helper09",
    )
    for mark in ("Z", "P"):
        yield (
            [take(a, 91, "1="), take(b, 91, "2=", mark), take(c, 91, "0001B0=")],
            "subtotal",
            "subtotal",
        )
    yield [take(a, 91, "0001B0="), take(b, 91, "2=", "H")], "reject", "2"
    yield [take(a, 91, "2="), take(b, 91, "0001A0=")], "reject", "double"
    yield [take(a, 91, "2=", "S")], "reject", "2"
    yield [take(a, 91, "2=", index="A")], "reject", "2"
    yield [take(a, 91, "2=", index="1")], "2", "2"
    yield [take(a, 91, "sin(100)=")], "reject", "sine"
    yield [row(a, "*#Bild image.jpg"), take(b, 91, "2=")], "2", "2"
    yield from lengths()
    # §4.1 pp. 28, 30 and §2.5.1 table 1.
    yield [take(a, 21, cells("", -3000, 0, 0, 4000, end="="))], "reject", "distance"
    yield (
        [take(a, 21, cells("", 0, 0)), take(b, 21, cells("", 3000, 4000, end="="))],
        "reject",
        "distance",
    )
    yield (
        [take(a, 91, "3=", "H"), take(b, 21, cells("", 0, 0, a, 4000, end="="))],
        "reject",
        "distance",
    )
    yield (
        [
            take(a, 22, cells("", 0, 0, 0, 1000)),
            take(b, 22, cells("", 1000, 1000, 0, 0, end="=")),
        ],
        "triangle",
        "triangle",
    )
    for x, y, old in (
        (0, 2000, "profile"),
        (-500, 1500, "reject"),
        ("0,5", "2,5", "reject"),
    ):
        yield (
            [take(a, 23, cells(x, 1000)), take(b, 23, cells(y, 1000, end="="))],
            old,
            "profile",
        )
    yield (
        [
            take(a, 25, cells(0, 1000, 2000, 2000)),
            take(b, 25, cells(1000, 1000, 2000, 2000, end="=")),
        ],
        "reject",
        "trapezoid",
    )


def document(template, edition, positions):
    body = ""
    for oz, rows in positions.items():
        entries = "".join(
            f'\n<QDetermItem><QTakeoff Row="{line}"/></QDetermItem>' for line in rows
        )
        body += (
            f'<Item ID="p{oz}" RNoPart="{oz}"><QtyDeterm>{entries}</QtyDeterm></Item>'
        )
    return (
        template.replace("REB23003-1979", f"REB23003-{edition}")
        .replace("<Type>Lot</Type>", "<Type>Item</Type>")
        .replace("<Length>1</Length>", "<Length>4</Length>")
        .replace("<BoQBody/>", f"<BoQBody><Itemlist>{body}</Itemlist></BoQBody>")
    )


def foreign(out, rows):
    # BVBS 57 and 76 both use FN 25. Sortsys uses only FN 91.
    totals = references()["sortsys79"]
    for x, path, v, phase, family, kind, valid in rows:
        source = path.parent.name
        if not (
            valid
            and phase == "31"
            and kind == "foreign"
            and source in {"sortsys", "57", "76"}
        ):
            continue
        data = path.read_bytes()
        assert b"REB23003-2009" in data
        target = out / f"{source}-1979.X31"
        target.write_bytes(data.replace(b"REB23003-2009", b"REB23003-1979"))
        expected = ",".join(totals.values()) if source == "sortsys" else "reject"
        yield x, target, v, phase, family, "reb-editions", expected


def run(root, rows, verdicts):
    out = root / "reb-editions"
    out.mkdir(exist_ok=True)
    table = references()["editions"]
    cases = [({1: rows}, old, new) for rows, old, new in lines()] + list(
        references_by_oz()
    )
    manifest = out / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for x, path, v, phase, family, kind, valid in rows:
            if phase != "31" or kind != "valid" or not valid:
                continue
            template = path.read_text(encoding="utf-8")
            for target, result in fixed_cases(out, x, template, table):
                print(
                    x,
                    target,
                    v,
                    phase,
                    family,
                    "reb-fixed",
                    result,
                    sep="\t",
                    file=stream,
                )
            for i, (positions, old, new) in enumerate(cases):
                for edition, expected in [(1979, old), (2009, new)]:
                    target = out / f"{x.stem}-{edition}-{i}.X31"
                    target.write_bytes(document(template, edition, positions).encode())
                    result = ",".join(
                        table.get(key, key) for key in expected.split(",")
                    )
                    print(
                        x,
                        target,
                        v,
                        phase,
                        family,
                        "reb-editions",
                        result,
                        sep="\t",
                        file=stream,
                    )
        for entry in foreign(out, rows):
            print(*entry, sep="\t", file=stream)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * (8 * len(cases) + 4 * 19 + 3), [
        (i, x) for i, x in enumerate(answers) if x != "valid"
    ][:3]


def check(root):
    cases = (root / "reb-editions/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 343
    schemas = {}
    for line in cases:
        x, path, _, _, _, kind, expected = line.split("\t")
        raw = Path(path).read_bytes()
        doc = gaeb.Document(raw)
        if x not in schemas:
            schemas[x] = gaeb.Schema(Path(x))
        assert not schemas[x].validate(doc), path
        if kind == "reb-fixed":
            found = [f"{d.code}@{d.line}:{d.column}" for d in doc.check_rules()]
            assert found == ([expected] if "@" in expected else []), (
                path,
                found,
                expected,
            )
        verify(doc, expected, raw, path)
    print(len(cases), "REB 1979 and 2009 calculations in X31")


def verify(doc, expected, raw, path):
    if expected.startswith(("reject", "measurement.")):
        try:
            doc.measurements()
        except ValueError as exc:
            site = expected.partition("@")[2]
            assert str(exc).startswith(f"measurement.row at {site}"), (path, exc)
            return
        raise AssertionError(path)
    for item, amount in zip(doc.measurements(), expected.split(","), strict=True):
        exact(item.total, "" if amount == "-" else amount)
        assert item.estimated == any(r.row[12] == "S" for r in item.rows)
        for record in item.rows:
            if record.row[12] == "*":
                image = "image.jpg" if b"REB23003-2009" in raw else None
                assert record.image == image
