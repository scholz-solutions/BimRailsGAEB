"""BVBS AVA 3.3 §§3.3–3.4, 5.1–5.13, contract exports and reimport."""

from collections import Counter
from decimal import Decimal
from functools import cache
from pathlib import Path

import bid_tax
import bimrails_gaeb as gaeb
from award_pairs import locations
from bvbs_ava import SECTIONS, expected, printed_prices, samples, section_surcharge
from bvbs_import import printed_notes
from foreign import entry
from lxml import etree as ET
from profiles import entries
from renumber import oz
from tender import DATE, KEY, PRICES, name, xml


def positions(doc):
    return {oz(n): n for n in doc.iter("{*}Item", "{*}MarkupItem")}


def answers(doc):
    return [
        (n.get("MarkLbl"), "".join(n.find("{*}ComplBody").itertext()).strip())
        for n in doc.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder"
    ]


def prices(node):
    return [(name(c), Decimal(c.text)) for c in node if name(c) in PRICES - {"IT"}]


def published(root, version):
    archive = {"3.1": "87", "3.2": "67"}.get(version, "48")
    return xml(next((root / "files" / archive).glob("*.[Xx]84")).read_bytes())


def rows(source, reference):
    # The published X84 has a different contractor and IDs. Match its prices by OZ.
    quoted = positions(reference)
    assert len(quoted) == 74
    amounts = dict(expected(source, False))
    for key, n in positions(source).items():
        price = "UP" if name(n) == "Item" else "Markup"
        yield key, quoted[key].findtext("{*}" + price), amounts.get(n.get("ID"))


def summaries(bid):
    assert bid.findtext(".//{*}BoQInfo/{*}Totals/{*}Total") == "1421003968.15"
    actual = {}
    for n in bid.iter("{*}BoQCtgy"):
        totals = n.find("{*}Totals")
        actual[oz(n)] = next(
            totals.findtext("{*}" + tag)
            for tag in ("TotalLSUM", "TotAfterDisc", "Total")
            if totals.find("{*}" + tag) is not None
        )
    assert actual == SECTIONS | {"1.10.40": "0.00"}


def verify(source, request, response, reference):
    old, asked, bid = map(positions, (source, request, response))
    assert list(old) == list(asked) == list(bid) and len(old) == 74
    assert not any(
        name(n) in PRICES | {"CTR", "Accepted", "ContrNo", "ContrDate"}
        for n in request.iter()
    )
    assert answers(request) == [(key, "") for key, _ in answers(source)]
    assert answers(response) == answers(source)
    assert response.findtext(".//{*}CTR/{*}Address/{*}Name1") == source.findtext(
        ".//{*}CTR/{*}Address/{*}Name1"
    )
    assert response.find(".//{*}AddText") is None
    printed_prices(response)
    summaries(response)
    for key, n in old.items():
        field = "{*}Qty"
        fixed, free = asked[key], bid[key]
        if n.find("{*}QtyTBD") is not None:
            fixed, free = free, fixed
        assert fixed.findtext(field) == n.findtext(field) and free.find(field) is None
    for key, n in positions(reference).items():
        assert prices(bid[key]) == prices(n)


def pair(raw, version):
    d = gaeb.Document(raw)
    program = f"bimrails-gaeb {gaeb.version()}"
    if version != "3.1":
        pending = d.export_tender(DATE, program)
        assert all(
            [issue.code for issue in out.open] == ["phase.key"] for out in pending
        )
    outputs = d.export_tender(DATE, program, boq_id=None if version == "3.1" else KEY)
    assert all(not out.open for out in outputs) and d.to_bytes() == raw
    return tuple(out.document for out in outputs)


def sections(source, totals):
    bill = source.find(".//{*}BoQ")
    yield bill.attrib["ID"], totals[""]
    for group in bill.iter("{*}BoQCtgy"):
        if oz(group) in totals:
            yield group.attrib["ID"], totals[oz(group)]


