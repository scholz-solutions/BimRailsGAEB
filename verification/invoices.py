"""GAEB 3.2 §§8.4.3, 8.4.7–9, 3.3/3.4 §§8.1.3, 8.2.2. Sortsys contract and invoice."""

import re
from decimal import ROUND_HALF_UP, Decimal
from itertools import chain
from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
import invoice_totals
from lxml import etree as ET
from profiles import entries
from valuation import DECIMAL, amounts
from valuation import results as valuations


def operands(item):
    tag = ET.QName(item).localname
    first, second = ("BillQty", "UP") if tag == "Item" else ("ITMarkup", "Markup")
    data = [
        item.findtext(
            "{*}" + field, default="0" if field == "DiscountPcnt" else ""
        ).strip()
        for field in (first, second, "DiscountPcnt", "IT")
    ]
    if all(DECIMAL.fullmatch(v) for v in data):
        return (tag, *data[:-1]), Decimal(data[-1])
    return None


def observations(path):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = {"g": ET.QName(tree.getroot()).namespace}
    for item in tree.xpath(
        "/g:GAEB/g:Invoice//g:Itemlist/*[self::g:Item or self::g:MarkupItem]",
        namespaces=ns,
    ):
        # tgCONo reserves 0 for the main contract and 999 for the entire order.
        number = item.findtext("{*}CONo", default="").strip()
        if (
            re.fullmatch(r"[+]?[0-9]+", number)
            and 1 <= int(number) < 999
            and item.findtext("{*}COStatus") != "Approved"
        ):
            yield "invoice.approval"
        if pair := operands(item):
            yield pair
    yield from invoice_totals.references(tree, ns)


def references(rows):
    facts = {
        path: list(observations(path))
        for _, path, _, phase, _, kind, _ in rows
        if phase in {"89", "89B"} and kind not in {"truncated", "entity", "utf8"}
    }
    return valuations(facts, "invoice.amount")


def adapt(raw, schema, version):
    release = schema.stem.split("_")[-1].encode()
    return (
        raw.replace(b'/3.3"', b"/" + version.encode() + b'"')
        .replace(b"<Version>3.3", b"<Version>" + version.encode())
        .replace(b"2021-05", release)
    )


def supporting(data):
    return (
        re.sub(
            b"<InvoiceHeader>.*?</InvoiceHeader>|<InvoiceRecipient>.*?</TotalGross>",
            b"",
            data,
        )
        .replace(b"/DA89/", b"/DA89B/")
        .replace(b"<DP>89<", b"<DP>89B<")
    )


def change(data, status, number=1, count=1):
    quantity = b"<Qty>" if b"<Award>" in data else b"<BillQty>"
    prefix = f"<CONo>{number}</CONo>\n<COStatus>{status}</COStatus>".encode()
    return data.replace(quantity, prefix + quantity, count)


def indexed(data, part, index):
    # Both tgRNoPart and tgRNoIndex inherit whiteSpace=collapse from xs:token.
    level = b"<BoQBkdn><Type>Index</Type><Length>1</Length><Num>No</Num></BoQBkdn>"
    return (
        data.replace(b"<Totals>", level + b"<Totals>", 1)
        .replace(
            b'RNoPart="1"', b'RNoPart="' + part + b'" RNoIndex="' + index + b'"', 1
        )
        .replace(b'RNoPart="01"', b'RNoPart="' + part + b'"', 1)
    )


