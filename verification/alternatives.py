"""Build X85 alternative and difference bids from an X83 and break their rules.

The answer is built with lxml from the transfer rule of GAEB 3.1 §2.8.2.12,
3.2 §4.6.14 and 3.3/3.4 §4.6.15 with tgAlterBidStatus: every position of the
request keeps its OZ and carries a status. ``Identical`` repeats the position
without its text and, unless the bidder enters it, without its quantity;
``Modified`` repeats it in full; ``N/A`` names it without text, quantity or
prices; ``New`` adds a position under an OZ the request does not use. A
difference bid (3.1/3.2 only) carries the changed positions and the name of
its base offer, which BIMRails writes as an Award/AddText captioned
``Bezugsangebot`` (DECISIONS.md). Each mutation names the rule it breaks and
the finding codes it must produce.
"""

from collections.abc import Callable
from copy import deepcopy
from decimal import Decimal
from functools import cache
from pathlib import Path
from typing import NamedTuple

from foreign import select
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET
from pairs import export, free_quantity, oz, positions, relabel, unused

NAME = "Hauptangebot vom 2100-01-01"
LABEL = "Bezugsangebot"
# GAEB 3.1 §2.8.2.12 and 3.2 §4.6.14 define difference bids; 3.3/3.4 §4.6.15
# only complete alternative bids.
DIFFERENCE = ("3.1", "3.2")
STATUSES = ("Identical", "Modified", "N/A")
TEXTS = ("Text", "OutlineText", "StLNo")
PRICES = ("UP", "UP110", *(f"UPComp{i}" for i in range(1, 7)), "DiscountPcnt", "IT")
MARKUPS = ("ITMarkup", "Markup", "DiscountPcnt", "IT")
# Children of tgItem that follow Qty, in schema order (all versions).
AFTER_QTY = ("QU",)
# Children of tgItem that follow Description, in schema order.
AFTER_DESCRIPTION = ("BidComm", "SumDescr", "SubDescr", "Product")
AFTER_STATUS = ("QtyDeterm",)


class Answer(NamedTuple):
    """The request in the answer's namespace, the answer built from it and the
    drawn status per OZ."""

    source: ET._ElementTree
    tree: ET._ElementTree
    xsd: Path
    version: str
    difference: bool
    statuses: dict[tuple[str | None, ...], str]


def local(node: ET._Element) -> str:
    return ET.QName(node).localname


def insert_before(
    node: ET._Element, child: ET._Element, names: tuple[str, ...]
) -> None:
    """Insert a child before the first sibling of the given names, else append."""
    for existing in node:
        if local(existing) in names:
            existing.addprevious(child)
            return
    node.append(child)


def element(parent: ET._Element, name: str, text: str | None = None) -> ET._Element:
    namespace = ET.QName(parent).namespace
    node = ET.Element(f"{{{namespace}}}{name}")
    node.text = text
    return node


def drop(node: ET._Element, names: tuple[str, ...]) -> None:
    for child in list(node):
        if local(child) in names:
            node.remove(child)


def texts(item: ET._Element) -> bool:
    description = item.find("{*}Description")
    return description is not None and any(
        local(n) in TEXTS for n in description.iter("*")
    )


def quantity(draw: Draw) -> str:
    return str(draw(st.decimals(Decimal("0.001"), Decimal("9999.999"), places=3)))


def entered(item: ET._Element, draw: Draw) -> None:
    """The bidder enters a free quantity (3.2-3.4 tgItem/QtyTBD)."""
    for marker in item.iter("{*}QtyTBD"):
        parent = marker.getparent()
        assert parent is not None
        parent.remove(marker)
    if item.find("{*}Qty") is None:
        insert_before(item, element(item, "Qty", quantity(draw)), AFTER_QTY)


def set_status(item: ET._Element, status: str) -> None:
    drop(item, ("AlterBidStatus",))
    node = element(item, "AlterBidStatus", status)
    if local(item) == "Item":
        insert_before(item, node, AFTER_STATUS)
    else:
        item.append(node)


def reduced(description: ET._Element) -> ET._Element | None:
    """The description of an X84 answer: only the bidder's text complements
    (GAEB 3.3/3.4 §4.6.15 "analog X84"; publisher X84 files carry them in
    CompleteText/DetailTxt)."""
    copy = deepcopy(description)
    complete = copy.find("{*}CompleteText")
    if complete is None:
        return None
    marks = [
        deepcopy(n)
        for n in complete.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder"
    ]
    if not marks:
        return None
    for child in list(copy):
        if child is not complete:
            copy.remove(child)
    for child in list(complete):
        if local(child) not in {"DetailTxt", "ComplTSB"}:
            complete.remove(child)
    detail = complete.find("{*}DetailTxt")
    assert detail is not None
    for child in list(detail):
        detail.remove(child)
    detail.extend(marks)
    return copy