def controls(reply):
    bid = xml(reply)
    bid.find(".//{*}BoQ").set("ID", "CBADAAAA")
    for n in bid.iter(
        "{*}IT", "{*}Total", "{*}TotAfterDisc", "{*}ITMarkup", "{*}TotalGross"
    ):
        n.text = "0.00"
    yield "stale", ET.tostring(bid, encoding="utf-8")
    first = bid.find(".//{*}Item")
    first.remove(first.find("{*}UP"))
    first.remove(first.find("{*}IT"))
    yield "incomplete", ET.tostring(bid, encoding="utf-8")
    bid.find(".//{*}NamePrj").text = "Other"
    yield "mismatch", ET.tostring(bid, encoding="utf-8")


def sum_cases(out, catalog, files):
    xsd, _ = entry(catalog, "72", "3.2", "84")
    source = next((files / "71").glob("*.[Xx]83"))
    bid = xml(next((files / "72").glob("*.[Xx]84")).read_bytes())
    for node, value in zip(bid.iter("{*}Total"), ("2000000.00", "6100.00")):
        assert node.text == value
        node.text = str(Decimal(value) + Decimal("0.01"))
        yield xsd, source, "3.2", bid, [node]
        node.text = value
    for row in (out / "probe.tsv").read_text(encoding="utf-8").splitlines()[1::2]:
        xsd, path, version, *_ = row.split("\t")
        source = Path(path).with_suffix(".X83")
        bid = xml(Path(path).read_bytes())
        fields = adjusted(bid, version)
        if version != "3.1":
            yield xsd, source, version, bid, []
        for field in fields:
            field.text = str(Decimal(field.text) + Decimal("0.01"))
        yield xsd, source, version, bid, fields


def adjusted(bid, version):
    # BVBS 46 p. 43 and tgTotals: Total precedes adjustments, TotalNet follows them.
    fields = []
    for group in bid.iter("{*}BoQCtgy"):
        totals = group.find("{*}Totals")
        net = totals.find("{*}TotAfterDisc")
        if net is not None:
            assert net.text == SECTIONS[oz(group)]
            fields.append(net)
        else:
            net = totals.find("{*}TotalLSUM")
            if net is None:
                continue
            base = totals.find("{*}Total")
            assert base.text == "23705.51"
            fields.append(base)
        if version != "3.1":
            node = ET.SubElement(totals, f"{{{ET.QName(net).namespace}}}TotalNet")
            node.text = SECTIONS[oz(group)]
            fields.append(node)
    assert len(fields) == (5 if version == "3.1" else 10)
    return fields


def sum_probes(root, catalog, verdicts):
    out = root / "bvbs-tender"
    probe = out / "sums.tsv"
    with probe.open("w", encoding="utf-8") as stream:
        cases = sum_cases(out, catalog, root / "files")
        for i, (xsd, source, version, bid, fields) in enumerate(cases):
            target = out / f"sum-{i}.X84"
            raw = ET.tostring(bid, encoding="utf-8")
            target.write_bytes(raw)
            points = locations(raw, bid)
            sites = ",".join(f"bid.total@{points[f]}" for f in fields) or "-"
            print(xsd, target, version, "84", source, sites, sep="\t", file=stream)
        taxes = bid_tax.probes(out, root / "files", catalog)
        for i, (xsd, version, source, raw, sites) in enumerate(taxes):
            target = source if sites == "request" else out / f"tax-{i}.X84"
            target.write_bytes(raw)
            print(
                xsd,
                target,
                version,
                target.suffix[-2:],
                source,
                sites,
                sep="\t",
                file=stream,
            )
    answers_ = verdicts(root, probe)
    assert answers_ == ["valid"] * 78, answers_


