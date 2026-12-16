"""Pair source and answer documents and change answers in ways GAEB forbids.

Published pairs come from the publishers' own metadata, never from the
library: the same version, release, project and bill, a phase sequence the
Fachdokumentation defines (GAEB 3.1 §4.3, 3.2 to 3.4 §3.3) and an answer that
was exported no earlier than its source. Generated answers are built with
lxml from the transfer rule of their phase. Each mutation names the rule it
breaks and the finding code that rule must produce.
"""

import hashlib
from collections.abc import Callable, Iterator, Sequence
from copy import deepcopy
from decimal import Decimal
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
from foreign import Original, select
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET

# Bills that a quantity takeoff (X31) can accompany (GAEB 3.2–3.4 §7.1).
BILLS = ("80", "81", "82", "83", "84", "85", "86", "87", "89", "89B")


class Pair(NamedTuple):
    """Source documents, last the answer, and the rule that relates them."""

    kind: str
    sources: tuple[ET._ElementTree, ...]
    answer: ET._ElementTree
    xsd: Path
    version: str
    name: str


Check = Callable[[Sequence[gaeb.Document], gaeb.Document], list[gaeb.Diagnostic]]


def award(doc: gaeb.Document) -> gaeb.Award:
    model = doc.model()
    assert isinstance(model, gaeb.Award), doc.family
    return model


def order(doc: gaeb.Document) -> gaeb.Order:
    model = doc.model()
    assert isinstance(model, gaeb.Order), doc.family
    return model


def measured(doc: gaeb.Document, reply: gaeb.Document) -> list[gaeb.Diagnostic]:
    model = doc.model()
    assert isinstance(model, gaeb.Award | gaeb.Invoice), doc.family
    return model.check_measurements(reply)


CHECKS: dict[str, Check] = {
    "bid": lambda s, a: award(s[0]).check_bid(a),
    "time bid": lambda s, a: award(s[0]).check_time_bid(a),
    "time award": lambda s, a: award(s[0]).check_time_award(s[1], a),
    "call off": lambda s, a: award(s[0]).check_call_off(a),
    "measurements": lambda s, a: measured(s[0], a),
    "confirmation": lambda s, a: award(s[0]).check_confirmation(a),
    "quotation": lambda s, a: order(s[0]).check_order(a),
    "purchase": lambda s, a: order(s[0]).check_order(a),
    "order confirmation": lambda s, a: order(s[0]).check_order(a),
}

# Source phases and answer phase per pair (GAEB 3.1 §§4.3, 7.1,
# 3.2–3.4 §§3.3, 5.1–5.3, 7.1, 9.1).
ROUTES: tuple[tuple[str, tuple[tuple[str, ...], ...], str], ...] = (
    ("bid", (("83",),), "84"),
    ("time bid", (("83Z",),), "84Z"),
    ("time award", (("83Z",), ("84Z",)), "86ZR"),
    ("call off", (("86ZR", "86"),), "86ZE"),
    ("measurements", (BILLS,), "31"),
)

# Answers that generated sources receive by relabelling (GAEB 3.1 §§4.3, 7.1,
# 3.2–3.4 §§3.3, 9.1): the confirmation repeats the contract, the quotation
# the inquiry, the order the quotation and the order confirmation the order.
GENERATED = {
    "86": ("confirmation", "87"),
    "93": ("quotation", "94"),
    "94": ("purchase", "96"),
    "96": ("order confirmation", "97"),
}


def family(tree: ET._ElementTree) -> ET._Element:
    root = tree.getroot()
    return next(n for n in root if ET.QName(n).localname not in {"GAEBInfo", "PrjInfo"})


def phase(tree: ET._ElementTree) -> str:
    return str(family(tree).findtext("{*}DP"))


def issued(tree: ET._ElementTree) -> str:
    info = tree.find("{*}GAEBInfo")
    assert info is not None
    return f"{info.findtext('{*}Date')} {info.findtext('{*}Time') or ''}"


