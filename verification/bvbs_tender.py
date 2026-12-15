"""BVBS AVA 3.3 §§3.3–3.4, 5.1–5.13, contract exports and reimport."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from bvbs_ava import SECTIONS, expected, printed_prices, samples
from foreign import entry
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


def check_table(source, reference, request, bid):
    assert not request.check_bid(bid)
    table = request.compare_bids([bid])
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


def check(root):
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
        verify(xml(raw), xml(invitation), xml(offer), ref)
        check_table(xml(raw), ref, gaeb.Document(invitation), gaeb.Document(offer))
    print("4 BVBS X86 tender pairs and 296 reimported bid values checked")