def check_sums(root):
    schema = cache(gaeb.Schema)
    rows = (root / "bvbs-tender/sums.tsv").read_text(encoding="utf-8").splitlines()
    assert len(rows) == 78
    for line in rows:
        xsd, path, version, phase, source, expected_ = line.split("\t")
        bid = gaeb.Document(Path(path).read_bytes())
        assert (bid.version, bid.phase) == (version, phase)
        assert not schema(Path(xsd)).validate(bid)
        if phase == "83":
            assert expected_ == "request" and not bid.check_rules()
            continue
        request = gaeb.Document(Path(source).read_bytes())
        issues = request.check_bid(bid)
        assert all("§" in d.message for d in issues)
        sites = [] if expected_ == "-" else expected_.split(",")
        assert sorted(f"{d.code}@{d.line}:{d.column}" for d in issues) == sorted(
            sites
        ), path


def totals_cases(root, verdicts):
    out = root / "bvbs-tender"
    probe = out / "totals.tsv"
    offers = root / "bvbs-offer"
    with probe.open("w", encoding="utf-8") as stream:
        for line in (offers / "cases.tsv").read_text(encoding="utf-8").splitlines():
            key, source, _, version, xsd = line.split("\t")
            table = (root / "ava" / f"{key}-0.tsv").read_text(encoding="utf-8")
            totals = dict(
                row.split("\t")[1:]
                for row in table.splitlines()
                if row.startswith("sum\t")
            )
            reference = out / f"{key}-net.tsv"
            save(reference, Path(source), totals)
            print(
                xsd,
                offers / f"{key}-full.X84",
                version,
                "84",
                source,
                reference,
                sep="\t",
                file=stream,
            )
        rows = (out / "probe.tsv").read_text(encoding="utf-8").splitlines()
        for row in rows[1::2]:
            xsd, path, version, *_ = row.split("\t")
            source = Path(path).with_suffix(".X83")
            reference = out / f"{version}-net.tsv"
            save(reference, source, {"": "1421003968.15", **SECTIONS})
            print(xsd, path, version, "84", source, reference, sep="\t", file=stream)
            for mode, data in controls(Path(path).read_bytes()):
                target = out / f"{version}-{mode}.X84"
                target.write_bytes(data)
                print(
                    xsd, target, version, "84", source, reference, sep="\t", file=stream
                )
    answers_ = verdicts(root, probe)
    assert answers_ == ["valid"] * 19, answers_


def save(path, source, totals):
    rows = list(sections(xml(source.read_bytes()), totals))
    assert len(rows) == len(totals)
    with path.open("w", encoding="utf-8") as out:
        for key, value in rows:
            print(key, value, sep="\t", file=out)


def check_declared(request, bid, path):
    codes = Counter(d.code for d in request.check_bid(bid))
    # BVBS 46 pp. 29–31, 43 and archives 48/49: six surcharge bases
    # and 63 nonzero contributions. The incomplete case drops the first.
    expected = Counter()
    if path.endswith(("-stale.X84", "-incomplete.X84", "-mismatch.X84")):
        expected["bid.amount"] = 63 if path.endswith("-stale.X84") else 62
        expected["bid.basis"] = 6
        # 22 sums and four after discounts. Four ancestors and two discounts
        # are indeterminate without the first position.
        expected["bid.total"] = 26 if path.endswith("-stale.X84") else 20
        if path.endswith("-stale.X84"):
            expected["bid.gross"] = 1
    # GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4 require an explicit non-offer.
    if bid.version != "3.1" and path.endswith(("-incomplete.X84", "-mismatch.X84")):
        expected["bid.offer-missing"] = 1
    if path.endswith("-mismatch.X84"):
        expected["bid.project"] = 1
    assert codes == expected, (path, codes)


