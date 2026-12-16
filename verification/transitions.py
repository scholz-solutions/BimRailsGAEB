"""Phase transitions as the Fachdokumentationen describe them, kept apart from the core.

The table below is written from the official documents, not from the
library: GAEB 3.1 §4.3, 3.2-3.4 §3.3 and the phase chapters §§4.6, 5, 7, 8,
9 and 10. The properties compare the library's behaviour against it.
"""

from collections import Counter
from collections.abc import Callable, Iterator
from functools import lru_cache
from pathlib import Path
from typing import NamedTuple

import xmlschema
from foreign import edition, select
from lxml import etree as ET
from profiles import Entry, entries


class Route(NamedTuple):
    """A follow-up document the documents describe for a source phase."""

    sources: tuple[str, ...]
    target: str
    reference: str
    # Phases of a second document the target also needs, e.g. the selected bid.
    offers: tuple[str, ...] = ()
    # The route exists only as a pair export (BVBS AVA 3.3 §§3.3–3.4).
    paired: bool = False
    # A condition on the source document beyond its phase.
    when: Callable[[ET._Element], bool] = lambda _: True


def call_order(root: ET._Element) -> bool:
    """An X96 that places or creates a call order (Abrufauftrag), tgOrderInfo."""
    kind = root.findtext("{*}Order/{*}OrderInfo/{*}CallOrder")
    return (kind or "").strip() in {"CO", "CreateCOfromOffer"}


def framework(root: ET._Element) -> bool:
    """A framework contract (Rahmenvertrag), GAEB 3.2-3.4 §5.1 and §12.2.3."""
    info = root.find("{*}Award/{*}AwardInfo")
    if info is None:
        return False
    kind = (info.findtext("{*}SpecialType") or "").strip()
    return (
        kind in {"MastAgree", "MastMaintAgree"}
        or info.find("{*}MastAgrInfo") is not None
    )


MEASURED = ("80", "81", "82", "83", "84", "85", "86", "87", "89", "89B")

ROUTES = (
    Route(("81",), "82", "GAEB 3.1 §4.3 D82, 3.2–3.4 §3.3 X82, BVBS Texterstellung"),
    Route(("81", "82"), "83", "GAEB 3.1 §4.3 D83, 3.2–3.4 §3.3 X83"),
    Route(("83",), "84", "GAEB 3.1 §4.3 D84, 3.2–3.4 §§3.3, 4.6.19"),
    Route(("83",), "85", "GAEB 3.1 §4.3 D85, 3.2–3.4 §§3.3, 4.6.15"),
    Route(("83",), "86", "GAEB 3.1 §4.3 D86, 3.2–3.4 §3.3 X86", ("84", "85")),
    Route(("86",), "87", "GAEB 3.1 §4.3 D87, 3.2–3.4 §§3.3, 4.6.3"),
    Route(("86",), "83", "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3"),
    Route(("86",), "84", "BVBS AVA 3.3 §§3.3–3.4", paired=True),
    Route(("83Z",), "84Z", "GAEB 3.2–3.4 §5.2"),
    Route(("83Z",), "86ZR", "GAEB 3.2–3.4 §5.2", ("84Z",)),
    # Einzelaufträge call off a Rahmenauftrag.
    Route(("86",), "86ZE", "GAEB 3.2–3.4 §§5.1, 5.3", when=framework),
    Route(("86ZR",), "86ZE", "GAEB 3.2–3.4 §§5.2, 5.3"),
    Route(MEASURED, "31", "GAEB 3.2–3.4 §§7.1, 7.3"),
    Route(("86",), "89", "GAEB 3.2 §8, 3.3/3.4 §§8.1.1–8.1.2"),
    Route(("86",), "89B", "GAEB 3.3/3.4 §8.2"),
    Route(("83",), "93", "GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1"),
    Route(("93",), "94", "GAEB 3.1 §7.1, 3.2–3.4 §9.1"),
    Route(("94",), "96", "GAEB 3.1 §7.1, 3.2–3.4 §9.1"),
    # "Abruf zu Lieferung aus Abrufauftrag" calls off an earlier call order.
    Route(("96",), "96", "GAEB 3.1 §7.1, 3.2–3.4 §9.1", when=call_order),
    Route(("96",), "97", "GAEB 3.1 §7.1, 3.2–3.4 §9.1"),
    # Only into an existing bill (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
    Route(("52",), "80", "GAEB 3.3/3.4 §10.3.2", ("80",)),
)