def variants(source, reply, phase):
    yield source, reply, "", 0
    contract = indexed(source, b"1", b"A")
    yield contract, indexed(reply, b" 1&#x9;", b" A&#x9;"), "", 0
    yield contract, indexed(reply, b"1", b"B"), "position", 1
    no_bill = re.sub(b"<BoQ .*?</BoQ>", b"", reply)
    yield source, no_bill, "bill" if phase == "89B" else "", 1
    yield re.sub(b"<BoQ .*?</BoQ>", b"", source), no_bill, "", 0
    yield source, reply.replace(b'RNoPart="1"', b'RNoPart="99"', 1), "position", 1
    yield (
        source,
        reply.replace(b'RNoPart="2"', b'RNoPart="1"', 1),
        "position",
        slice(1, 2),
    )
    yield (
        source.replace(b"<Qty>", b"<NotAppl>Yes</NotAppl><Qty>", 2),
        reply,
        "cancelled",
        2,
    )
    approved = change(source, "Approved")
    answer = change(reply, "Approved")
    yield approved, answer, "", 0
    yield approved, change(reply, "Approved", 2), "change", 1
    yield approved, reply, "change", 1
    yield source, answer, "change", 1
    yield change(source, "Rejected"), answer, "change", 1
    for status in (
        "Recog",
        "Filed",
        "Offered",
        "Withdrawn",
        "Rejected",
        "ObjToRecj",
        "FormAckn",
    ):
        yield (
            change(source, "Approved", count=2),
            change(reply, status, count=2),
            "approval",
            2,
        )
    for number in (0, 999):
        yield (
            change(source, "Rejected", number),
            change(reply, "Rejected", number),
            "",
            0,
        )


def locations(raw, code, count):
    if not code:
        return "-"
    parser = expat.ParserCreate()
    points = []
    tag = {
        "approval": "COStatus",
        "bill": "Invoice",
        "amount": "IT",
        "contract-amount": "IT",
        "contract-unit": "QU",
    }.get(code, "Item")

    def start(name, _attrs):
        if name == tag:
            points.append(
                f"invoice.{code}@{parser.CurrentLineNumber}:{parser.CurrentColumnNumber + 1}"
            )

    parser.StartElementHandler = start
    parser.Parse(raw, True)
    selected = points[count] if isinstance(count, slice) else points[:count]
    assert selected
    return ",".join(selected)


def originals(root):
    schemas = {
        (v, h): x
        for x, v, h, _, _ in entries(root / "files")
        if h in {"86", "89", "89B"}
    }
    original = (root / "files/sortsys/sortsys.x86").read_bytes()
    receipt = (root / "files/sortsys/sortsys.x89").read_bytes()
    for (version, phase), xsd in schemas.items():
        if phase == "86":
            continue
        contract = schemas[version, "86"]
        source = adapt(original, contract, version)
        reply = adapt(receipt if phase == "89" else supporting(receipt), xsd, version)
        yield contract, xsd, version, phase, source, reply


def pairs(root):
    for contract, xsd, version, phase, source, reply in originals(root):
        for a, b, code, count in variants(source, reply, phase):
            yield contract, xsd, version, phase, a, b, locations(b, code, count)


def charged(data, row, total):
    kind, base, price, pct = row
    item = data.split(b"<Item ", 1)[1].split(b"</Item>", 1)[0]
    start, body = item.split(b">", 1)
    description = body[body.index(b"<Description>") :]
    if kind == "Item":
        qty = "Qty" if b"<Award>" in data else "BillQty"
        fields = f"<{qty}>{base}</{qty}><QU>m</QU><UP>{price}</UP>"
    else:
        fields = f"<MarkupType>AllInCat</MarkupType><ITMarkup>{base}</ITMarkup><Markup>{price}</Markup>"
    fields += f"<DiscountPcnt>{pct}</DiscountPcnt><IT>{total}</IT>"
    part = (
        b"<"
        + kind.encode()
        + b" "
        + start
        + b">"
        + fields.encode()
        + description
        + b"</"
        + kind.encode()
        + b">"
    )
    updated = data.replace(b"<Item " + item + b"</Item>", part, 1)
    tree = ET.fromstring(updated)
    assert len(tree.findall(".//{*}BoQCtgy")) == 1
    assert len(tree.findall(".//{*}Totals/{*}Total")) == 2
    assert tree.find(".//{*}Totals/{*}TotAfterDisc") is None
    net = sum(Decimal(n.text) for n in tree.iter("{*}IT"))
    for field in tree.iter("{*}Total"):
        field.text = str(net)
    for gross in tree.iter("{*}TotalGross"):
        vat = Decimal(tree.findtext(".//{*}InvoiceShare/{*}Percent"))
        gross.text = str(
            (net * (1 + vat / 100)).quantize(Decimal("0.01"), ROUND_HALF_UP)
        )
    return ET.tostring(tree, encoding="utf-8")