def project(tree: ET._ElementTree) -> tuple[str | None, str | None]:
    """Project name and label, from PrjInfo or the takeoff header."""
    info = tree.find("{*}QtyDeterm/{*}QtyDetermInfo")
    if info is not None:
        return info.findtext("{*}OrdDescr"), info.findtext("{*}ProjDescr")
    return tree.findtext("{*}PrjInfo/{*}NamePrj"), tree.findtext("{*}PrjInfo/{*}LblPrj")


def related(source: Original, answer: Original) -> bool:
    """Whether the publisher's metadata names the same exchange."""
    release = "{*}GAEBInfo/{*}VersDate"
    if source.version != answer.version or source.tree.findtext(
        release
    ) != answer.tree.findtext(release):
        return False
    name, other = project(source.tree), project(answer.tree)
    # Without a project name only one publisher archive relates the files.
    if name[0] is None or other[0] is None:
        return source.path.parent == answer.path.parent
    return all(
        a is None or b is None or a == b
        for a, b in (
            *zip(name, other, strict=True),
            (bill_name(source.tree), bill_name(answer.tree)),
            (award_number(source.tree), award_number(answer.tree)),
        )
    )


def bill_name(tree: ET._ElementTree) -> str | None:
    return tree.findtext("{*}Award/{*}BoQ/{*}BoQInfo/{*}Name")


def award_number(tree: ET._ElementTree) -> str | None:
    """The owner's award number, which a takeoff repeats (tgOWN/AwardNo)."""
    return family(tree).findtext("{*}OWN/{*}AwardNo")


def relabel(tree: ET._ElementTree, namespace: str, target: str) -> ET._ElementTree:
    """Copy a document into another phase of the same version."""
    # Renaming the declaration keeps unprefixed xsi:type values resolvable.
    old = str(ET.QName(tree.getroot()).namespace)
    raw = ET.tostring(tree).replace(f'"{old}"'.encode(), f'"{namespace}"'.encode())
    copy = ET.fromstring(raw, ET.XMLParser(no_network=True, resolve_entities=False))
    family(copy.getroottree()).find("{*}DP").text = target  # type: ignore[union-attr]
    return copy.getroottree()


def export(tree: ET._ElementTree, program: str = "bimrails verification") -> None:
    """Enter the exporting program in GAEBInfo (GAEB 3.2 to 3.4 §§11.2.2/12.2.2)."""
    info = tree.find("{*}GAEBInfo")
    assert info is not None
    named = info.find("{*}ProgSystem")
    if named is not None:
        named.text = program
    # The answer's own export run: GAEBInfo/Date is required in every phase.
    date = info.find("{*}Date")
    assert date is not None
    date.text = "2100-01-02" if date.text == "2100-01-01" else "2100-01-01"


def issued_as_requests(files: Path, rows: Sequence[Original]) -> list[Original]:
    """Each X81 as the X83 it is issued as (GAEB 3.1 §4.3, 3.2 to 3.4 §3.3)."""
    found = []
    for row in rows:
        target = select(files, row.version, "83") if row.phase == "81" else None
        if target:
            tree = relabel(row.tree, target.namespace, "83")
            found.append(row._replace(tree=tree, phase="83", xsd=target.xsd))
    return found


def published_pairs(files: Path, inputs: Sequence[Original]) -> Iterator[Pair]:
    rows = list(inputs)
    issued_as = issued_as_requests(files, rows)
    seen = set()
    for kind, phases, answer_phase in ROUTES:
        candidates = [*rows, *issued_as] if kind == "bid" else rows
        for answer in (r for r in rows if r.phase == answer_phase):
            for sources in chains(candidates, phases, answer):
                key = hashlib.sha256(
                    b"".join(ET.tostring(r.tree) for r in (*sources, answer))
                ).hexdigest()
                if key not in seen:
                    seen.add(key)
                    yield pair_of(kind, sources, answer)