def route(source: str, target: str) -> Route | None:
    return next((r for r in ROUTES if source in r.sources and r.target == target), None)


def phases(files: Path, version: str, release: str) -> set[str]:
    """Phases that a document of this version and edition can be derived into.

    GAEB 3.1 editions differ in their Award phases (2007-06 has X88, 2009-12
    X87); the Order family exists only in the 2007-06 edition. Later
    versions publish phase families in separate editions, any of which the
    follow-up document may use.
    """
    rows = [r for r in entries(files) if r.version == version]
    if version == "3.1":
        families = {r.family for r in rows if edition(r.xsd) == release}
        rows = [
            r for r in rows if edition(r.xsd) == release or r.family not in families
        ]
    return {r.phase for r in rows}


def release_of(raw: bytes) -> str:
    root = ET.fromstring(raw, ET.XMLParser(no_network=True, resolve_entities=False))
    found = root.findtext("{*}GAEBInfo/{*}VersDate")
    assert found, raw[:200]
    return found


def schema_of(files: Path, raw: bytes, version: str, phase: str) -> Entry:
    row = select(files, version, phase, release_of(raw))
    assert row, (version, phase, release_of(raw))
    return row


class Shape:
    """Element paths and attributes an official XSD declares below GAEB."""

    def __init__(self, xsd: Path) -> None:
        model = xmlschema.XMLSchema10(xsd, validation="lax", allow="local")
        self.root = model.elements["GAEB"]
        self.cache: dict[tuple[str, ...], xmlschema.XsdElement | None] = {}
        self._names: frozenset[str] | None = None

    def element(self, path: tuple[str, ...]) -> xmlschema.XsdElement | None:
        if path in self.cache:
            return self.cache[path]
        if len(path) == 1:
            found = self.root if path[0] == "GAEB" else None
        else:
            parent = self.element(path[:-1])
            content = getattr(getattr(parent, "type", None), "content", None)
            found = None
            if content is not None and hasattr(content, "iter_elements"):
                found = next(
                    (
                        e
                        for e in content.iter_elements()
                        if isinstance(e, xmlschema.XsdElement)
                        and e.local_name == path[-1]
                    ),
                    None,
                )
        self.cache[path] = found
        return found

    def names(self) -> frozenset[str]:
        """Every element name reachable from GAEB in this XSD."""
        if self._names is None:
            seen: set[str] = set()
            types: set[object] = set()
            stack = [self.root]
            while stack:
                decl = stack.pop()
                seen.add(str(decl.local_name))
                content = getattr(decl.type, "content", None)
                if content is None or decl.type in types:
                    continue
                if not hasattr(content, "iter_elements"):
                    continue
                types.add(decl.type)
                stack.extend(
                    e
                    for e in content.iter_elements()
                    if isinstance(e, xmlschema.XsdElement)
                )
            self._names = frozenset(seen)
        return self._names

    def allows(self, path: tuple[str, ...], attribute: str | None = None) -> bool:
        decl = self.element(path)
        if decl is None or attribute is None:
            return decl is not None
        return attribute in getattr(decl.type, "attributes", {})


@lru_cache(maxsize=3)
def shape(xsd: Path) -> Shape:
    return Shape(xsd)


Fact = tuple[str | None, tuple[str, ...], str, str]


def localname(node: ET._Element) -> str:
    return ET.QName(node).localname


def anchor(node: ET._Element, unique: frozenset[str]) -> ET._Element | None:
    """The nearest element with a unique ID: its item, category or bill."""
    for n in (node, *node.iterancestors()):
        if n.get("ID") in unique and n.getparent() is not None:
            return n
    return None


def identifiers(root: ET._Element) -> frozenset[str]:
    """ID values that occur once; generated values of other types may repeat."""
    counts = Counter(n.get("ID", "") for n in root.iter("*") if n.get("ID"))
    return frozenset(i for i, c in counts.items() if c == 1)


