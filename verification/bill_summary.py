"""GAEB 3.2 §8.4.3, 3.3/3.4 §§8.1.3.2, 8.2.2.2 and tgInvoice."""

from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml


def fixtures(case, phase, out):
    source = xml((case / "source.X86").read_bytes())
    award = source.find("{*}Award")
    award.remove(award.find("{*}BoQ"))
    (out / "bare.X86").write_bytes(ET.tostring(source, encoding="utf-8"))

    # The split case supplies a gaebboss-core subtotal below the contract value.
    partial = case.with_name(case.name.replace("-original", "-split"))
    target = xml((partial / "details.xml").read_bytes())
    invoice = target.find("{*}Invoice")
    if phase == "89":
        invoice.find("{*}InvoiceHeader/{*}InvoiceType").text = "deduction"
    (out / "details.xml").write_bytes(ET.tostring(target, encoding="utf-8"))

    info = target.find("{*}GAEBInfo")
    info.find("{*}Date").text = DATE
    info.find("{*}ProgSystem").text = PROGRAM
    info.remove(info.find("{*}ProgName"))
    ns = ET.QName(target).namespace
    for i, tag in enumerate(("OWN", "CTR"), 1):
        party = award.find("{*}" + tag)
        for node in party.iter():
            node.tag = f"{{{ns}}}{name(node)}"
        invoice.insert(i, party)
    raw = ET.tostring(target, encoding="utf-8")
    (out / "ready.xml").write_bytes(raw)
    site = locations(raw, target)[invoice]
    invoice[:] = [n for n in invoice if name(n) in {"DP", "OWN", "CTR", "CnstSite"}]
    (out / "pending.xml").write_bytes(ET.tostring(target, encoding="utf-8"))
    return site


def run(root, verdicts):
    folder = root / "bill_summary"
    folder.mkdir(exist_ok=True)
    manifest = folder / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probes,
        (folder / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, y, v, h, path, *_ in rows(root / "billing/cases.tsv"):
            if not path.endswith("-original"):
                continue
            out = folder / f"{v}-{h}"
            out.mkdir(exist_ok=True)
            site = fixtures(Path(path), h, out)
            print(
                x, out / "bare.X86", v, "86", "Award", "summary", sep="\t", file=probes
            )
            for file in ("details.xml", "ready.xml", "pending.xml"):
                print(y, out / file, v, h, "Invoice", "summary", sep="\t", file=probes)
            print(x, y, path, out, h, site, sep="\t", file=cases)
    answers = verdicts(root, manifest)
    assert [a == "valid" for a in answers] == [True, True, True, False] * 5, answers


def rejected(source, phase, details):
    try:
        source.prepare_invoice_without_items(phase, DATE, PROGRAM, details=details)
    except ValueError as exc:
        assert "phase.input" in str(exc), exc
    else:
        raise AssertionError((source.version, phase))


def derive(source, header, phase, out):
    raw = source.to_bytes()
    args = (phase, DATE, PROGRAM)
    result = source.prepare_invoice_without_items(*args, details=header)
    assert not result.open and not result.document.check_rules()
    assert not source.check_invoice(result.document)
    assert result.document.to_bytes() == (out / "ready.xml").read_bytes()
    draft = source.prepare_invoice_without_items(*args)
    assert draft.document.to_bytes() == (out / "pending.xml").read_bytes()
    required = ["InvoiceCreator"]
    if phase == "89":
        required += ["InvoiceHeader", "InvoiceRecipient", "InvoiceShare", "TotalGross"]
    assert [d.code for d in draft.open] == ["phase.required"] * len(required)
    assert sorted(d.message.rsplit("/", 1)[-1] for d in draft.open) == required
    assert source.to_bytes() == raw
    return result.document


def check(root):
    schema = cache(gaeb.Schema)
    cases = list(rows(root / "bill_summary/cases.tsv"))
    assert len(cases) == 5
    for x, y, path, folder, phase, site in cases:
        out, case = Path(folder), Path(path)
        original = (case / "source.X86").read_bytes()
        source = gaeb.Document(original)
        bare = gaeb.Document((out / "bare.X86").read_bytes())
        details = (out / "details.xml").read_bytes()
        header = gaeb.Document(details)
        assert not schema(Path(x)).validate(bare)
        assert not schema(Path(y)).validate(header)
        ready = derive(bare, header, phase, out)
        assert not schema(Path(y)).validate(ready)
        pending = gaeb.Document((out / "pending.xml").read_bytes())
        assert schema(Path(y)).validate(pending)
        if phase == "89":
            derive(source, header, phase, out)
        else:
            rejected(source, phase, header)
            rejected(source, phase, None)
            issues = source.check_invoice(ready)
            assert [f"{d.code}@{d.line}:{d.column}" for d in issues] == [
                f"invoice.bill@{site}"
            ]
        rejected(bare, phase, gaeb.Document((case / "expected.xml").read_bytes()))
        normal = source.prepare_invoice(phase, DATE, PROGRAM)
        assert sum(d.code == "phase.quantity" for d in normal.open) == 11
        assert normal.document.to_bytes() == (case / "empty.xml").read_bytes()
        assert source.to_bytes() == original and header.to_bytes() == details
