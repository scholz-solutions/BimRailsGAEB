"""Follow-up documents compared with the publishers' own document pairs.

Each case derives a published follow-up from its published source, answers
the caller content from the published follow-up itself, and compares the
items by OZ. Expectations are the publisher files and the rules they cite,
never the library's output.
"""

from collections.abc import Callable
from decimal import Decimal
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import pytest
from canonical import canonical
from lxml import etree as ET

PARSER = ET.XMLParser(no_network=True, resolve_entities=False)
DAY, PROGRAM = "2026-12-15", "verification"
OZ = tuple[str | None, ...]


@pytest.fixture(scope="module")
def files(pytestconfig: pytest.Config) -> Path:
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve() / "files"


def read(files: Path, pattern: str) -> bytes:
    found = sorted(files.glob(pattern))
    if not found:
        pytest.skip(f"publisher file {pattern} not downloaded")
    return found[0].read_bytes()


def entries(raw: bytes) -> dict[tuple[str, OZ], ET._Element]:
    """Numbered entries by name and OZ: the RNoPart of every enclosing entry."""
    root = ET.fromstring(raw, PARSER)
    found: dict[tuple[str, OZ], ET._Element] = {}
    for node in root.iter("*"):
        if node.get("RNoPart") is None:
            continue
        path = (*reversed([n for n in node.iterancestors() if n.get("RNoPart")]), node)
        key = (
            ET.QName(node).localname,
            (*(n.get("RNoPart") for n in path), node.get("RNoIndex")),
        )
        assert key not in found, key
        found[key] = node
    return found


def items(raw: bytes) -> dict[OZ, ET._Element]:
    return {oz: node for (name, oz), node in entries(raw).items() if name == "Item"}


def field(item: ET._Element, name: str) -> str | None:
    value = item.findtext(f"{{*}}{name}")
    return None if value is None else value.strip()


def number(item: ET._Element, name: str) -> Decimal | None:
    value = field(item, name)
    return None if value is None else Decimal(value)


def outline(item: ET._Element) -> str:
    node = item.find("{*}Description/{*}CompleteText/{*}OutlineText")
    return " ".join("".join(node.itertext()).split()) if node is not None else ""


def unit_only(item: ET._Element) -> bool:
    """No total, "Nur Einh.-Preis" (GAEB 3.1 §2.7.5.2-3, 3.2-3.4 §§4.5.2-4.5.3)."""
    alternatives = [field(item, "ALNSerNo")]
    alternatives += [field(n, "ALNBSerNo") for n in item.iterancestors("{*}BoQCtgy")]
    if any(int(serial or 0) > 0 for serial in alternatives):
        return True
    return field(item, "Provis") == "WithoutTotal"


def undecided(item: ET._Element) -> bool:
    """An award choice: part of an alternative group or a provisional item."""
    groups = [field(item, "ALNGroupNo")]
    groups += [field(n, "ALNBGroupNo") for n in item.iterancestors("{*}BoQCtgy")]
    return any(groups) or field(item, "Provis") is not None


def answers(
    source: bytes, reply: bytes, names: dict[str, str]
) -> dict[str, dict[str, Decimal]]:
    """Caller content read from the published reply, keyed by source entry ID."""
    known = entries(source)
    given: dict[str, dict[str, Decimal]] = {key: {} for key in names.values()}
    for key, node in entries(reply).items():
        for tag, name in names.items():
            value = number(node, tag)
            if value is not None:
                given[name][known[key].get("ID", "")] = value
    return given


def same(
    derived: dict[OZ, ET._Element],
    published: dict[OZ, ET._Element],
    fields: tuple[str, ...],
    where: Callable[[OZ], bool] = lambda _: True,
) -> None:
    assert derived.keys() == published.keys()
    differences = [
        (oz, name, number(derived[oz], name), number(published[oz], name))
        for oz in published
        if where(oz)
        for name in fields
        if number(derived[oz], name) != number(published[oz], name)
    ]
    assert not differences, differences[:5]


def same_text(derived: dict[OZ, ET._Element], raw: bytes) -> None:
    """Units and short texts as in the published file, in Canonical XML 2.0,
    which trims the whitespace between the spans of a text."""
    published = items(canonical(raw).encode())
    for oz, item in published.items():
        assert field(derived[oz], "QU") == field(item, "QU"), oz
        assert outline(derived[oz]) == outline(item), oz


