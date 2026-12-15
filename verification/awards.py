"""GAEB 3.1 §4.3, 3.2–3.4 §3.3, X86 tgItem, tgAwardInfo and tgAccepted."""

from collections import Counter
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from bids import category
from bvbs_offer import labels, positions
from components import TOTAL
from foreign import entry
from mapping_keys import reject_keys
from preparation import ADDRESS
from profiles import entries
from tender import DATE, PROGRAM, xml

NUMBER = "BR-2026"
CLIENT = ("Auftraggeber", "Mauerweg 1", "12345", "Berlin")


def rows(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        yield line.split("\t")


def inputs(root):
    catalog = list(entries(root / "files"))
    for source, _, path, version, *_ in rows(root / "preparation/cases.tsv"):
        sample = "42" if Path(source).parent.name == "39" else None
        schema = entry(catalog, sample, version, "86")[0]
        p = Path(path)
        yield p.stem, p, root / f"preparation/{p.stem}-1.X84", schema
        if p.stem == "sortsys":
            yield "native", p, p.with_suffix(".x84"), schema
    for key, path, _, version, _ in rows(root / "bvbs-offer/cases.tsv"):
        schema = entry(catalog, key, version, "86")[0]
        yield f"bvbs{key}-0", Path(path), root / f"bvbs-offer/{key}-full.X84", schema
        if key == "52":
            yield "bvbs52-alt", Path(path), root / "bvbs-offer/52-full.X84", schema
        if key != "91":
            yield f"bvbs{key}-1", Path(path), root / f"ava/{key}-1.X84", schema
    for source, _, path, control, version, *_ in rows(root / "components/cases.tsv"):
        sample = "42" if Path(source).parent.name == "39" else None
        schema = entry(catalog, sample, version, "86")[0]
        yield f"gaeb-{Path(path).stem}", Path(path), Path(control), schema


def totals(tree):
    amounts = {"": Decimal(tree.findtext(".//{*}BoQInfo/{*}Totals/{*}Total"))}
    for group in tree.findall(".//{*}BoQCtgy"):
        key = ".".join([*category(group), group.get("RNoPart")])
        amounts[key] = Decimal(group.findtext("{*}Totals/{*}Total"))
    return amounts


def bvbs_prices(ava, key):
    items, sums = {}, {}
    for tag, scope, *values in rows(ava / f"{key[4:].replace('alt', '0')}.tsv"):
        if tag == "item":
            part, index, amount = values
            items[(*scope.split("."), part, index or None)] = Decimal(amount)
        else:
            sums[scope] = Decimal(values[0])
    # BVBS 1.11, only the unit price for the unselected execution.
    base = ("001", "002", "0040", None)
    alternative = ("001", "002", "0050", None)
    assert items[alternative] == 0
    items[alternative] = None
    if key == "bvbs52-alt":
        # DuckDB DECIMAL: replace 1245 × 11 by 1245 × 12 and decline 1 × 500.
        items[alternative] = Decimal("14940.00")
        items[base] = items["001", "001", "0010", "1"] = None
        sums.update(
            {
                "001.001": Decimal("5600.00"),
                "001.002": Decimal("183846.78"),
                "001": Decimal("1055479.03"),
                "": Decimal("2000745.00"),
            }
        )
    return items, sums


def reference(root, key, source):
    ava = root / "ava"
    if key.startswith("bvbs"):
        return bvbs_prices(ava, key)
    sample = "42-001.tsv" if key.startswith("gaeb-") else "sortsys.tsv"
    by_id = dict(rows(ava / sample))
    items = {
        oz: Decimal(by_id[item.get("ID")]) for oz, item in positions(source).items()
    }
    if sample == "sortsys.tsv":
        sums = totals(xml((root / "files/sortsys/sortsys.x86").read_bytes()))
        if key == "22":
            sums["1"] = sums.pop("01")
        assert sums[""] == Decimal(dict(rows(ava / "net.tsv"))[sample])
    else:
        published = xml((root / "files/42/Musterdatei_3.1_2008-001.X86").read_bytes())
        groups = totals(published)
        sums = dict.fromkeys(("", "1", "1.10"), Decimal(TOTAL))
        for scope in ("1.10.25", "1.10.30"):
            sums[scope] = groups[scope]
        for oz, line in positions(published).items():
            if oz in items:
                assert Decimal(line.findtext("{*}IT")) == items[oz]
    return items, sums


def decisions(source, key):
    groups = {g.text: "0" for g in source.findall(".//{*}ALNGroupNo")}
    provisional = {
        item.get("ID"): item.findtext("{*}Provis") == "WithTotal"
        for item in positions(source).values()
        if item.find("{*}Provis") is not None
    }
    options = {
        "contract_number": NUMBER,
        "contract_date": DATE,
        "alternatives": groups,
        "provisional": provisional,
    }
    if key == "bvbs52-alt":
        options["alternatives"]["1"] = "1"
        options["provisional"]["ID14EF2078"] = False
    if source.find(".//{*}OWN/{*}Address") is None:
        options["owner"] = gaeb.Bidder(*CLIENT)
    return options


def derive(request, offer, options):
    assert not request.check_bid(offer)
    pending = request.award_bid(offer, DATE, PROGRAM)
    expected = Counter(
        {
            "phase.contract": 2,
            "phase.owner": int("owner" in options),
            "phase.alternative": len(options["alternatives"]),
            "phase.provisional": len(options["provisional"]),
        }
    )
    if request.version != "3.1" and options["provisional"]:
        # tgBoQCtgy/Totals and tgMarkupItem/ITMarkup become mandatory from 3.2.
        source = xml(request.to_bytes())
        expected["phase.required"] = (
            len(source.findall(".//{*}BoQCtgy"))
            + len(source.findall(".//{*}MarkupItem"))
            + int("owner" in options)
        )
    assert Counter(e.code for e in pending.open) == expected, pending.open
    assert all(e.line and e.column for e in pending.open)
    draft = xml(pending.document.to_bytes())
    for field in ("ContrNo", "ContrDate", "ProvisAccpt", "Accepted"):
        assert draft.find(".//{*}" + field) is None, field
    done = request.award_bid(offer, DATE, PROGRAM, **options)
    assert not done.open, done.open
    again = request.award_bid(offer, DATE, PROGRAM, **options)
    assert done.document.to_bytes() == again.document.to_bytes()
    return pending.document, done.document


def address(tree, party):
    return tuple(
        tree.findtext(f".//{{*}}{party}/{{*}}Address/{{*}}{field}") for field in ADDRESS
    )


def verify_item(source, quote, order, value):
    assert order.get("ID") == source.get("ID")
    assert order.findtext("{*}QU") == source.findtext("{*}QU")
    quantity = quote if source.find("{*}QtyTBD") is not None else source
    assert order.findtext("{*}Qty") == quantity.findtext("{*}Qty")
    assert labels(order) == labels(quote)
    for field in ("UP", "Markup", "ITMarkup", *(f"UPComp{i}" for i in range(1, 7))):
        assert order.findtext("{*}" + field) == quote.findtext("{*}" + field), field
    if source.find("{*}Provis") is not None:
        assert order.findtext("{*}ProvisAccpt") == ("No" if value is None else "Yes")
    serial = source.findtext("{*}ALNSerNo")
    status = {("0", False): "BasReject", ("1", True): "AltAccept"}
    assert order.findtext("{*}Accepted") == status.get((serial, value is not None))
    if value is None:
        assert order.find("{*}IT") is None
    else:
        assert Decimal(order.findtext("{*}IT")) == value


def verify(source, bid, result, options, amounts):
    info = result.find("{*}Award/{*}AwardInfo")
    assert info.findtext("{*}ContrNo") == NUMBER
    assert info.findtext("{*}ContrDate") == DATE
    assert info.find("{*}BoQID") is None
    assert result.findtext("{*}GAEBInfo/{*}Date") == DATE
    assert result.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    assert address(result, "CTR") == address(bid, "CTR")
    assert address(result, "OWN") == (
        CLIENT if "owner" in options else address(source, "OWN")
    )
    items, sums = amounts
    baseline, priced, ordered = map(positions, (source, bid, result))
    assert baseline.keys() == priced.keys() == ordered.keys() == items.keys()
    for oz, item in baseline.items():
        verify_item(item, priced[oz], ordered[oz], items[oz])
    assert totals(result) == sums


def rejections(request, offer, options, original):
    def award(**changes):
        return request.award_bid(offer, DATE, PROGRAM, **(options | changes))

    reject_keys(lambda x: award(alternatives=x), "1", "0", "1")
    reject_keys(lambda x: award(provisional=x), "ID14EF2078", True, False)
    # BVBS 2021 also answers labels 62 and 63, absent from the April 2024 X83.
    for selected, changes, code in (
        (gaeb.Document(original.read_bytes()), {}, "bid.complement"),
        (offer, {"alternatives": {"1": "9"}}, "phase.alternative"),
        (offer, {"provisional": {"unknown": False}}, "phase.provisional"),
        (offer, {"contract_date": "2025-02-29"}, "phase.contract"),
    ):
        try:
            request.award_bid(selected, DATE, PROGRAM, **(options | changes))
        except ValueError as exc:
            assert code in str(exc), exc
        else:
            raise AssertionError(code)


def exercise(root, key, source, bid):
    raw, quoted = source.read_bytes(), bid.read_bytes()
    request, offer = gaeb.Document(raw), gaeb.Document(quoted)
    invitation, accepted = xml(raw), xml(quoted)
    options = decisions(invitation, key)
    amounts = reference(root, key, invitation)
    if key == "bvbs52-0":
        original = next(
            row[2] for row in rows(root / "bvbs-offer/cases.tsv") if row[0] == "52"
        )
        rejections(request, offer, options, Path(original))
    draft, done = derive(request, offer, options)
    assert request.to_bytes() == raw and offer.to_bytes() == quoted
    assert (done.version, done.phase) == (request.version, "86")
    verify(invitation, accepted, xml(done.to_bytes()), options, amounts)
    return (draft, done), options, amounts


def write_reference(path, options, items, sums):
    with path.open("w", encoding="utf-8") as out:
        for kind in ("alternatives", "provisional"):
            for name, value in options[kind].items():
                print(kind, name, str(value).lower(), sep="\t", file=out)
        for tag, values in (("IT", items), ("Total", sums)):
            for value in values.values():
                if value is not None:
                    print(tag, value, sep="\t", file=out)


def run(root, verdicts):
    folder = root / "awards"
    folder.mkdir(exist_ok=True)
    manifest = folder / "probe.tsv"
    cases = []
    with manifest.open("w", encoding="utf-8") as probe:
        for key, source, bid, schema in inputs(root):
            docs, options, (items, sums) = exercise(root, key, source, bid)
            cases.append((key, source, bid, schema, "owner" in options))
            write_reference(folder / f"{key}.tsv", options, items, sums)
            for i, doc in enumerate(docs):
                path = folder / f"{key}-{i}.X86"
                path.write_bytes(doc.to_bytes())
                print(
                    schema,
                    path,
                    doc.version,
                    "86",
                    "Award",
                    "contract",
                    sep="\t",
                    file=probe,
                )
    assert len(cases) == 20
    results = verdicts(root, manifest)
    assert len(results) == 2 * len(cases)
    with (folder / "cases.tsv").open("w", encoding="utf-8") as stream:
        for i, case in enumerate(cases):
            partial, full = results[2 * i : 2 * i + 2]
            assert full == "valid", (case, full)
            print(*case, partial == "valid", sep="\t", file=stream)


def check(root):
    folder = root / "awards"
    cases = list(rows(folder / "cases.tsv"))
    assert len(cases) == 20
    for key, source, bid, xsd, owner, valid in cases:
        results, data, _ = exercise(root, key, Path(source), Path(bid))
        assert ("owner" in data) == (owner == "True")
        schema = gaeb.Schema(Path(xsd))
        for i, result in enumerate(results):
            assert result.to_bytes() == (folder / f"{key}-{i}.X86").read_bytes()
            assert (not schema.validate(result)) == (i == 1 or valid == "True")
