"""GAEB 3.4 §§11.1.2, 11.3.1–2. Indicator and stage examples on pp. 83–85."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import sustainability_rules
from award_pairs import locations
from foreign import entry
from profiles import entries
from tender import DATE, PROGRAM, xml

ITEM = "position_1_0"
GWP = ITEM, "GWP-total"
AP = ITEM, "AP"
CATALOG = '<CtlgSustainability Key="GWP-total"><IndicatorInfo><Desc>Treibhauspotenzial insgesamt</Desc></IndicatorInfo></CtlgSustainability>'
REQUEST = (
    '<Sustainability><Indicator Key="GWP-total" UoM="Kg CO2e" ConversionFactor="0.2">'
    '<Stage Key="A4"/></Indicator><Indicator Key="AP"><Stage Key="A1-A3"/>'
    "</Indicator></Sustainability>"
)


def supplied(out):
    address, *prices = (out / "data.tsv").read_text(encoding="utf-8").splitlines()
    return {
        "bidder": gaeb.Bidder(*address.split("\t")),
        "prices": {i: Decimal(u) for i, u, _ in (row.split("\t") for row in prices)},
    }


def answers(kind):
    gwp = gaeb.Indicator(
        Decimal("4.765"),
        stages={"A4": Decimal("1.53")},
        source="https://example.org/a?x=1&y=2",
        comment="CO₂ & Transport",
    )
    ap = gaeb.Indicator(
        Decimal("0.000"),
        unit=None if kind == "unit" else "mol H+-Äq.",
        conversion_factor=Decimal(3),
        stages={"A1-A3": Decimal("3.76000000000001")},
    )
    assert gwp.value == Decimal("4.765") and gwp.stages["A4"] == Decimal("1.53")
    assert str(ap.value) == "0.000" and ap.conversion_factor == Decimal(3)
    return {GWP: gwp, AP: ap}


def issue(doc, data, phase, kind):
    options = dict(data, sustainability=answers(kind) if kind != "empty" else {})
    if phase == "84":
        return doc.prepare_bid(DATE, PROGRAM, **options)
    statuses = {ITEM: "Modified"} if kind == "modified" else {}
    return doc.prepare_alternative(
        DATE, PROGRAM, **options, permitted=True, statuses=statuses
    )


def verify(raw, phase, kind):
    tree = xml(raw)
    assert tree.findtext(".//{*}BoQInfo/{*}Totals/{*}Total") == "48626.73"
    assert (tree.find(".//{*}CtlgSustainability") is not None) == (phase == "85")
    indicators = tree.findall(".//{*}Sustainability/{*}Indicator")
    if kind == "empty":
        assert not indicators
        return
    row = tree.find(f".//{{*}}Item[@ID='{ITEM}']")
    assert indicators == row.findall("{*}Sustainability/{*}Indicator")
    gwp, ap = indicators
    assert dict(gwp.attrib) == {
        "Key": "GWP-total",
        "UoM": "Kg CO2e",
        "Value": "4.765",
        "ConversionFactor": "0.2",
    }
    expected = {"Key": "AP", "Value": "0.000", "ConversionFactor": "3"}
    if kind != "unit":
        expected["UoM"] = "mol H+-Äq."
    assert dict(ap.attrib) == expected
    assert gwp.findtext("{*}Source") == "https://example.org/a?x=1&y=2"
    assert gwp.findtext("{*}Comment") == "CO₂ & Transport"
    assert dict(gwp.find("{*}Stage").attrib) == {"Key": "A4", "Value": "1.53"}
    assert dict(ap.find("{*}Stage").attrib) == {
        "Key": "A1-A3",
        "Value": "3.76000000000001",
    }


def cases(root):
    out = root / "preparation"
    source = (
        (out / "2.X83")
        .read_text(encoding="utf-8")
        .replace("</BoQInfo>", CATALOG + "</BoQInfo>")
        .replace("</Item>", REQUEST + "</Item>", 1)
    )
    raw = source.encode()
    yield "83", "request", raw, "-"
    request = gaeb.Document(raw)
    data = supplied(out)
    for phase in ("84", "85"):
        for kind in (
            ("full", "unit", "empty", "modified")
            if phase == "85"
            else ("full", "unit", "empty")
        ):
            reply = issue(request, data, phase, kind).document.to_bytes()
            yield phase, kind, reply, "-"
            if kind != "full":
                continue
            for tag, key in (("Indicator", "GWP-total"), ("Stage", "A4")):
                changed = reply.replace(
                    f'<{tag} Key="{key}"'.encode(), f'<{tag} Key="X"'.encode()
                )
                ref = xml(changed)
                node = ref.find(f".//{{*}}{tag}[@Key='X']")
                yield phase, tag, changed, locations(changed, ref)[node]


def run(root, verdicts):
    out = root / "sustainability"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    catalog = list(entries(root / "files"))
    expected = []
    with manifest.open("w", encoding="utf-8") as stream:
        for phase, kind, raw, site in cases(root):
            xsd, _ = entry(catalog, None, "3.4", phase)
            path = out / f"{kind}.X{phase}"
            path.write_bytes(raw)
            # X84 restricts tgSustainabilityIndicator. Only there is UoM mandatory.
            expected.append((phase, kind) != ("84", "unit"))
            print(xsd, path, "3.4", phase, "Award", kind, site, sep="\t", file=stream)
    got = verdicts(root, manifest)
    assert [v == "valid" for v in got] == expected, got
    sustainability_rules.run(root, verdicts)


def invalid(doc, data):
    for value in (
        gaeb.Indicator(Decimal("-0.1")),
        gaeb.Indicator(conversion_factor=Decimal(0)),
        gaeb.Indicator(stages={"A5": Decimal(0)}),
    ):
        for phase in ("84", "85"):
            call = doc.prepare_bid if phase == "84" else doc.prepare_alternative
            try:
                call(DATE, PROGRAM, **data, sustainability={GWP: value})
            except ValueError as exc:
                assert "phase.sustainability" in str(exc)
            else:
                raise AssertionError((phase, value))


def pair(source, data, doc, phase, kind, site):
    payload = doc.to_bytes()
    issues = source.check_bid(doc) if phase == "84" else source.check_alternative(doc)
    expected = [] if site == "-" else [("bid.sustainability", site)]
    assert [(d.code, f"{d.line}:{d.column}") for d in issues] == expected, (
        kind,
        issues,
    )
    if not issues:
        result = issue(source, data, phase, kind)
        count = {("84", "unit"): 1, ("84", "empty"): 5, ("85", "empty"): 4}.get(
            (phase, kind), 0
        )
        assert [d.code for d in result.open] == ["phase.sustainability"] * count, (
            kind,
            result.open,
        )
        assert result.document.to_bytes() == payload
        verify(payload, phase, kind)


def check(root):
    sustainability_rules.check(root)
    out = root / "sustainability"
    data = supplied(root / "preparation")
    raw = (out / "request.X83").read_bytes()
    source = gaeb.Document(raw)
    invalid(source, data)
    rows = (out / "probe.tsv").read_text(encoding="utf-8").splitlines()
    assert len(rows) == 12
    schemas = {}
    for row in rows:
        path, file, _, phase, _, kind, site = row.split("\t")
        payload = Path(file).read_bytes()
        doc = gaeb.Document(payload)
        if path not in schemas:
            schemas[path] = gaeb.Schema(Path(path))
        assert bool(schemas[path].validate(doc)) == ((phase, kind) == ("84", "unit")), (
            file
        )
        if phase == "83":
            continue
        pair(source, data, doc, phase, kind, site)
    assert source.to_bytes() == raw