def check_totals(root):
    cases = (root / "bvbs-tender/totals.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 19
    for line in cases:
        xsd, path, _, _, source, reference = line.split("\t")
        bid = gaeb.Document(Path(path).read_bytes())
        assert not gaeb.Schema(Path(xsd)).validate(bid)
        request = gaeb.Document(Path(source).read_bytes())
        check_declared(request, bid, path)
        if path.endswith("-mismatch.X84"):
            try:
                request.bid_totals(bid)
            except ValueError:
                continue
            raise AssertionError("unrelated bid")
        actual = request.bid_totals(bid)
        expected_ = Path(reference).read_text(encoding="utf-8").splitlines()
        missing = 4 if path.endswith("-incomplete.X84") else 0
        for i, (result, record) in enumerate(zip(actual, expected_, strict=True)):
            key, value = record.split("\t")
            assert result == (key, None if i < missing else Decimal(value)), (
                path,
                key,
                result,
            )
            assert result[1] is None or isinstance(result[1], Decimal)


def run(root, cases, verdicts):
    out = root / "bvbs-tender"
    out.mkdir(exist_ok=True)
    catalog = list(entries(root / "files"))
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as probe:
        for _, source, version in samples(root, cases):
            raw = source.read_bytes()
            docs = pair(raw, version)
            for phase, d in zip(("83", "84"), docs, strict=True):
                xsd, _ = entry(catalog, source.parent.name, version, phase)
                target = out / f"{version}.X{phase}"
                target.write_bytes(d.to_bytes())
                print(
                    xsd, target, version, phase, source, "export", sep="\t", file=probe
                )
            with (out / f"{version}.tsv").open("w", encoding="utf-8") as stream:
                for key, up, total in rows(xml(raw), published(root, version)):
                    print(
                        key,
                        up,
                        total if total is not None else "-",
                        sep="\t",
                        file=stream,
                    )
    answers_ = verdicts(root, manifest)
    assert answers_ == ["valid"] * 8, answers_
    totals_cases(root, verdicts)
    sum_probes(root, catalog, verdicts)


def check_table(source, reference, request, bid):
    assert not request.check_bid(bid)
    table = request.compare_bids([bid])
    subtotal = gaeb.bid_subtotal(table, 0, ["1", "10", "20"])
    section_surcharge(dict(request.bid_totals(bid)), subtotal)
    items = positions(xml(bid.to_bytes()))
    for row, (key, rate, amount) in zip(table, rows(source, reference), strict=True):
        assert (
            ".".join([*row.categories, row.item] + ([row.index] if row.index else []))
            == key
        )
        (cell,) = row.offers
        assert (
            cell.unit_price if cell.unit_price is not None else cell.markup_percent
        ) == Decimal(rate)
        assert cell.contribution == (amount if amount is not None else Decimal(0))
        assert items[key].findtext("{*}IT") == (
            str(amount) if amount is not None else None
        )


def notes(tree):
    return [
        ET.tostring(n, method="c14n", exclusive=True).replace(b"/DA81/", b"/DA83/", 1)
        for n in tree.iter("{*}AddText")
    ]


def check(root):
    check_totals(root)
    check_sums(root)
    lines = (root / "bvbs-tender/probe.tsv").read_text(encoding="utf-8").splitlines()
    assert len(lines) == 8
    for i in range(0, len(lines), 2):
        paths = [line.split("\t") for line in lines[i : i + 2]]
        _, _, version, _, source, _ = paths[0]
        raw = Path(source).read_bytes()
        docs = pair(raw, version)
        for (xsd, path, v, phase, *_), doc in zip(paths, docs, strict=True):
            assert (doc.version, doc.phase) == (v, phase)
            assert not doc.diagnostics and not doc.check_rules()
            assert not gaeb.Schema(Path(xsd)).validate(doc)
            assert doc.to_bytes() == Path(path).read_bytes()
        invitation, offer = (Path(p[1]).read_bytes() for p in paths)
        ref = published(root, version)
        if version == "3.3":
            printed_notes(xml(invitation), root)
            original = next((root / "files/47").glob("*.[Xx]81"))
            assert notes(xml(invitation)) == notes(xml(original.read_bytes()))
            assert not list(ref.iter("{*}AddText", "{*}image"))
            assert not list(xml(offer).iter("{*}AddText", "{*}image"))
        verify(xml(raw), xml(invitation), xml(offer), ref)
        check_table(xml(raw), ref, gaeb.Document(invitation), gaeb.Document(offer))
    print("4 BVBS X86 tender pairs and 296 reimported bid values checked")