class Musterdatei(NamedTuple):
    x81: bytes
    x83: bytes
    x84: bytes
    x86: bytes


@pytest.fixture(scope="module")
def muster(files: Path) -> Musterdatei:
    """GAEB 3.1 Musterdatei 2008-001: one bill through X81, X83, X84 and X86."""
    stem = "34/Musterdatei_3.1_2008-001."
    return Musterdatei(*(read(files, stem + e) for e in ("X81", "X83", "X84", "X86")))


def test_invitation_3_1(muster: Musterdatei) -> None:
    """X81 → X83 repeats the bill: OZ, quantities, units and short texts."""
    result = gaeb.Document(muster.x81).derive("83", DAY, PROGRAM)
    assert not result.open, [(o.code, o.message) for o in result.open]
    derived, published = items(result.document.to_bytes()), items(muster.x83)
    same(derived, published, ("Qty",))
    same_text(derived, muster.x83)


def test_bid_3_1(muster: Musterdatei) -> None:
    """X83 → X84 with the bidder's published answers gives the published amounts."""
    source, published = items(muster.x83), items(muster.x84)
    given = answers(
        muster.x83, muster.x84, {"UP": "prices", "DiscountPcnt": "discounts"}
    )
    # The bidder's quantities answer only items with QtyTBD (GAEB 3.1 §2.7.5.5).
    given["quantities"] = {
        source[oz].get("ID", ""): value
        for oz, item in published.items()
        if (value := number(item, "Qty")) is not None and field(source[oz], "QtyTBD")
    }
    model = gaeb.Document(muster.x83).model()
    assert isinstance(model, gaeb.Award)
    result = model.prepare_bid(
        DAY,
        PROGRAM,
        prices=given["prices"],
        discounts=given["discounts"],
        quantities=given["quantities"],
    )
    assert not {o.code for o in result.open} & {"phase.quantity"}
    derived = items(result.document.to_bytes())
    same(derived, published, ("UP", "DiscountPcnt", "Qty"))
    # The published file also states a total for alternatives; the
    # Fachdokumentation writes "Nur Einh.-Preis" instead, and BVBS AVA §5.6
    # checks that no total is present.
    same(derived, published, ("IT",), lambda oz: not unit_only(source[oz]))
    assert not model.check_bid(gaeb.Document(muster.x84))


def test_award_3_1(muster: Musterdatei) -> None:
    """X83 + X84 → X86 carries the bill and the accepted prices of the published X86."""
    contract = ET.fromstring(muster.x86, PARSER).find("{*}Award/{*}AwardInfo")
    assert contract is not None
    model = gaeb.Document(muster.x83).model()
    assert isinstance(model, gaeb.Award)
    result = model.award_bid(
        gaeb.Document(muster.x84),
        DAY,
        PROGRAM,
        contract_number=field(contract, "ContrNo"),
        contract_date=field(contract, "ContrDate"),
    )
    # The published X86 records no choice for alternatives and provisional
    # items (3.1 has no Accepted); the library leaves them open to the caller.
    assert {o.code for o in result.open} <= {"phase.alternative", "phase.provisional"}
    source, published = items(muster.x83), items(muster.x86)
    derived = items(result.document.to_bytes())
    same(derived, published, ("Qty", "UP", "DiscountPcnt"))
    same_text(derived, muster.x86)
    same(derived, published, ("IT",), lambda oz: not undecided(source[oz]))


class Zeitvertrag(NamedTuple):
    x83z: bytes
    x84z: bytes
    x86zr: bytes


@pytest.fixture(scope="module")
def zeitvertrag(files: Path) -> Zeitvertrag:
    """GAEB Zeitvertrag 3.2 Beispiel_01: Auf- und Abgebotsverfahren (§5.2)."""
    return Zeitvertrag(
        *(read(files, f"28/Beispiel_01_{p}_*.X{p}") for p in ("83Z", "84Z", "86ZR"))
    )