def pair_of(kind: str, sources: tuple[Original, ...], answer: Original) -> Pair:
    name = "+".join(f"{r.path.parent.name}-X{r.phase}" for r in sources)
    return Pair(
        kind,
        tuple(r.tree for r in sources),
        answer.tree,
        answer.xsd,
        answer.version,
        f"{kind}-{name}-{answer.path.name}",
    )


def chains(
    rows: Sequence[Original], phases: Sequence[tuple[str, ...]], answer: Original
) -> Iterator[tuple[Original, ...]]:
    """Source chains that end in the latest related export before the answer."""
    if not phases:
        yield ()
        return
    *earlier, last = phases
    candidates = [
        row
        for row in rows
        if row.phase in last
        and related(row, answer)
        and issued(row.tree) <= issued(answer.tree)
    ]
    latest = max((issued(row.tree) for row in candidates), default=None)
    for row in candidates:
        if issued(row.tree) == latest:
            for chain in chains(rows, earlier, row):
                yield (*chain, row)


# Positions and their numbers ---------------------------------------------------


def positions(tree: ET._ElementTree) -> list[ET._Element]:
    return [
        n
        for n in tree.iter("{*}Item", "{*}MarkupItem")
        if n.get("RNoPart") and ET.QName(n.getparent()).localname == "Itemlist"  # type: ignore[arg-type]
    ]


def oz(node: ET._Element) -> tuple[str | None, ...]:
    parts = [a.get("RNoPart") for a in node.iterancestors("{*}BoQCtgy")]
    return (*reversed(parts), node.get("RNoPart"), node.get("RNoIndex"))


def by_number(tree: ET._ElementTree) -> dict[tuple[str | None, ...], ET._Element]:
    return {oz(n): n for n in positions(tree)}


def free_quantity(item: ET._Element) -> bool:
    # GAEB 3.1 tgSubDescr, 3.2–3.4 tgItem: the bidder enters the quantity.
    return any(n.text == "Yes" for n in item.iter("{*}QtyTBD"))


# Mutations ---------------------------------------------------------------------


class Mutation(NamedTuple):
    """A change to an answer, the rule it breaks and the codes it must produce.

    No expected code marks a change the rule permits.
    """

    name: str
    rule: str
    codes: dict[str, frozenset[str]]
    apply: Callable[[Pair, ET._ElementTree, Draw], ET._Element | None]
    anchored: bool = True


def unused(node: ET._Element, draw: Draw) -> str:
    """Draw a sibling number of the same length that no sibling uses."""
    taken = {
        node.get("RNoPart"),
        *(s.get("RNoPart") for s in node.itersiblings()),
        *(s.get("RNoPart") for s in node.itersiblings(preceding=True)),
    }
    width = len(node.get("RNoPart") or "1")
    digits = st.text("0123456789", min_size=width, max_size=width)
    return draw(digits.filter(lambda v: v not in taken and v.strip("0")))