def calculations(root):
    # GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17. The first example needs two rounding steps.
    expected = amounts(
        [
            ("Item", "73.789", "9.770", "1.5"),
            ("Item", "-5.000", "72.717", "-1.5"),
            ("MarkupItem", "75.50", "1.000000", "2.5"),
        ]
    )
    for x, y, v, h, source, reply in originals(root):
        for row, total in expected.items():
            contract = charged(source, row, total)
            for diff in (Decimal(0), Decimal("0.01")):
                bill = charged(reply, row, total + diff)
                yield (
                    x,
                    y,
                    v,
                    h,
                    contract,
                    bill,
                    locations(bill, "amount", 1) if diff else "-",
                )
        # UP may be absent from an invoice. IT then cannot be checked in isolation.
        yield x, y, v, h, source, reply.replace(b"<UP>72.717</UP>", b"", 1), "-"


def omitted_prices(root):
    # X89/B tgItem groups UP, UPComp* and DiscountPcnt in one optional sequence.
    # GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 use BillQty rather than the ordered Qty.
    rows = [
        ("Item", "73.789", "9.770", "1.5"),
        ("Item", "-5.000", "72.717", "-1.5"),
        ("Item", "0.000", "9.770", "1.5"),
    ]
    contract = [("Item", "100.000", rate, pct) for _, _, rate, pct in rows]
    totals = amounts([*rows, *contract])
    for x, y, v, h, source, reply in originals(root):
        for ordered, billed in zip(contract, rows, strict=True):
            original = charged(source, ordered, totals[ordered])
            for change in (Decimal(0), Decimal("0.01"), Decimal("-0.01")):
                data = charged(reply, billed, totals[billed] + change)
                bill = re.sub(
                    b"<UP>[^<]+</UP><DiscountPcnt>[^<]+</DiscountPcnt>",
                    b"",
                    data,
                    count=1,
                )
                assert data != bill
                expected = locations(bill, "contract-amount", 1) if change else "-"
                yield x, y, v, h, original, bill, expected
                if not change:
                    other = bill.replace(b"<QU>m</QU>", b"<QU>m2</QU>", 1)
                    yield (
                        x,
                        y,
                        v,
                        h,
                        original,
                        other,
                        locations(other, "contract-unit", 1),
                    )


def run(root, verdicts):
    out = root / "invoices"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    tests = []
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (contract, invoice, v, h, a, b, expected) in enumerate(
            chain(pairs(root), calculations(root), omitted_prices(root))
        ):
            source = out / f"{i}.X86"
            target = out / f"{i}.X{h}"
            source.write_bytes(a)
            target.write_bytes(b)
            tests.append((contract, source, v, "86", "Award"))
            tests.append((invoice, target, v, h, "Invoice"))
            print(contract, source, invoice, target, expected, sep="\t", file=cases)
    with manifest.open("w", encoding="utf-8") as probe:
        for test in sorted(tests):
            print(*test, "invoice", sep="\t", file=probe)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 410, [
        (i, v) for i, v in enumerate(answers) if v != "valid"
    ][:6]


def sites(errors):
    return sorted(
        f"{e.code}@{e.line}:{e.column}" for e in errors if e.code.startswith("invoice.")
    )


def check(root):
    cases = (root / "invoices/cases.tsv").read_text(encoding="utf-8").splitlines()
    schemas = {}
    for row in cases:
        x, a, y, b, expected = row.split("\t")
        for schema in x, y:
            if schema not in schemas:
                schemas[schema] = gaeb.Schema(Path(schema))
        source, reply = (gaeb.Document(Path(p).read_bytes()) for p in (a, b))
        assert not schemas[x].validate(source), a
        assert not schemas[y].validate(reply), b
        wanted = sorted(expected.split(",")) if expected != "-" else []
        actual = sites(source.check_invoice(reply))
        assert actual == wanted, (b, actual, wanted)
        assert sites(reply.check_rules()) == [
            d for d in wanted if d.startswith(("invoice.approval@", "invoice.amount@"))
        ], b
    print(
        len(cases),
        "X86 → X89/X89B pairs checked against the Sortsys example and GAEB §8",
    )