def test_time_bid_3_2(zeitvertrag: Zeitvertrag) -> None:
    """X83Z → X84Z with the published percentages repeats them per item."""
    published = items(zeitvertrag.x84z)
    given = answers(
        zeitvertrag.x83z,
        zeitvertrag.x84z,
        {"BidUpDownPct": "percentages", "UP": "prices", "Markup": "markups"},
    )
    model = gaeb.Document(zeitvertrag.x83z).model()
    assert isinstance(model, gaeb.Award)
    result = model.prepare_time_bid(
        DAY,
        PROGRAM,
        percentages=given["percentages"],
        prices=given["prices"],
        markups=given["markups"],
    )
    assert not {o.code for o in result.open} & {
        "phase.percent",
        "phase.price",
        "phase.markup",
    }
    same(items(result.document.to_bytes()), published, ("BidUpDownPct",))
    assert not model.check_time_bid(gaeb.Document(zeitvertrag.x84z))


def test_time_award_3_2(zeitvertrag: Zeitvertrag) -> None:
    """X83Z + X84Z → X86ZR gives the published framework contract item by item."""
    model = gaeb.Document(zeitvertrag.x83z).model()
    assert isinstance(model, gaeb.Award)
    bid = gaeb.Document(zeitvertrag.x84z)
    result = model.award_time_bid(bid, DAY, PROGRAM)
    derived, published = items(result.document.to_bytes()), items(zeitvertrag.x86zr)
    same(derived, published, ("Qty", "UP", "IT", "BidUpDownPct"))
    same_text(derived, zeitvertrag.x86zr)
    assert not model.check_time_award(bid, gaeb.Document(zeitvertrag.x86zr))
    assert not model.check_time_award(bid, result.document)


def test_export_3_3(files: Path) -> None:
    """BVBS AVA 3.3: the X86 test file exports the published X81 bill and X84 prices."""
    contract = read(files, "49/*.X86")
    model = gaeb.Document(contract).model()
    assert isinstance(model, gaeb.Award)
    invitation, bid = model.export_tender(DAY, PROGRAM)
    published_bill = read(files, "47/*.X81")
    bill, published = items(published_bill), items(read(files, "48/*.X84"))
    derived = items(invitation.document.to_bytes())
    same(derived, bill, ("Qty",))
    same_text(derived, published_bill)
    source = items(contract)
    offered = items(bid.document.to_bytes())
    same(offered, published, ("UP", "DiscountPcnt"))
    # Unit-price-only items carry no total (BVBS AVA §5.6); an item the X86
    # cancels keeps only 0.00, not the bidder's amount.
    same(
        offered,
        published,
        ("IT",),
        lambda oz: not unit_only(source[oz]) and field(source[oz], "NotAppl") != "Yes",
    )


def test_call_off_3_2(files: Path) -> None:
    """X86ZR → X86ZE with the published call-off gives its items and header."""
    framework = read(files, "28/Beispiel_01_86ZR_*.X86ZR")
    published = read(files, "28/Beispiel_01_86ZE_*.X86ZE")
    root = ET.fromstring(published, PARSER)
    info = root.find("{*}Award/{*}AwardInfo")
    assert info is not None
    lines = [
        gaeb.CallOffLine(item.get("ID", ""), quantity=number(item, "Qty"))
        for item in root.iter("{*}Item")
    ]
    model = gaeb.Document(framework).model()
    assert isinstance(model, gaeb.Award)
    result = model.prepare_call_off(
        DAY,
        PROGRAM,
        contract_number=field(info, "ContrNo"),
        contract_date=field(info, "ContrDate"),
        start=field(info, "CnstStart"),
        end=field(info, "CnstEnd"),
        lines=lines,
    )
    assert not {o.code for o in result.open} & {"phase.selection", "phase.contract"}
    derived = ET.fromstring(result.document.to_bytes(), PARSER)
    called = {
        item.findtext("{*}Description/{*}WICNo"): number(item, "Qty")
        for item in derived.iter("{*}Item")
    }
    expected = {
        item.findtext("{*}Description/{*}WICNo"): number(item, "Qty")
        for item in root.iter("{*}Item")
    }
    assert called == expected
    for name in ("ContrNo", "ContrDate", "CnstStart", "CnstEnd"):
        assert derived.findtext(f"{{*}}Award/{{*}}AwardInfo/{{*}}{name}") == field(
            info, name
        )
    # Header fields the published file leaves out stay open to the caller.
    assert {o.code for o in result.open} <= {
        "phase.bill-date",
        "phase.program-name",
        "phase.site",
        "phase.time",
    }
    assert not model.check_call_off(result.document)
    assert not model.check_call_off(gaeb.Document(published))