def priced(item: ET._Element, labels: list[int], draw: Draw) -> None:
    """The bidder's unit price, broken down where UPBkdn asks for it
    (3.2 §4.6.4, 3.3/3.4 §4.6.5, tgItem/UPBkdn)."""
    if item.find("{*}UP") is not None:
        return
    parts: list[ET._Element] = []
    if item.findtext("{*}UPBkdn") == "Yes" and labels:
        values = [draw(st.decimals(0, 9999, places=3)) for _ in labels]
        parts = [
            element(item, f"UPComp{i}", str(v))
            for i, v in zip(labels, values, strict=True)
        ]
        price = sum(values, Decimal(0))
    else:
        price = draw(st.decimals(0, 99999, places=3))
    after = ("DiscountPcnt", "IT", "VAT", "PriceInfo", "TimeQu", "Description")
    insert_before(item, element(item, "UP", str(price)), (*after, *AFTER_DESCRIPTION))
    for part in reversed(parts):
        item.find("{*}UP").addnext(part)  # type: ignore[union-attr]


def components(tree: ET._ElementTree) -> list[int]:
    """The unit price components the bill names (tgBoQInfo/LblUPComp1-6)."""
    info = tree.find("{*}Award/{*}BoQ/{*}BoQInfo")
    if info is None:
        return []
    return [i for i in range(1, 7) if info.find(f"{{*}}LblUPComp{i}") is not None]


def shortened(item: ET._Element, status: str) -> None:
    """Identical keeps only the bidder's complements of the text, N/A none."""
    description = item.find("{*}Description")
    if status in {"Identical", "N/A"} and description is not None:
        kept = reduced(description) if status == "Identical" else None
        if kept is None:
            item.remove(description)
        else:
            item.replace(description, kept)


def apply_status(
    item: ET._Element, status: str, labels: list[int], draw: Draw, *, free: bool
) -> None:
    """Write a position as its status prescribes (§4.6.15, tgAlterBidStatus)."""
    if local(item) != "Item":
        if status == "N/A":
            drop(item, MARKUPS)
    else:
        shortened(item, status)
        if status == "N/A" or (status == "Identical" and not free):
            drop(item, ("Qty", "QtySplit", "QtyTBD"))
        if status == "N/A":
            drop(item, PRICES)
        else:
            if free:
                entered(item, draw)
            priced(item, labels, draw)
    set_status(item, status)


def fresh_ids(node: ET._Element, draw: Draw) -> None:
    for inner in node.iter("*"):
        if inner.get("ID"):
            inner.set("ID", f"X{draw(st.uuids()).hex}")


def new_position(item: ET._Element, draw: Draw) -> ET._Element:
    """A position the bidder adds under an OZ the request does not use."""
    copy = deepcopy(item)
    copy.set("RNoPart", unused(item, draw))
    copy.attrib.pop("RNoIndex", None)
    fresh_ids(copy, draw)
    set_status(copy, "New")
    item.addnext(copy)
    return copy


def prune(tree: ET._ElementTree) -> None:
    """Remove categories left without positions."""
    changed = True
    while changed:
        changed = False
        for category in list(tree.iter("{*}BoQCtgy")):
            if next(category.iter("{*}Item", "{*}MarkupItem"), None) is None:
                parent = category.getparent()
                assert parent is not None
                parent.remove(category)
                changed = True


def base_offer(tree: ET._ElementTree, name: str) -> ET._Element:
    """The name of the base offer as Award/AddText (DECISIONS.md)."""
    award = tree.find("{*}Award")
    assert award is not None
    text = element(award, "AddText")
    outline = element(text, "OutlineAddText")
    detail = element(text, "DetailAddText")
    for holder, value in ((outline, LABEL), (detail, name)):
        if value:
            holder.append(element(holder, "span", value))
    text.extend((outline, detail))
    insert_before(award, text, ("BoQ", "WgChange"))
    return text


@cache
def defined(xsd: Path, type_name: str) -> frozenset[str]:
    """The children the answer's schema defines for a header type."""
    schema = ET.parse(xsd)
    found = schema.xpath(
        "//xs:complexType[@name=$name]//xs:element/@name",
        namespaces={"xs": "http://www.w3.org/2001/XMLSchema"},
        name=type_name,
    )
    return frozenset(str(n) for n in found)


def header(tree: ET._ElementTree, xsd: Path) -> None:
    """Keep the award data X85 defines: the owner's opening data, contract
    number and OWN block of the request have no place in a bid (X85 tgAward,
    tgAwardInfo)."""
    for path, type_name in (
        ("{*}Award", "tgAward"),
        ("{*}Award/{*}AwardInfo", "tgAwardInfo"),
    ):
        node = tree.find(path)
        if node is not None:
            names = defined(xsd, type_name)
            for child in list(node):
                if isinstance(child.tag, str) and local(child) not in names:
                    node.remove(child)


