"""GAEB 3.1 §4.3, 3.2–3.4 §§3.3 and 5.1. X81 to X82 against Sortsys."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from preparation import TOTALS, reference
from tender import DATE, PROGRAM, xml


def templates(root, rows, out):
    original = root / "files/sortsys/sortsys.x81"
    targets = {
        x.parent: x
        for x, _, _, phase, _, k, _ in rows
        if phase == "82" and k == "valid"
    }
    for x, p, v, phase, _, kind, valid in rows:
        if phase != "81" or (p != original and kind != "valid"):
            continue
        assert valid
        if p != original:
            doc = xml(original.read_bytes())
            sample = xml(p.read_bytes())
            for key in ("Version", "VersDate"):
                path = "{*}GAEBInfo/{*}" + key
                doc.find(path).text = sample.findtext(path)
            if v == "3.2":
                doc.find(".//{*}BoQCtgy").set("RNoPart", "1")
            p = out / (x.parent.name + ".X81")
            p.write_bytes(
                ET.tostring(doc).replace(
                    ET.QName(doc).namespace.encode(),
                    ET.QName(sample).namespace.encode(),
                    1,
                )
            )
        yield x, p, targets[x.parent], v


def validate(source, data, lines):
    original = xml(source.read_bytes())
    doc = xml(data)
    for name in ("Item", "BoQCtgy"):
        assert [dict(n.attrib) for n in doc.findall(".//{*}" + name)] == [
            dict(n.attrib) for n in original.findall(".//{*}" + name)
        ]
    assert [*lines] == [n.get("ID") for n in doc.findall(".//{*}Item")]
    for item in doc.findall(".//{*}Item"):
        assert (
            tuple(item.findtext("{*}" + k) for k in ("UP", "IT"))
            == lines[item.get("ID")]
        )
    assert doc.findtext("{*}Award/{*}DP") == "82"
    for path in TOTALS:
        assert doc.findtext(path + "/{*}Totals/{*}Total") == "48626.73"


def apply(path, prices):
    raw = path.read_bytes()
    source = gaeb.Document(raw)
    result = source.prepare_estimate(DATE, PROGRAM, prices=prices)
    assert source.to_bytes() == raw and not result.open
    assert (result.document.version, result.document.phase) == (source.version, "82")
    return result.document


def run(root, rows, verdicts):
    out = root / "estimates"
    out.mkdir(exist_ok=True)
    _, lines = reference(root)
    validate(
        root / "files/sortsys/sortsys.x81",
        (root / "files/sortsys/sortsys.x82").read_bytes(),
        lines,
    )
    prices = {key: Decimal(value) for key, (value, _) in lines.items()}
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as tests,
    ):
        for index, (x, p, target, version) in enumerate(templates(root, rows, out)):
            output = apply(p, prices)
            result = out / f"{index}.X82"
            result.write_bytes(output.to_bytes())
            validate(p, output.to_bytes(), lines)
            print(x, p, target, result, sep="\t", file=tests)
            print(x, p, version, "81", "Award", "source", sep="\t", file=probe)
            print(
                target, result, version, "82", "Award", "estimate", sep="\t", file=probe
            )
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 12, [
        (i, v) for i, v in enumerate(answers) if v != "valid"
    ]
    print(
        "6 X81/X82 estimates checked against Sortsys, gaebboss-core and independent XSD verdicts"
    )


def check(root):
    _, lines = reference(root)
    prices = {key: Decimal(value) for key, (value, _) in lines.items()}
    for line in (root / "estimates/cases.tsv").read_text(encoding="utf-8").splitlines():
        x, p, target, expected = map(Path, line.split("\t"))
        out = apply(p, prices)
        assert not gaeb.Schema(target).validate(out)
        assert out.to_bytes() == expected.read_bytes()
        validate(p, out.to_bytes(), lines)
        source = gaeb.Document(p.read_bytes())
        assert not gaeb.Schema(x).validate(source)
        pending = source.derive("82", DATE, PROGRAM)
        assert [d.code for d in pending.open] == ["phase.price"] * len(prices)
        assert not any(
            d.name in {"UP", "IT", "Total"} for d in pending.document.decimals
        )
        try:
            source.prepare_estimate(DATE, PROGRAM, prices={"unknown": Decimal(0)})
        except ValueError:
            pass
        else:
            raise AssertionError("unknown estimate key accepted")
        assert source.to_bytes() == p.read_bytes()
