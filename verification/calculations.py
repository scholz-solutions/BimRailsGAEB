"""GAEB 3.2 §10.2, 3.3/3.4 §10.3.2. Assign Sortsys X52 data to existing positions."""

import re
from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
from descriptions import complement


def sites(xml, code, tag, selection):
    parser = expat.ParserCreate()
    points = []

    def start(name, _attrs):
        if name == tag:
            points.append(
                f"cost.{code}@{parser.CurrentLineNumber}:{parser.CurrentColumnNumber + 1}"
            )

    parser.StartElementHandler = start
    parser.Parse(xml, True)
    selected = points[selection]
    assert selected
    return ",".join(sorted(selected))


def bidder(xml, *labels):
    body = "".join(complement(label, "Bidder") for label in labels)
    return xml.replace("<DetailTxt>", "<ComplTSB>Yes</ComplTSB><DetailTxt>" + body, 1)


def variants(source, reply):
    # §§4.6.17/18. The project currency is informational.
    info = "<AwardInfo><Cur>EUR</Cur></AwardInfo>"
    bill = re.sub(
        "<CostApproach .*?</CostApproach>|<CostType .*?</CostType>", "", source
    )
    bill = bill.replace("<Award>", "<PrjInfo><Cur>USD</Cur></PrjInfo><Award>").replace(
        "</DP>", "</DP>" + info
    )
    costs = reply.replace("</DP>", "</DP>" + info).replace('ID="position_', 'ID="cost_')
    yield bill, costs, ()
    yield bill, costs.replace("EUR", "USD"), ("currency", "Cur", slice(1))
    # §4.2.1: complete OZ including categories and index, independent of local XML IDs.
    yield (
        bill,
        costs.replace('RNoPart="1"', 'RNoPart="2"', 1),
        ("position", "Item", slice(None)),
    )
    yield (
        bill,
        costs.replace('RNoPart="2"', 'RNoPart="1"', 1),
        ("position", "Item", slice(1, 2)),
    )
    yield (
        bill,
        costs.replace('RNoPart="11"', 'RNoPart="11" RNoIndex="A"'),
        ("position", "Item", slice(-1, None)),
    )
    partial = re.sub(r"(?<=</Item>)<Item .*?</Itemlist>", "</Itemlist>", costs)
    assert partial.count("<Item ") == 1
    yield bill, partial, ()
    # MarkupIt marks a surcharge basis. Only MarkupItem is a surcharge position.
    yield bill.replace("<Qty>", "<MarkupIt>Yes</MarkupIt><Qty>", 1), costs, ()
    surcharge = re.sub(
        r'<Item (ID="position_1_10" RNoPart="11">).*?(<Description>.*?</Description>)</Item>',
        r"<MarkupItem \1<MarkupType>AllInCat</MarkupType>\2</MarkupItem>",
        bill,
    )
    assert "<MarkupItem " in surcharge
    yield surcharge, costs, ("surcharge", "CostApproach", slice(-1, None))
    # §§4.6.15/16. Bidder additions are optional in X52, MarkLbl is xs:integer.
    request = bidder(bill, "1")
    yield request, costs, ()
    yield request, bidder(partial, "+01"), ()
    yield (
        request,
        bidder(partial, "1", "2"),
        ("complement", "TextComplement", slice(1, 2)),
    )
    yield (
        request,
        bidder(partial, "1", "+01"),
        ("complement", "TextComplement", slice(1, 2)),
    )


def pairs(rows):
    data = {
        (v, phase, kind): (schema, path)
        for schema, path, v, phase, _, kind, valid in rows
        if valid and phase in {"80", "52"} and kind in {"foreign", "cost-valid"}
    }
    for v in ("3.2", "3.3", "3.4"):
        x, bill = data[v, "80", "cost-valid"]
        y, costs = data[v, "52", "cost-valid"]
        for a, b, errors in variants(
            bill.read_text(encoding="utf-8"), costs.read_text(encoding="utf-8")
        ):
            yield x, y, v, a, b, errors
    x, bill = data["3.3", "80", "foreign"]
    y, costs = data["3.3", "52", "foreign"]
    assert costs.name == "sortsys.x52" and bill.name == "sortsys.x80"
    yield (
        x,
        y,
        "3.3",
        bill.read_text(encoding="utf-8"),
        costs.read_text(encoding="utf-8"),
        ("key-missing", "CostApproach", slice(None)),
    )


def run(root, rows, verdicts):
    out = root / "calculations"
    out.mkdir(exist_ok=True)
    tests = {}
    manifest = out / "probe.tsv"
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for x, y, v, a, b, errors in pairs(rows):
            paths = []
            for schema, phase, xml in ((x, "80", a), (y, "52", b)):
                if xml not in tests:
                    path = out / f"{len(tests)}.X{phase}"
                    path.write_bytes(xml.encode())
                    tests[xml] = (schema, path, v, phase, "Award", "calculation")
                paths.append(tests[xml][1])
            expected = sites(b, *errors) if errors else "-"
            print(x, paths[0], y, paths[1], expected, sep="\t", file=cases)
    with manifest.open("w", encoding="utf-8") as probe:
        for row in sorted(tests.values()):
            print(*row, sep="\t", file=probe)
    for row, answer in zip(
        sorted(tests.values()), verdicts(root, manifest), strict=True
    ):
        assert answer == "valid", (row, answer)


def check(root):
    cases = (root / "calculations/cases.tsv").read_text(encoding="utf-8").splitlines()
    schemas = {}
    assert len(cases) == 37
    for row in cases:
        x, a, y, b, expected = row.split("\t")
        bill, costs = (gaeb.Document(Path(p).read_bytes()) for p in (a, b))
        for path, doc in ((x, bill), (y, costs)):
            if path not in schemas:
                schemas[path] = gaeb.Schema(Path(path))
            assert not schemas[path].validate(doc), path
        got = sorted(
            f"{e.code}@{e.line}:{e.column}" for e in bill.check_calculation(costs)
        )
        assert (",".join(got) or "-") == expected, (b, got, expected)
    try:
        bill.check_calculation(bill)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted X80 instead of X52")
    print(len(cases), "X52 calculations checked against existing bills")