def build(
    files: Path,
    version: str,
    source: ET._ElementTree,
    draw: Draw,
    *,
    difference: bool,
) -> Answer | None:
    """The X85 a bidder returns on the X83 (GAEB 3.2 §4.6.14, 3.3/3.4 §4.6.15)."""
    entry = select(files, version, "85", source.findtext("{*}GAEBInfo/{*}VersDate"))
    if entry is None:
        return None
    tree = relabel(source, entry.namespace, "85")
    export(tree)
    header(tree, entry.xsd)
    requested = {oz(n): free_quantity(n) for n in positions(source)}
    items = positions(tree)
    if not items:
        return None
    statuses = {}
    labels = components(tree)
    kept = (
        set(draw(st.sets(st.sampled_from(range(len(items))), min_size=1)))
        if difference
        else set(range(len(items)))
    )
    # A new OZ is one the request does not use, so it is drawn before a
    # difference bid leaves positions out.
    if draw(st.booleans()):
        added = new_position(items[draw(st.sampled_from(sorted(kept)))], draw)
        if free_quantity(added):
            entered(added, draw)
        if local(added) == "Item":
            priced(added, labels, draw)
        statuses[oz(added)] = "New"
    for index, item in enumerate(items):
        if index not in kept:
            parent = item.getparent()
            assert parent is not None
            parent.remove(item)
            continue
        status = draw(st.sampled_from(STATUSES))
        apply_status(item, status, labels, draw, free=requested[oz(item)])
        statuses[oz(item)] = status
    if difference:
        prune(tree)
        base_offer(tree, NAME)
    request = relabel(source, entry.namespace, "85")
    return Answer(request, tree, entry.xsd, version, difference, statuses)


# Mutations ---------------------------------------------------------------------


class Mutation(NamedTuple):
    """A change to an answer, the rule it breaks and the codes it must produce.

    The first code is reported at the changed position; no code marks a
    change the rule permits.
    """

    name: str
    rule: str
    codes: tuple[str, ...]
    apply: Callable[[Answer, ET._ElementTree, Draw], ET._Element | None]
    anchored: bool = True
    difference: bool | None = None


def having(
    answer: Answer, tree: ET._ElementTree, statuses: tuple[str, ...]
) -> list[ET._Element]:
    return [n for n in positions(tree) if answer.statuses.get(oz(n)) in statuses]


def original(answer: Answer, item: ET._Element) -> ET._Element:
    return next(n for n in positions(answer.source) if oz(n) == oz(item))


def restore_text(node: ET._Element, source: ET._Element) -> None:
    """Repeat the full description of the requested position."""
    description = source.find("{*}Description")
    assert description is not None
    drop(node, ("Description",))
    insert_before(node, deepcopy(description), (*AFTER_DESCRIPTION, "AlterBidStatus"))


def fixed(item: ET._Element) -> bool:
    return item.find("{*}Qty") is not None and not free_quantity(item)