def names(node: ET._Element, root: ET._Element | None) -> tuple[str, ...]:
    steps = []
    for n in (node, *node.iterancestors()):
        if n is root:
            break
        steps.append(localname(n))
    return tuple(reversed(steps))


def facts(
    root: ET._Element,
    unique: frozenset[str],
    keep: Callable[..., bool] | None = None,
) -> Counter[Fact]:
    """Texts and attributes, each located by its item ID and relative path.

    Headers without an ID are located from the document root. The family
    element (Award, Invoice, Order, QtyDeterm) is written as ``*`` so that
    routes into another family compare like for like.
    """
    found: Counter[Fact] = Counter()
    for node in root.iter("*"):
        if keep is None or keep(node):
            found.update(node_facts(node, unique, keep))
    return found


def node_facts(
    node: ET._Element, unique: frozenset[str], keep: Callable[..., bool] | None
) -> Iterator[Fact]:
    key, path, owner = located(node, unique)
    text = (node.text or "").strip()
    if text and not len(node):
        yield key, path, "", text
    for attr, value in node.items():
        if attr == "ID" and node is owner:
            continue
        if keep is None or keep(node, str(attr)):
            yield key, path, f"@{attr}", value


def located(
    node: ET._Element, unique: frozenset[str]
) -> tuple[str | None, tuple[str, ...], ET._Element | None]:
    """The anchoring ID, the path below it and the anchor of a node."""
    owner = anchor(node, unique)
    if owner is not None:
        return owner.get("ID"), names(node, owner), owner
    path = names(node, None)
    if len(path) > 1 and path[1] not in HEADERS:
        path = (path[0], "*", *path[2:])
    return None, path, None


class Filter:
    """Select source nodes the target is expected to repeat unchanged."""

    def __init__(self, target: Shape, family: str, excluded: frozenset[str]) -> None:
        self.target = target
        self.family = family
        self.excluded = excluded

    def __call__(self, node: ET._Element, attribute: str | None = None) -> bool:
        path = names(node, None)
        if len(path) > 1 and path[1] not in HEADERS:
            path = (path[0], self.family, *path[2:])
        if any(name in self.excluded for name in path):
            return False
        if attribute is not None and f"@{attribute}" in self.excluded:
            return False
        return self.target.allows(path, attribute)


class Expectation(NamedTuple):
    """What a route repeats from its source, by the cited rules."""

    reference: str = ""
    # Element names and @attributes the target does not take from the source.
    excluded: frozenset[str] = frozenset()
    # Source nodes left out under a condition of the documents.
    skip: Callable[[ET._Element], bool] = lambda _: False
    # Entries with an ID that the route may leave out, with the reason.
    drop: Callable[[ET._Element], bool] = lambda _: False
    # The target is a reduced document by its exchange rules; what it leaves
    # out is not a loss (Derivation.losses).
    reduced: bool = False


def dropped(
    source: ET._Element, result: ET._Element, shape: "Filter", rules: Expectation
) -> set[ET._Element]:
    """Source entries with an ID that the follow-up leaves out."""
    present = {(localname(n), n.get("ID")) for n in result.iter("*")}
    return {
        n
        for n in source.iter("*")
        if n.get("ID") is not None
        and n.getparent() is not None
        and (localname(n), n.get("ID")) not in present
        and shape(n, "ID")
        and not any(rules.skip(a) for a in (n, *n.iterancestors()))
    }


def family(result: ET._Element) -> str:
    return next(localname(n) for n in result if localname(n) not in HEADERS)


def gaps(
    source: ET._Element, result: ET._Element, target: Shape, rules: Expectation
) -> tuple[Counter[Fact], list[ET._Element]]:
    """Source facts the follow-up should repeat but does not, and lost entries.

    Facts count only where the target XSD allows the source path. Entries
    (elements with an ID) that the follow-up leaves out must have a reason
    in ``rules.drop``; their content is not expected.
    """
    shape = Filter(target, family(result), rules.excluded)
    left = dropped(source, result, shape, rules)
    unexplained = [
        n
        for n in source.iter("*")
        if n in left
        and not any(rules.drop(a) for a in (n, *n.iterancestors()) if a in left)
    ]

    def keep(node: ET._Element, attribute: str | None = None) -> bool:
        chain = (node, *node.iterancestors())
        if any(rules.skip(n) or n in left for n in chain):
            return False
        return shape(node, attribute)

    # Anchor both sides on the IDs that identify one source element.
    unique = identifiers(source)
    expected = facts(source, unique, keep)
    return expected - facts(result, unique), unexplained


