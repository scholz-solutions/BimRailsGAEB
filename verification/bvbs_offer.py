"""BVBS Bauausführung 3.3, 04.04.2024, nos. 1.9–1.16, 1.22, 2.1, 2.3–2.7."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from bids import category, check_table
from foreign import entry
from preparation import ADDRESS
from profiles import entries
from tender import DATE, name, xml

PROGRAM = f"bimrails-gaeb {gaeb.version()}"

FIELDS = {"UP", "IT", "ITMarkup", "Markup", "Total"}
PAIRS = [("3.1", "91", "92"), ("3.2", "71", "72"), ("3.3", "52", "53")]


def positions(doc):
    return {
        (*category(e), e.get("RNoPart"), e.get("RNoIndex")): e
        for e in doc.findall(".//{*}Itemlist/*")
        if name(e) in {"Item", "MarkupItem"}
    }


def labels(item):
    return {
        t.attrib["MarkLbl"]: "".join(t.find("{*}ComplBody").itertext()).strip()
        for t in item.findall(".//{*}TextComplement[@Kind='Bidder']")
    }


def amounts(doc):
    totals = doc.find(".//{*}BoQInfo/{*}Totals")
    for n in doc.iter("*"):
        if name(n) in FIELDS or (
            n.getparent() is totals and name(n) in {"VAT", "VATAmount", "TotalGross"}
        ):
            yield name(n), Decimal(n.text)


def vat(rows):
    return next((Decimal(r[2]) for r in rows if r[:2] == ("amount", "VAT")), None)


def printed_terms(doc):
    # BVBS §1.22, offer 51 pp. 2–9. No discount on positions, groups or the bill.
    prices = (
        "5000 500 600 5 6 0.01 11 12 50 60 470 475 77 78 79 1 "
        "1 2 1.11 100 200 300 4 5500 43.97 55 66"
    )
    assert [Decimal(n.text) for n in doc.iter("{*}UP")] == list(
        map(Decimal, prices.split())
    )
    assert not list(doc.iter("{*}DiscountPcnt", "{*}DiscountAmt", "{*}TotAfterDisc"))
    entry = positions(doc)["002", "002", "0020", None]
    assert labels(entry) == {"60": "55", "61": "55"}


def inputs(source, reply):
    if source.findtext("{*}GAEBInfo/{*}Version") == "3.3":
        printed_terms(reply)
    request, published = positions(source), positions(reply)
    assert request.keys() == published.keys() and len(request) == 28
    address = [reply.findtext(".//{*}CTR/{*}Address/{*}" + k, "") for k in ADDRESS]
    yield "bidder", *address
    for oz, item in request.items():
        ref = published[oz]
        field = "UP" if name(item) == "Item" else "Markup"
        yield field, item.attrib["ID"], ref.findtext("{*}" + field)
        # The June 2021 X84 also answers 62/63, no longer asked in April 2024.
        for label in labels(item):
            yield "text", item.attrib["ID"], label, labels(ref)[label]
    # BVBS 1.11, offer p.4: only UP. The sample writes a zero contribution.
    alt = published["001", "002", "0050", None]
    assert Decimal(alt.findtext("{*}IT")) == 0
    alt.remove(alt.find("{*}IT"))
    for key, value in amounts(reply):
        yield "amount", key, str(value)


def prepare(source, reply):
    raw = source.read_bytes()
    invitation = xml(raw)
    rows = list(inputs(invitation, xml(reply.read_bytes())))
    doc = gaeb.Document(raw)
    options = {
        "bidder": gaeb.Bidder(*rows[0][1:]),
        "vat": vat(rows),
        "prices": {r[1]: Decimal(r[2]) for r in rows if r[0] == "UP"},
        "markups": {r[1]: Decimal(r[2]) for r in rows if r[0] == "Markup"},
    }
    texts = {(r[1], r[2]): r[3] for r in rows if r[0] == "text"}
    assert len(texts) == (2 if doc.version == "3.3" else 4)
    pending = doc.prepare_bid(DATE, PROGRAM, **options)
    assert [e.code for e in pending.open] == ["phase.complement"] * len(texts)
    missing = doc.check_bid(pending.document)
    assert [e.code for e in missing] == ["bid.complement-missing"] * len(texts)
    done = doc.prepare_bid(DATE, PROGRAM, **options, complements=texts)
    assert not done.open and not doc.check_bid(done.document)
    assert doc.to_bytes() == raw
    verify(invitation, xml(done.document.to_bytes()), rows, texts)
    return [("open", pending.document), ("full", done.document)], rows


def mask(tree):
    return [[(name(c), c.text) for c in n] for n in tree.iter("{*}BoQBkdn")]


def construction(result):
    printed_terms(result)
    info = result.find("{*}GAEBInfo")
    assert info.findtext("{*}VersDate") == "2021-05"
    # BVBS 51, p. 1, and X84 archive 53.
    totals = result.find(".//{*}BoQInfo/{*}Totals")
    assert [
        totals.findtext("{*}" + field)
        for field in ("Total", "VAT", "VATAmount", "TotalGross")
    ] == ["2000000.00", "19", "380000.00", "2380000.00"]
    entries = positions(result)
    for end, price in (("0010", 1), ("0020", 2)):
        assert Decimal(entries["002", "001", end, None].findtext("{*}UP")) == price
    markup = entries["002", "001", "0030", None]
    assert Decimal(markup.findtext("{*}Markup")) == 10
    assert Decimal(markup.findtext("{*}IT")) == 85000
    assert entries["001", "002", "0050", None].find("{*}IT") is None


def verify(source, result, rows, texts):
    version = source.findtext("{*}GAEBInfo/{*}Version")
    assert result.findtext("{*}GAEBInfo/{*}Version") == version
    if version == "3.3":
        construction(result)
    assert mask(result) == mask(source)
    assert result.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    assert result.findtext("{*}Award/{*}AwardInfo/{*}Cur") == "EUR"
    assert list(amounts(result)) == [
        (r[1], Decimal(r[2])) for r in rows if r[0] == "amount"
    ]
    nodes = ".//*[@RNoPart]"
    assert [n.attrib for n in source.findall(nodes)] == [
        n.attrib for n in result.findall(nodes)
    ]
    assert {
        (n.attrib["ID"], k): v
        for n in positions(result).values()
        for k, v in labels(n).items()
    } == texts
    assert len(result.findall(".//{*}TextComplement")) == len(texts)


def run(root, rows, verdicts):
    out = root / "bvbs-offer"
    out.mkdir(exist_ok=True)
    files = {p.parent.name: p for _, p, *_, kind, _ in rows if kind == "foreign"}
    catalog = list(entries(root / "files"))
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for version, a, b in PAIRS:
            source, reply = files[a], files[b]
            x, y = (entry(catalog, a, version, phase)[0] for phase in ("83", "84"))
            print(x, source, version, "83", "Award", "bvbs", sep="\t", file=probe)
            print(y, reply, version, "84", "Award", "bvbs", sep="\t", file=probe)
            results, expected = prepare(source, reply)
            with (out / f"{a}.tsv").open("w", encoding="utf-8") as stream:
                for row in expected:
                    print(*row, sep="\t", file=stream)
            for suffix, doc in results:
                path = out / f"{a}-{suffix}.X84"
                path.write_bytes(doc.to_bytes())
                print(y, path, version, "84", "Award", "bvbs", sep="\t", file=probe)
            print(a, source, reply, version, y, sep="\t", file=cases)
            if version == "3.3":
                bad = out / "52-rate.X84"
                bad.write_bytes(
                    reply.read_bytes().replace(b"<VAT>19</VAT>", b"<VAT>19.001</VAT>")
                )
                print(y, bad, version, "84", "Award", "bvbs", sep="\t", file=probe)
    answers = verdicts(root, manifest)
    assert answers[:-1] == ["valid"] * 12 and answers[-1].startswith("invalid"), answers


def check_rate(req, schema, out):
    if req.version == "3.3":
        bad = gaeb.Document((out / "52-rate.X84").read_bytes())
        assert schema.validate(bad)
    try:
        req.prepare_bid(DATE, PROGRAM, vat=Decimal("19.001"))
    except ValueError as exc:
        assert "phase.vat" in str(exc)
    else:
        raise AssertionError("accepted VAT outside tgDecimal_5_2")
    if req.version == "3.2":
        try:
            req.prepare_alternative(
                DATE, PROGRAM, vat=Decimal(19), reference_name="Base"
            )
        except ValueError as exc:
            assert "phase.input" in str(exc)
        else:
            raise AssertionError("accepted VAT without a bill total")


def check(root):
    out = root / "bvbs-offer"
    cases = (out / "cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 3
    for row in cases:
        a, source, reply, version, xsd = row.split("\t")
        source, reply = Path(source), Path(reply)
        results, _ = prepare(source, reply)
        schema = gaeb.Schema(Path(xsd))
        for suffix, doc in results:
            assert (doc.version, doc.phase) == (version, "84")
            assert doc.to_bytes() == (out / f"{a}-{suffix}.X84").read_bytes()
            assert not schema.validate(doc)
        other = reply if a == "91" else root / "ava" / f"{a}-0.X84"
        req = gaeb.Document(source.read_bytes())
        check_rate(req, schema, out)
        offers = req.compare_bids(
            [dict(results)["full"], gaeb.Document(other.read_bytes())]
        )
        check_table(offers, root / "ava" / f"{a}-0.tsv", 0)
    print("3 BVBS offers checked against published X84 and gaebboss-core")