def full_identical(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    """An identical position repeats its text or fixed quantity."""
    nodes = [
        n
        for n in having(answer, tree, ("Identical",))
        if local(n) == "Item"
        and (texts(original(answer, n)) or fixed(original(answer, n)))
    ]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    source = original(answer, node)
    if texts(source) and (not fixed(source) or draw(st.booleans())):
        restore_text(node, source)
    else:
        drop(node, ("Qty", "QtySplit"))
        insert_before(node, deepcopy(source.find("{*}Qty")), AFTER_QTY)  # type: ignore[arg-type]
    return node


def valued_omission(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    """An omitted position carries a text, quantity or price."""
    nodes = [n for n in having(answer, tree, ("N/A",)) if local(n) == "Item"]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    source = original(answer, node)
    kinds = ["Qty", "UP"] + (["Description"] if texts(source) else [])
    kind = draw(st.sampled_from(kinds))
    if kind == "Description":
        restore_text(node, source)
    elif kind == "Qty":
        insert_before(node, element(node, "Qty", quantity(draw)), AFTER_QTY)
    else:
        priced(node, [], draw)
    return node


def requested_as_new(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    nodes = having(answer, tree, STATUSES)
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    set_status(node, "New")
    return node


def unknown_number(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    nodes = having(answer, tree, STATUSES)
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    # A difference bid leaves requested OZ out; the new one is not among them.
    requested = {oz(n) for n in positions(answer.source)}
    prefix = oz(node)[:-2]
    width = len(node.get("RNoPart") or "1")
    digits = st.text("0123456789", min_size=width, max_size=width)
    node.attrib.pop("RNoIndex", None)
    node.set(
        "RNoPart",
        draw(
            digits.filter(
                lambda v: (
                    v.strip("0") != ""
                    and (*prefix, v, None) not in requested
                    and all(v != s.get("RNoPart") for s in node.itersiblings())
                    and all(
                        v != s.get("RNoPart") for s in node.itersiblings(preceding=True)
                    )
                )
            )
        ),
    )
    return node


def duplicate(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = having(answer, tree, STATUSES)
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    copy = deepcopy(node)
    fresh_ids(copy, draw)
    node.addnext(copy)
    return copy


def missing(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    nodes = having(answer, tree, STATUSES)
    # A difference bid keeps at least one position.
    if not nodes or (answer.difference and len(positions(tree)) < 2):
        return None
    node = draw(st.sampled_from(nodes))
    parent = node.getparent()
    assert parent is not None
    parent.remove(node)
    return parent


def emptied(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    for node in positions(tree):
        parent = node.getparent()
        assert parent is not None
        parent.remove(node)
    return tree.find("{*}Award")


def changed_modified(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    """A modified position may change its quantity (§4.6.15)."""
    nodes = [
        n
        for n in having(answer, tree, ("Modified",))
        if local(n) == "Item" and n.find("{*}Qty") is not None
    ]
    if not nodes:
        return None
    node = draw(st.sampled_from(nodes))
    qty = node.find("{*}Qty")
    assert qty is not None
    qty.text = quantity(draw)
    return node


def unnamed(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    award = tree.find("{*}Award")
    assert award is not None
    for text in award.findall("{*}AddText"):
        if "".join(text.find("{*}OutlineAddText").itertext()).strip() == LABEL:  # type: ignore[union-attr]
            award.remove(text)
    return award


def renamed(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    award = tree.find("{*}Award")
    assert award is not None
    unnamed(answer, tree, draw)
    other = draw(st.sampled_from(["", f"{NAME} (2)", "Nebenangebot"]))
    return base_offer(tree, other).find("{*}DetailAddText")


def ambiguous(answer: Answer, tree: ET._ElementTree, draw: Draw) -> ET._Element | None:
    return base_offer(tree, NAME).find("{*}DetailAddText")


def named_complete(
    answer: Answer, tree: ET._ElementTree, draw: Draw
) -> ET._Element | None:
    if answer.version in DIFFERENCE:
        return None
    return base_offer(tree, NAME).find("{*}DetailAddText")


SOURCE = "GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15, tgAlterBidStatus"

MUTATIONS = (
    Mutation(
        "full identical position",
        f"Identical repeats neither text nor fixed quantity ({SOURCE})",
        ("alternative.content",),
        full_identical,
    ),
    Mutation(
        "valued omission",
        f"N/A carries no text, quantity or price ({SOURCE})",
        ("alternative.content",),
        valued_omission,
    ),
    Mutation(
        "requested position as new",
        f"New only for an OZ the request does not use ({SOURCE})",
        ("alternative.new",),
        requested_as_new,
    ),
    Mutation(
        "unknown OZ",
        f"an OZ outside the request needs New ({SOURCE})",
        ("alternative.unexpected",),
        unknown_number,
    ),
    Mutation(
        "duplicate OZ",
        f"each OZ appears once ({SOURCE})",
        ("alternative.duplicate",),
        duplicate,
    ),
    Mutation(
        "missing position",
        f"a complete alternative bid repeats every OZ ({SOURCE})",
        ("alternative.missing",),
        missing,
        anchored=False,
        difference=False,
    ),
    Mutation(
        "empty difference bid",
        f"a difference bid names at least one position ({SOURCE})",
        ("alternative.missing",),
        emptied,
        anchored=False,
        difference=True,
    ),
    Mutation(
        "changed modified position",
        f"Modified repeats the position with the bidder's changes ({SOURCE})",
        (),
        changed_modified,
    ),
    Mutation(
        "omitted position in a difference bid",
        f"a difference bid carries only the changed positions ({SOURCE})",
        (),
        missing,
        difference=True,
    ),
    Mutation(
        "unnamed base offer",
        f"a difference bid names its base offer ({SOURCE})",
        ("alternative.reference",),
        unnamed,
        anchored=False,
        difference=True,
    ),
    Mutation(
        "other base offer",
        f"a difference bid names the expected base offer ({SOURCE})",
        ("alternative.reference",),
        renamed,
        difference=True,
    ),
    Mutation(
        "ambiguous base offer",
        f"a difference bid names one base offer ({SOURCE})",
        ("alternative.reference",),
        ambiguous,
        difference=True,
    ),
    Mutation(
        "named complete offer",
        "3.3/3.4 §4.6.15 permit only complete alternative bids",
        ("alternative.reference",),
        named_complete,
        difference=False,
    ),
)


def applicable(answer: Answer) -> list[Mutation]:
    return [
        m
        for m in MUTATIONS
        if m.difference is None or m.difference == answer.difference
    ]