def retained(
    source: ET._Element, result: ET._Element, target: Shape, rules: Expectation
) -> Callable[..., bool]:
    """Whether the follow-up takes a source node over by the route's rules."""
    shape = Filter(target, family(result), rules.excluded)
    left = dropped(source, result, shape, rules)

    def keep(node: ET._Element, attribute: str | None = None) -> bool:
        chain = (node, *node.iterancestors())
        if any(rules.skip(n) or n in left for n in chain):
            return False
        if any(localname(n) in rules.excluded for n in chain):
            return False
        return attribute is None or f"@{attribute}" not in rules.excluded

    return keep


def unknown(
    source: ET._Element, result: ET._Element, target: Shape, rules: Expectation
) -> Counter[Fact]:
    """Retained source facts whose element name the target XSD does not declare."""
    keep = retained(source, result, target, rules)
    names = target.names()

    def strange(node: ET._Element, attribute: str | None = None) -> bool:
        return keep(node, attribute) and localname(node) not in names

    return facts(source, identifiers(source), strange)


HEADERS = frozenset({"GAEBInfo", "PrjInfo", "AddText"})


def child(node: ET._Element, name: str) -> str | None:
    found = node.find(f"{{*}}{name}")
    return None if found is None else (found.text or "")


def free_quantity(node: ET._Element) -> bool:
    """A quantity the bidder states (GAEB 3.1 §2.7.5.5, 3.2-3.4 §4.6.11)."""
    parent = node.getparent()
    return (
        localname(node) == "Qty"
        and parent is not None
        and child(parent, "QtyTBD") is not None
    )


def measured(node: ET._Element) -> bool:
    return node.find(".//{*}QtyDeterm") is not None


def billable(node: ET._Element) -> bool:
    """Whether an X86 entry is billed (GAEB 3.2 §8.4, 3.3/3.4 §§8.1.3.7-8.1.3.10)."""
    if child(node, "NotAppl") == "Yes" or child(node, "NotApplBoQ") == "Yes":
        return False
    if child(node, "CONo") is not None and child(node, "COStatus") != "Approved":
        return False
    if child(node, "Provis") is not None and child(node, "ProvisAccpt") != "Yes":
        return False
    alternative = (
        child(node, "ALNGroupNo") is not None or child(node, "ALNBGroupNo") is not None
    )
    return not (alternative and child(node, "Accepted") is None)