def renumber(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = contracted(answer)
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    node.set("RNoPart", unused(node, draw))
    return node


def contracted(answer: ET._ElementTree) -> list[ET._Element]:
    """Positions outside supplements (GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: the
    contractor can modify a supplement in a confirmation)."""
    return [
        n
        for n in positions(answer)
        if n.find("{*}CONo") is None
        and all(a.find("{*}CONo") is None for a in n.iterancestors("{*}BoQCtgy"))
    ]


def remove(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = [n for n in contracted(answer) if ET.QName(n).localname == "Item"]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    parent = node.getparent()
    assert parent is not None
    parent.remove(node)
    return parent


def add(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = [n for n in contracted(answer) if ET.QName(n).localname == "Item"]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    copy = deepcopy(node)
    copy.set("RNoPart", unused(node, draw))
    copy.attrib.pop("RNoIndex", None)
    if copy.get("ID"):
        copy.set("ID", f"{copy.get('ID')}{draw(st.uuids()).hex}"[:64])
    for inner in copy.iter("*"):
        if inner is not copy and inner.get("ID"):
            inner.set("ID", f"X{draw(st.uuids()).hex}")
    node.addnext(copy)
    return copy


def changed_decimal(text: str) -> str:
    """Change the value of a decimal while keeping its lexical shape."""
    value = Decimal(text)
    step = Decimal(1).scaleb(value.as_tuple().exponent)  # type: ignore[arg-type]
    return str(value + step if value + step != 0 else value - step)


def field(
    path: str, *, keep: Callable[[ET._Element], bool] | None = None
) -> Callable[[Pair, ET._ElementTree, Draw], ET._Element | None]:
    """Change the text of a field the source and answer both carry."""

    def mutate(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
        sources = by_number(pair.sources[0])
        candidates = []
        for node in contracted(answer):
            original = sources.get(oz(node))
            value = node.find(path)
            if (
                original is not None
                and original.find(path) is not None
                and value is not None
                and value.text
                and (keep is None or keep(original))
            ):
                candidates.append(value)
        if not candidates:
            return None
        value = draw(st.sampled_from(candidates))
        assert value.text is not None
        try:
            value.text = changed_decimal(value.text)
        except ArithmeticError:
            value.text = f"{value.text}X" if len(value.text) < 4 else value.text[:-1]
        return value

    return mutate


def header(
    path: str, text: Callable[[str], str] | None = None
) -> Callable[[Pair, ET._ElementTree, Draw], ET._Element | None]:
    """Change a header field the source also carries."""

    def mutate(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
        node = answer.find(path)
        if node is None or node.text is None or pair.sources[0].find(path) is None:
            return None
        node.text = (
            text(node.text)
            if text
            else f"{node.text[:-1]}{'XY'[node.text[-1:] == 'X']}"
        )
        return node

    return mutate


def copied_header(
    pair: Pair, answer: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    if pair.version == "3.1":
        # GAEB 3.1 has no rule on the exporting program in GAEBInfo.
        return None
    info = answer.find("{*}GAEBInfo")
    source = pair.sources[draw(st.integers(0, len(pair.sources) - 1))].find(
        "{*}GAEBInfo"
    )
    assert info is not None
    assert source is not None
    text = ET.tostring(source, with_tail=False).replace(
        str(ET.QName(source).namespace).encode(), str(ET.QName(info).namespace).encode()
    )
    copy = ET.fromstring(text)
    copy.tail = info.tail
    info.getparent().replace(info, copy)  # type: ignore[union-attr]
    return copy


def reference(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = [n for n in answer.iter("{*}WICNo") if n.text]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    node.text = f"{node.text}9"
    return node


def customer(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = [
        n
        for n in answer.iter("{*}Customer", "{*}Costumer")
        if n.text and ET.QName(n.getparent()).localname == "RefItems"  # type: ignore[arg-type]
    ]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    assert node.text is not None
    node.text = f"{node.text[:-1]}{'XY'[node.text[-1:] == 'X']}"
    return node


def unknown_item(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = list(answer.iter("{*}OrderItem"))
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    node.set("ID", f"X{draw(st.uuids()).hex}")
    return node


def order_quantity(
    pair: Pair, answer: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    nodes = [q for q in answer.iter("{*}Qty") if q.text]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    node.text = "0"
    return node


def call_order(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    node = answer.find("{*}Order/{*}OrderInfo/{*}CallOrder")
    if node is None:
        return None
    node.text = "COfromCO"
    return node


def order_term(pair: Pair, answer: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = [
        n
        for item in answer.iter("{*}OrderItem")
        for n in item
        if ET.QName(n).localname in {"ArtNo", "SupplierArtNo", "CatalogArtNo"}
        and n.text
    ]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    assert node.text is not None
    node.text = f"{node.text[:-1]}{'XY'[node.text[-1:] == 'X']}"
    return node


POSITION = {
    "bid": frozenset({"bid.unexpected"}),
    "time bid": frozenset({"time.position"}),
    "time award": frozenset({"time.position"}),
    "measurements": frozenset({"measurement.position"}),
    "confirmation": frozenset({"confirmation.position"}),
}

MUTATIONS = (
    Mutation(
        "renumbered position",
        "the answer keeps each OZ of the source (GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 4.6.19, 5.2, 7.1)",
        {
            **POSITION,
            # GAEB 3.2–3.4 §5.3: a call-off position gets a new OZ.
            "call off": frozenset(),
        },
        renumber,
    ),
    Mutation(
        "removed position",
        "the answer keeps every position (GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 4.6.19, 5.2)",
        {
            "bid": frozenset({"bid.missing"}),
            "time bid": frozenset({"time.position"}),
            "time award": frozenset({"time.position"}),
            "confirmation": frozenset({"confirmation.position"}),
        },
        remove,
        anchored=False,
    ),
    Mutation(
        "added position",
        "the answer adds no position (GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 4.6.19, 5.2, 7.1)",
        POSITION,
        add,
    ),
    Mutation(
        "changed quantity",
        "the answer keeps the quantity (GAEB 3.1 §2.7.5.5 D84, 3.2–3.4 §§4.5.5, 4.6.19, 5.2)",
        {
            "bid": frozenset({"bid.quantity"}),
            "time award": frozenset({"time.quantity"}),
            "confirmation": frozenset({"confirmation.terms"}),
            # GAEB 3.2–3.4 §5.3: the call-off states the required quantity.
            "call off": frozenset(),
        },
        field("{*}Qty", keep=lambda item: not free_quantity(item)),
    ),
    Mutation(
        "changed unit",
        "the answer keeps the unit (GAEB 3.1 §4.3, 3.2–3.4 §§4.6.19, 5.2, 3.3)",
        {
            "bid": frozenset({"bid.unit"}),
            "time award": frozenset({"time.quantity"}),
            "confirmation": frozenset({"confirmation.terms"}),
        },
        field("{*}QU"),
    ),
    Mutation(
        "changed unit price",
        "the contract keeps the agreed price (GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.2)",
        {
            "time award": frozenset({"time.price"}),
            "confirmation": frozenset({"confirmation.terms"}),
        },
        field("{*}UP"),
    ),
    Mutation(
        "changed award key",
        "the bidder returns the award key unchanged (GAEB 3.2–3.4 §4.6.1)",
        {
            "bid": frozenset({"bid.key"}),
            "confirmation": frozenset({"confirmation.terms"}),
        },
        header("{*}Award/{*}AwardInfo/{*}BoQID"),
    ),
    Mutation(
        "changed project",
        "the answer keeps the project (GAEB 3.1 §4.3, 3.2 §4.6.18, 3.3/3.4 §4.6.19, §3.3)",
        {
            "bid": frozenset({"bid.project"}),
            "confirmation": frozenset({"confirmation.terms"}),
        },
        header("{*}PrjInfo/{*}NamePrj"),
    ),
    Mutation(
        "changed currency",
        "the answer keeps the currency (GAEB 3.1 §5.1, 3.2 §§4.6.17–18, 3.3/3.4 §§4.6.18–19)",
        {
            "bid": frozenset({"bid.currency"}),
            "confirmation": frozenset({"confirmation.terms"}),
        },
        header(
            "{*}Award/{*}AwardInfo/{*}Cur", lambda v: "CHF" if v != "CHF" else "EUR"
        ),
    ),
    Mutation(
        "copied GAEBInfo",
        "an export names its own program (GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2)",
        {kind: frozenset({"pair.gaebinfo"}) for kind in CHECKS},
        copied_header,
    ),
    Mutation(
        "changed framework reference",
        "a call-off position names its framework OZ (GAEB 3.2–3.4 §5.3)",
        {"call off": frozenset({"time.reference"})},
        reference,
    ),
    Mutation(
        "changed customer position",
        "the supplier returns the customer positions (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgRefItems)",
        {
            "quotation": frozenset({"order.customer"}),
            "purchase": frozenset({"order.customer"}),
            "order confirmation": frozenset({"order.customer"}),
        },
        customer,
    ),
    Mutation(
        "changed inquiry number",
        "the quotation names the inquiry (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/InquiryNo)",
        {"quotation": frozenset({"order.reference"})},
        header("{*}Order/{*}OrderInfo/{*}InquiryNo"),
    ),
    Mutation(
        "changed order number",
        "the confirmation names the order (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/PartNo)",
        {"order confirmation": frozenset({"order.reference"})},
        header("{*}Order/{*}OrderInfo/{*}PartNo"),
    ),
    Mutation(
        "changed offer number",
        "the order names the quotation (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/OfferNo)",
        {"purchase": frozenset({"order.terms"})},
        header("{*}Order/{*}OrderInfo/{*}OfferNo"),
    ),
    Mutation(
        "unknown order item",
        "an order refers to items of the quotation (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
        {"purchase": frozenset({"order.item"})},
        unknown_item,
    ),
    Mutation(
        "zero order quantity",
        "an order gives a positive quantity (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/Qty)",
        {"purchase": frozenset({"order.quantity"})},
        order_quantity,
    ),
    Mutation(
        "call from a call order",
        "COfromCO needs an X96 call order as source (GAEB 3.2–3.4 §9.1, tgOrderInfo/CallOrder)",
        {"purchase": frozenset({"order.call"})},
        call_order,
    ),
    Mutation(
        "changed article",
        "an order keeps the quoted terms (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem)",
        {"purchase": frozenset({"order.terms"})},
        order_term,
    ),
)


def applicable(kind: str) -> list[Mutation]:
    return [m for m in MUTATIONS if kind in m.codes]


def generated_answer(
    files: Path, version: str, source: ET._ElementTree, draw: Draw
) -> tuple[Pair, str] | None:
    """Build the answer the transfer rule of the source phase prescribes."""
    kind, target = GENERATED[phase(source)]
    # The answer is written in the edition of its source.
    entry = select(files, version, target, source.findtext("{*}GAEBInfo/{*}VersDate"))
    if entry is None:
        return None
    answer = relabel(source, entry.namespace, target)
    export(answer)
    answer_call(kind, answer, draw)
    if kind == "purchase" and not ordered_items(answer):
        return None
    pair = Pair(kind, (source,), answer, entry.xsd, version, kind)
    return pair, kind


ORDERED = ("CO", "COfromOffer", "CreateCOfromOffer")


def answer_call(kind: str, answer: ET._ElementTree, draw: Draw) -> None:
    """Set tgOrderInfo/CallOrder as the answer's phase permits."""
    call = answer.find("{*}Order/{*}OrderInfo/{*}CallOrder")
    if call is None:
        return
    if kind == "quotation" and call.text == "V":
        # tgOrderInfo/CallOrder: V only in X93 and X97.
        call.getparent().remove(call)  # type: ignore[union-attr]
    elif kind == "purchase" and call.text not in ORDERED:
        # GAEB 3.2 to 3.4 §9.1: an order on a quotation is a (call) order of its own.
        call.text = draw(st.sampled_from(ORDERED))


def ordered_items(answer: ET._ElementTree) -> bool:
    """Keep the items an order can place (GAEB 3.2 to 3.4 §9.1): supplied
    items with a positive quantity."""
    for item in list(answer.iter("{*}OrderItem")):
        quantity = item.findtext("{*}Qty")
        if item.findtext("{*}DeliveryChara") == "no supply" or not (
            quantity and Decimal(quantity) > 0
        ):
            item.getparent().remove(item)  # type: ignore[union-attr]
    return next(answer.iter("{*}OrderItem"), None) is not None
