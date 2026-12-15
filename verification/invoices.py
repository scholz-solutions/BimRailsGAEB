"""GAEB 3.2 §§8.4.3, 8.4.7–9, 3.3/3.4 §§8.1.3, 8.2.2. Sortsys contract and invoice."""

import re
from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
from lxml import etree as ET
from profiles import entries


def additional(path, phase, kind):
    if phase not in {"89", "89B"} or kind in {"truncated", "entity", "utf8"}:
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = {"g": ET.QName(tree.getroot()).namespace}
    # GAEB 3.2 §8.4.9, 3.3/3.4 §§8.1.3.8, 8.2.2.8. XSD tgCONo reserves
    # 0 for the main contract and 999 for the entire order.
    for change in tree.xpath(
        "/g:GAEB/g:Invoice//g:Itemlist/*[self::g:Item or self::g:MarkupItem]"
        "[not(g:COStatus='Approved')]/g:CONo",
        namespaces=ns,
    ):
        number = (change.text or "").strip()
        if re.fullmatch(r"[+]?[0-9]+", number) and 1 <= int(number) < 999:
            yield "invoice.approval"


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


def variants(source, reply, phase):
    yield source, reply, "", 0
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
    tag = {"approval": "COStatus", "bill": "Invoice"}.get(code, "Item")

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


def pairs(root):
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
        for a, b, code, count in variants(source, reply, phase):
            yield contract, xsd, version, phase, a, b, locations(b, code, count)


def run(root, verdicts):
    out = root / "invoices"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    tests = []
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (contract, invoice, v, h, a, b, expected) in enumerate(pairs(root)):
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
    assert answers == ["valid"] * 200, [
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
        assert sites(reply.check_rules()) == [d for d in wanted if "approval" in d], b
    print(
        len(cases),
        "X86 → X89/X89B pairs checked against the Sortsys example and GAEB §8",
    )