ENTRIES = frozenset(
    {"Item", "MarkupItem", "BoQCtgy", "Remark", "PerfDescr", "Description"}
)
COMMON = frozenset({"GAEBInfo", "DP"})
AMOUNTS = frozenset({"IT", "ITMarkup", "Totals", "PredIT"})
PRICES = AMOUNTS | {
    "UP",
    "UP110",
    "UPComp1",
    "UPComp2",
    "UPComp3",
    "UPComp4",
    "UPComp5",
    "UPComp6",
    "Markup",
    "DiscountPcnt",
    "CashDiscount",
    "PriceInfo",
    "UPFrom",
    "UPAvg",
    "UPTo",
    "UPWgFrom",
    "UPWgAvg",
    "UPWgTo",
    "TimeQu",
}
# Award decisions and execution data that a tender does not carry.
DECISIONS = frozenset(
    {
        "Accepted",
        "ProvisAccpt",
        "AlterBidStatus",
        "NotAppl",
        "NotApplBoQ",
        "CTR",
        "BidComm",
        "NotOffered",
        "IndivAgrInfo",
        "BillQty",
        # 3.1 XSD: "Voraussichtliche Menge (Prognose)", the owner's forecast.
        "PredQty",
    }
)
# Regeln für DA84 (GAEB 3.1 2009-12): elements a bid leaves out.
DA84 = frozenset(
    {
        "OWN",
        "Requester",
        "CnstSite",
        "NotifSite",
        "AddText",
        "Cat",
        "SpecialType",
        "OpenDate",
        "OpenTime",
        "EvalEnd",
        "SubmLoc",
        "CnstStart",
        "CnstEnd",
        "ContrNo",
        "ContrDate",
        "AcceptType",
        "AcceptDate",
        "WarrDur",
        "WarrUnit",
        "WarrEnd",
        "PerformPcnt",
        "WarrantPcnt",
        "COInfo",
        "MaintInfo",
        "MastAgrInfo",
        "Remark",
        "LblTx",
        "CPVCode",
        "CONo",
        "COStatus",
        "ALNBGroupNo",
        "ALNBSerNo",
        "Accepted",
        "NotApplBoQ",
        "CtlgAssign",
        "LblBoQ",
        "CoNo",
        "CoStatus",
        "Date",
        "OutlCompl",
        "BoQBkdn",
        "NoUPComps",
        "LblUPComp1",
        "LblUPComp2",
        "LblUPComp3",
        "LblUPComp4",
        "LblUPComp5",
        "LblUPComp6",
        "LblTime",
        "ComplTSA",
        "ComplTSB",
        "OutlineText",
        "STLBBau",
        "StLNo",
        "WICNo",
        "Text",
        "ALNGroupNo",
        "ALNSerNo",
        "Provis",
        "ProvisAccpt",
        "LumpSumItem",
        "NotAppl",
        "HourIt",
        "KeyIt",
        "UPBkdn",
        "MarkupIt",
        "RefDescr",
        "RefRNo",
        "RefPerfNo",
        "QtyTBD",
        "QtySplit",
        "PredQty",
        "BillQty",
        "QU",
        "UPFrom",
        "UPAvg",
        "UPTo",
        "UPWgFrom",
        "UPWgAvg",
        "UPWgTo",
        "SumDescr",
        "Product",
        "MarkupType",
        "MarkupSubQty",
        "PerfLbl",
        "LblPrj",
        "Descrip",
        "Cur",
        "CurLbl",
        "BidCommPerm",
        "Communication",
        "QtySpec",
        "UPSpec",
        "ComplCaption",
        "ComplTail",
        # Without CtlgAssign (left out above) catalogue definitions are unused.
        "Ctlg",
    }
)
# The owner's tender terms for bidders, answered rather than repeated.
TERMS = frozenset({"BidCommPerm", "AlterBidPerm", "UPFracDig", "Descrip", "AddText"})
# Answers the bidder supplies (GAEB 3.2–3.4 §§3.3 X84, 4.6.4–4.6.16).
ANSWERS = PRICES | {
    "CTR",
    "Qty",
    "BidDate",
    "QtyDetermInfo",
    "QtyDeterm",
    "NotOffered",
    "BidComm",
    "Product",
    "SubDescr",
    "TextComplement",
    "VAT",
    "Sustainability",
    "WgChange",
    "@style",
}


def blank_text(node: ET._Element) -> bool:
    """A PerfDescr without a bidder text complement (Regeln für DA84)."""
    if localname(node) != "PerfDescr":
        return False
    return not any(n.get("Kind") == "Bidder" for n in node.iter("{*}TextComplement"))


def entry(node: ET._Element) -> bool:
    return localname(node) in ENTRIES


EXPECTATIONS = {
    "82": Expectation(
        "GAEB 3.2–3.4 §3.3 X82: the caller's estimated prices determine amounts",
        COMMON | AMOUNTS,
    ),
    "83": Expectation(
        "GAEB 3.1 §4.3 D83, 3.2–3.4 §3.3 X83: the bill without prices",
        COMMON | PRICES | DECISIONS,
        skip=free_quantity,
    ),
    "84": Expectation(
        "GAEB 3.2–3.4 §4.6.19 and Regeln für DA84: structure unchanged, answers"
        " from the bidder",
        # X84 has no sustainability catalogue; the bidder answers its
        # indicators (GAEB 3.4 §11.1.2).
        COMMON | DA84 | ANSWERS | DECISIONS | TERMS | {"CtlgSustainability"},
        # X84 tgLotGrp requires the bidder's group total, an answer. Without
        # bidder text a PerfDescr keeps nothing but its number (DA84).
        drop=lambda n: localname(n) in {"Remark", "LotGrp"} or blank_text(n),
    ),
    # §4.6.15: without a status, positions are offered identically "analog X84".
    # §4.6.1 asks only the X84 to return the award key (DECISIONS.md, K7).
    "85": Expectation(
        "GAEB 3.2–3.4 §4.6.15 Nebenangebot",
        COMMON | DA84 | ANSWERS | DECISIONS | TERMS | {"BoQID"},
        drop=lambda n: localname(n) == "Remark",
    ),
    "86": Expectation("GAEB 3.2–3.4 §3.3 X86", COMMON),
    "87": Expectation("GAEB 3.2–3.4 §§3.3, 4.6.3 X87", COMMON),
    # The published X84Z Beispiel_01 returns only the bidder's answers; an
    # item without a requested up or down bid has none.
    "84Z": Expectation(
        "GAEB 3.2–3.4 §5.2",
        COMMON,
        drop=lambda n: localname(n) == "Item" and child(n, "BidUpDownReq") == "No",
        reduced=True,
    ),
    "86ZR": Expectation("GAEB 3.2–3.4 §5.2", COMMON),
    "86ZE": Expectation(
        "GAEB 3.2–3.4 §5.3: call-off header, items and amounts from the caller;"
        " published X86ZE Beispiel_01 lists items flat and numbers them anew",
        COMMON
        | AMOUNTS
        | {"CnstSite", "ContrNo", "ContrDate", "CnstStart", "CnstEnd", "Date"}
        | {"BoQBkdn"},
        drop=lambda n: True,
        reduced=True,
    ),
    "31": Expectation(
        "GAEB 3.2–3.4 §7.3: only measured items and their groups",
        COMMON,
        drop=lambda n: not measured(n),
        reduced=True,
    ),
    "89": Expectation(
        "GAEB 3.2 §8.4, 3.3/3.4 §8.1.3: billed amounts from the caller's"
        " quantities, sub-descriptions not billed",
        COMMON | AMOUNTS | {"SubDescr"},
        drop=lambda n: not billable(n),
    ),
    "93": Expectation(
        "GAEB 3.2–3.4 §9: project information for the supplier, not the"
        " owner's tender terms or catalogue assignments",
        COMMON | TERMS | {"Ctlg", "CtlgAssign"},
    ),
    "94": Expectation(
        "GAEB 3.2–3.4 §3.3 X94: the supplier's offer",
        COMMON
        | {"OfferNo", "CallOrder", "DeliveryChara", "OfferPrice", "NetPrice"}
        | {"PriceBasis"},
    ),
    "96": Expectation(
        "GAEB 3.2–3.4 §§3.3, 9.1 X96: the ordered items and quantities",
        # DeliveryChara (LiefKennZ: no supply, addition, change, alternate,
        # partial delivery) is the supplier's statement, not the order's.
        COMMON | {"CallOrder", "PartNo", "OrderConfNo", "DeliveryChara"},
        drop=lambda n: True,
    ),
    "97": Expectation(
        "GAEB 3.2–3.4 §3.3 X97: the supplier's confirmation", COMMON | {"OrderConfNo"}
    ),
}
EXPECTATIONS["89B"] = EXPECTATIONS["89"]


def expectation(source: str, target: str) -> Expectation:
    if (source, target) == ("86", "83"):
        # Supplement items are the caller's selection (GAEB 3.3/3.4 §4.6.3).
        # Supplement data follows the selection; ContrNo and ContrDate belong to
        # the award, which an invitation precedes (DECISIONS.md, K7).
        return Expectation(
            "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3",
            COMMON
            | PRICES
            | DECISIONS
            | {"ContrNo", "ContrDate", "COInfo", "CONo", "COStatus", "RefLotNo"},
            skip=free_quantity,
            drop=lambda n: True,
        )
    return EXPECTATIONS[target]
