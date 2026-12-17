"""Targeted violations of the business rules, derived from the rule texts.

Each case names the registered rule code, the elements where the violation can
be applied (sites), and a mutation that breaks exactly what the rule text of
the Fachdokumentation demands. The mutation returns the anchor: the object the
rule text speaks about (an Item, a BoQCtgy, Totals, ...). The finding must lie
within the anchor's lines. Mutations use only schema knowledge from the
official XSD (child order, minimal content, value spaces) and never the
library under test.
"""

from collections.abc import Callable, Iterator
from copy import deepcopy
from dataclasses import dataclass, field
from decimal import Decimal, InvalidOperation
from functools import cache
from itertools import count
from pathlib import Path
from typing import Any

import check
import xmlschema
from generate import Builder, Draw, Options
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry

Node = ET._Element
Sites = Callable[[Node], list[Node]]


@cache
def model(xsd: Path) -> xmlschema.XMLSchema10:
    return xmlschema.XMLSchema10(xsd, validation="lax", allow="local")


def first(options: Options) -> str:
    return check.first(options)


@dataclass
class Context:
    """A document under mutation with the XSD of its phase."""

    row: Entry
    draw: Draw
    ids: Iterator[int] = field(default_factory=lambda: count(1))

    @property
    def schema(self) -> xmlschema.XMLSchema10:
        return model(self.row.xsd)

    # xmlschema declarations are untyped; Any keeps their attributes usable.
    def decl(self, node: Node) -> Any:  # noqa: ANN401
        """The XSD element declaration of an instance element."""
        steps = [node, *node.iterancestors()][::-1]
        decl = self.schema.elements["GAEB"]
        for step in steps[1:]:
            decl = self.child_decl(decl, ET.QName(step).localname)
        return decl

    @staticmethod
    def child_decl(decl: Any, name: str) -> Any:  # noqa: ANN401
        content = decl.type.content
        if (
            content is None
            or decl.type.is_simple()
            or not hasattr(content, "iter_elements")
        ):
            raise LookupError(name)
        for child in content.iter_elements():
            if child.local_name == name:
                return child
        raise LookupError(name)

    def allows(self, parent: Node, name: str) -> bool:
        """Whether the XSD lets the parent hold the child; maxOccurs 0 forbids it."""
        try:
            decl = self.child_decl(self.decl(parent), name)
        except LookupError:
            return False
        return decl.max_occurs != 0

    def pick(self, options: Options) -> str:
        """The first enumerated value, or a value drawn from a facet strategy."""
        if isinstance(options, st.SearchStrategy):
            return str(self.draw(options))
        return str(options[0])

    def build(self, parent: Node, name: str) -> Node:
        """A minimal instance of a child declaration, values from the XSD."""
        decl = self.child_decl(self.decl(parent), name)
        builder = Builder(self.row, self.pick)
        builder.ids = (f"v{n}" for n in self.ids)
        return builder.node(decl)

    def insert(self, parent: Node, child: Node) -> Node:
        """Insert in the order of the parent's content model."""
        order = [e.local_name for e in self.decl(parent).type.content.iter_elements()]
        name = ET.QName(child).localname
        rank = order.index(name)
        for sibling in parent:
            if not isinstance(sibling.tag, str):
                continue
            other = ET.QName(sibling).localname
            if other in order and order.index(other) > rank:
                sibling.addprevious(child)
                return child
        parent.append(child)
        return child

    def ensure(self, parent: Node, name: str, text: str | None = None) -> Node:
        node = kid(parent, name)
        if node is None:
            node = self.insert(parent, self.build(parent, name))
        if text is not None:
            node.text = text
        return node

    def fresh_ids(self, node: Node) -> None:
        for element in node.iter("*"):
            if element.get("ID") is not None:
                element.set("ID", f"m{next(self.ids)}")

    def enum(self, node: Node) -> list[str]:
        t = self.decl(node).type
        return [str(v) for v in t.enumeration or ()]


def local(node: Node | None) -> str:
    return "" if node is None else ET.QName(node).localname


def kid(node: Node | None, name: str) -> Node | None:
    if node is None:
        return None
    return next((c for c in node if isinstance(c.tag, str) and local(c) == name), None)


def parent(node: Node) -> Node:
    found = node.getparent()
    assert found is not None
    return found


def text(node: Node | None) -> str:
    return "" if node is None or node.text is None else node.text


def kids(node: Node, name: str) -> list[Node]:
    return [c for c in node if isinstance(c.tag, str) and local(c) == name]


def find(root: Node, name: str) -> list[Node]:
    return list(root.iter("{*}" + name))


def number(node: Node | None) -> Decimal | None:
    if node is None or node.text is None:
        return None
    try:
        return Decimal(node.text.strip())
    except InvalidOperation:
        return None


def remove(node: Node) -> None:
    parent = node.getparent()
    assert parent is not None
    parent.remove(node)


def items(root: Node) -> list[Node]:
    return [
        n
        for n in root.iter("{*}Item")
        if n.getparent() is not None and local(n.getparent()) == "Itemlist"
    ]


def fresh(node: Node) -> Node:
    """A copy without source lines: it has no location in the twin."""
    copy = deepcopy(node)
    copy.tail = node.tail
    for element in copy.iter():
        # lxml allows resetting the line; its stubs declare it read-only.
        element.sourceline = 0  # ty: ignore[invalid-assignment]
    return copy


def bump(value: Decimal) -> str:
    """A different value of the same shape: add one unit in the last place."""
    exponent = value.as_tuple().exponent
    step = Decimal(1).scaleb(exponent if isinstance(exponent, int) else 0)
    return str(value + step)


def lump(item: Node) -> bool:
    return text(kid(item, "LumpSumItem")) == "Yes"


def has(name: str) -> Callable[[Node], bool]:
    return lambda n: kid(n, name) is not None


@dataclass(frozen=True)
class Case:
    """One registered rule code with a violation derived from its text."""

    code: str
    sites: Sites
    mutate: Callable[[Context, Node], Node | None]
    # Rules that the same change necessarily violates as well.
    also: frozenset[str] = frozenset()


CASES: dict[str, Case] = {}


def case(
    code: str, sites: Sites, *, also: tuple[str, ...] = ()
) -> Callable[
    [Callable[[Context, Node], Node | None]], Callable[[Context, Node], Node | None]
]:
    def register(
        f: Callable[[Context, Node], Node | None],
    ) -> Callable[[Context, Node], Node | None]:
        assert code not in CASES, code
        CASES[code] = Case(code, sites, f, frozenset(also))
        return f

    return register


def item_sites(*required: str, without: tuple[str, ...] = ()) -> Sites:
    def sites(root: Node) -> list[Node]:
        return [
            i
            for i in items(root)
            if all(kid(i, r) is not None for r in required)
            and all(kid(i, w) is None for w in without)
        ]

    return sites


# --- Items: §5.4/§11.2.4/§11.2.3/§12.2.3 Item rules and §4.5, §4.6 -------


@case(
    "item.free-quantity",
    item_sites("Qty", without=("QtySplit",)),
    also=("item.lump-free",),
)
def free_quantity(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.6.11: with a free quantity the issuer must not state the quantity.
    if not ctx.allows(item, "QtyTBD"):
        return None
    ctx.ensure(item, "QtyTBD", "Yes")
    return item


@case("item.free-split", item_sites("QtySplit", without=("QtyTBD",)))
def free_split(ctx: Context, item: Node) -> Node | None:
    # Item 5: QtySplit must not exist when QtyTBD exists. Without Qty in X83.
    if not ctx.allows(item, "QtyTBD"):
        return None
    ctx.ensure(item, "QtyTBD", "Yes")
    if ctx.row.phase == "83" and (qty := kid(item, "Qty")) is not None:
        remove(qty)
    return item


@case("item.split-total", item_sites("Qty", "QtySplit"))
def split_total(ctx: Context, item: Node) -> Node | None:
    # Item 6: the allocated parts must add up to the item quantity.
    part = kid(kids(item, "QtySplit")[0], "Qty")
    value = number(part)
    if part is None or value is None:
        return None
    part.text = bump(value)
    return item


@case(
    "item.lump-free",
    item_sites("LumpSumItem", without=("QtySplit",)),
    also=("item.free-quantity",),
)
def lump_free(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.5.5: a lump sum with a free quantity is not allowed.
    if not lump(item) or not ctx.allows(item, "QtyTBD"):
        return None
    ctx.ensure(item, "QtyTBD", "Yes")
    return item


@case(
    "item.lump-quantity",
    item_sites("LumpSumItem", "Qty", without=("QtySplit",)),
    also=("item.total",),
)
def lump_quantity(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.5.1: the quantity of a lump sum is one.
    if not lump(item):
        return None
    ctx.ensure(item, "Qty", "2.000")
    return item


@case(
    "item.lump-invoice",
    items,
    also=("invoice.amount", "invoice.total", "measurement.total"),
)
def lump_invoice(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.5.1: a billed lump sum cannot exceed the whole lump sum.
    # X89 states the billed quantity in QtyDeterm/Qty.
    ctx.ensure(item, "LumpSumItem", "Yes")
    if (unit := kid(item, "QU")) is not None:
        unit.text = "psch"
    if ctx.allows(item, "Qty"):
        ctx.ensure(item, "Qty", "2.000")
    elif ctx.allows(item, "QtyDeterm"):
        ctx.ensure(ctx.ensure(item, "QtyDeterm"), "Qty", "2.000")
    else:
        return None
    return item


@case("item.lump-unit", item_sites("LumpSumItem", "QU"))
def lump_unit(ctx: Context, item: Node) -> Node | None:
    # 3.1 §2.7.5.1: the unit of a lump sum is psch, PSCH or Psch.
    if not lump(item):
        return None
    ctx.ensure(item, "QU", "Stk")
    return item


@case(
    "item.lump-provisional",
    item_sites("LumpSumItem", without=("QtySplit",)),
    also=("bill.provisional-total",),
)
def lump_provisional(ctx: Context, item: Node) -> Node | None:
    # 3.1 §2.7.5.1: a provisional lump sum without total needs Qty = 1.
    if not lump(item) or not ctx.allows(item, "Provis"):
        return None
    ctx.ensure(item, "Provis", "WithoutTotal")
    if (qty := kid(item, "Qty")) is not None:
        remove(qty)
    return item


@case("item.not-offered", item_sites("UP"))
def not_offered(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.6.4: a position that is not offered carries no unit price.
    if not ctx.allows(item, "NotOffered"):
        return None
    ctx.ensure(item, "NotOffered", "Yes")
    return item


@case("item.offer-missing", item_sites("UP", without=("NotOffered",)))
def offer_missing(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.6.4: an offer is a price or the mark NotOffered.
    up = kid(item, "UP")
    assert up is not None
    remove(up)
    for name in ("IT", *(f"UPComp{i}" for i in range(1, 7))):
        if (part := kid(item, name)) is not None:
            remove(part)
    return item


@case("item.price-components", item_sites("UP", "UPComp1"), also=("item.total",))
def price_components(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.6.5: the components add up to the unit price.
    up = kid(item, "UP")
    value = number(up)
    if up is None or value is None:
        return None
    up.text = bump(value)
    return item


@case("item.total", item_sites("IT", "UP", "Qty"))
def item_total(ctx: Context, item: Node) -> Node | None:
    # 3.4 §2.1.2: the price of a position is quantity times unit price.
    it = kid(item, "IT")
    value = number(it)
    if it is None or value is None:
        return None
    it.text = str(value + Decimal("1.00"))
    return it


@case(
    "item.quantity",
    item_sites("Qty", without=("QtyTBD", "LumpSumItem", "QtySplit")),
    also=("item.total",),
)
def item_quantity(ctx: Context, item: Node) -> Node | None:
    # Item 2: Qty may only be omitted with QtyTBD or LumpSumItem.
    qty = kid(item, "Qty")
    assert qty is not None
    remove(qty)
    return item


@case(
    "item.unit",
    item_sites("QU"),
    also=("ref.repetition", "ref.use-unit", "item.lump-unit"),
)
def item_unit(ctx: Context, item: Node) -> Node | None:
    # Item 7: QU may only be omitted in X84.
    qu = kid(item, "QU")
    assert qu is not None
    remove(qu)
    return item


@case("item.description", item_sites("Description"))
def item_description(ctx: Context, item: Node) -> Node | None:
    # Item 7: Description may only be omitted in X84.
    description = kid(item, "Description")
    assert description is not None
    remove(description)
    return item


@case("item.sub-description", item_sites("SumDescr", "SubDescr", without=("RefRNo",)))
def sub_description(ctx: Context, item: Node) -> Node | None:
    # Item 9: a lead description requires sub-descriptions. An X85 states
    # only the changed (alternative) positions in full.
    if ctx.row.phase == "85":
        return None
    for part in kids(item, "SubDescr"):
        remove(part)
    lead = kid(item, "SumDescr")
    assert lead is not None
    lead.text = "Yes"  # tgYesNo: the item is a lead description
    return item


@case(
    "item.supplement-number",
    lambda root: [i for i in items(root) if kid(i, "CONo") is None],
)
def supplement_number(ctx: Context, item: Node) -> Node | None:
    # Item 8, 3.4 §4.6.3: a supplement position carries its supplement number.
    category = next((a for a in item.iterancestors() if local(a) == "BoQCtgy"), None)
    if category is None or not ctx.allows(category, "CONo"):
        return None
    ctx.ensure(category, "CONo", "1")
    if ctx.allows(category, "COStatus") and kid(category, "COStatus") is None:
        ctx.ensure(category, "COStatus")
    return item


STATUS = {"83": "Filed", "84": "Offered"}


@case("item.change-status", items)
def change_status(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.6.3: X83 supplements are Filed, X84 Offered, X86 decided.
    if not ctx.allows(item, "CONo") or not ctx.allows(item, "COStatus"):
        return None
    ctx.ensure(item, "CONo", "1")  # tgCONo: a positive supplement number
    status = ctx.ensure(item, "COStatus")
    wrong = {"83": "Offered", "84": "Filed", "86": "Filed"}.get(ctx.row.phase)
    if wrong is None or wrong not in ctx.enum(status):
        return None
    status.text = wrong
    return item


@case("item.sub-number", item_sites("SubDescr", without=("RefRNo",)))
def sub_number(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.4.2: sub-descriptions are numbered from one without gaps.
    no = kid(kids(item, "SubDescr")[0], "SubDNo")
    if no is None:
        return None
    no.text = str(len(kids(item, "SubDescr")) + 1)
    return item


# --- OZ: 3.4 §4.2.1 and BoQInfo/BoQBkdn rules of the rule tables ----------


def breakdowns(root: Node) -> list[Node]:
    return [
        info
        for info in find(root, "BoQInfo")
        if any(kid(b, "Type") is not None for b in kids(info, "BoQBkdn"))
    ]


def levels(info: Node) -> list[tuple[Node, str]]:
    return [
        (b, text(kid(b, "Type")))
        for b in kids(info, "BoQBkdn")
        if kid(b, "Type") is not None
    ]


def of_type(info: Node, kind: str) -> list[Node]:
    return [b for b, t in levels(info) if t == kind]


def with_items(root: Node) -> list[Node]:
    return [info for info in breakdowns(root) if of_type(info, "Item")]


@case("oz.width", with_items, also=("oz.position-width", "oz.position-characters"))
def oz_width(ctx: Context, info: Node) -> Node | None:
    # BoQInfo 2: all parts of the OZ together have at most 14 characters.
    level = of_type(info, "Item")[0]
    total = sum(int(text(kid(b, "Length")) or 0) for b, _ in levels(info))
    length = kid(level, "Length")
    assert length is not None
    length.text = str(int(length.text or 0) + 15 - total)
    return info


@case(
    "oz.lot",
    lambda root: [i for i in with_items(root) if of_type(i, "BoQLevel")],
    also=("oz.category-characters", "oz.depth"),
)
def oz_lot(ctx: Context, info: Node) -> Node | None:
    # BoQInfo 3: a lot occupies the first level only.
    level = of_type(info, "BoQLevel")[-1]
    if levels(info)[0][0] is level:
        return None
    kind = kid(level, "Type")
    assert kind is not None
    kind.text = "Lot"
    if (label := kid(level, "LblBoQBkdn")) is not None:
        remove(label)
    return info


@case("oz.item", with_items, also=("oz.depth", "oz.index", "oz.width"))
def oz_item(ctx: Context, info: Node) -> Node | None:
    # BoQInfo 5: exactly one item level, after all hierarchy levels.
    level = deepcopy(of_type(info, "Item")[0])
    level.tail = None
    of_type(info, "Item")[0].addnext(level)
    return info


@case(
    "oz.index",
    lambda root: [i for i in with_items(root) if of_type(i, "Index")],
    also=("oz.width", "oz.position-index"),
)
def oz_index(ctx: Context, info: Node) -> Node | None:
    # BoQBkdn 2: an index has the length one.
    length = kid(of_type(info, "Index")[0], "Length")
    assert length is not None
    length.text = "2"
    return info


@case(
    "oz.index-numeric",
    lambda root: [i for i in with_items(root) if of_type(i, "Index")],
    also=("oz.position-index",),
)
def oz_index_numeric(ctx: Context, info: Node) -> Node | None:
    # 3.2–3.4 §4.2.1: the index is alphanumeric.
    ctx.ensure(of_type(info, "Index")[0], "Num", "Yes")
    return info


@case(
    "oz.index-alignment",
    lambda root: [i for i in with_items(root) if of_type(i, "Index")],
)
def oz_index_alignment(ctx: Context, info: Node) -> Node | None:
    # 3.2 §4.2.1: the index is left-aligned.
    level = of_type(info, "Index")[0]
    if not ctx.allows(level, "Alignment"):
        return None
    ctx.ensure(level, "Alignment", "right")
    return info


@case(
    "oz.depth",
    lambda root: [i for i in with_items(root) if of_type(i, "BoQLevel")],
    also=(
        "oz.width",
        "oz.category-width",
        "oz.category-characters",
        "oz.category-digits",
        "oz.order",
        "oz.duplicate",
        "oz.category-duplicate",
        "oz.category-zero",
        "oz.leading-zero",
    ),
)
def oz_depth(ctx: Context, info: Node) -> Node | None:
    # BoQInfo 1: each hierarchy level used is declared exactly once.
    # The deeper categories of the bill no longer have a declared level.
    remove(of_type(info, "BoQLevel")[-1])
    return info.getparent()


def categories(root: Node) -> list[Node]:
    return [c for c in root.iter("{*}BoQCtgy") if c.get("RNoPart")]


def category_level(category: Node) -> Node | None:
    """The BoQBkdn of a category: its depth among the hierarchy levels."""
    boq = next((a for a in category.iterancestors() if local(a) == "BoQ"), None)
    info = kid(boq, "BoQInfo") if boq is not None else None
    if info is None:
        return None
    depth = sum(1 for a in category.iterancestors() if local(a) == "BoQCtgy")
    hierarchy = [b for b, t in levels(info) if t in ("Lot", "BoQLevel")]
    return hierarchy[depth] if depth < len(hierarchy) else None


def level_value(level: Node, name: str) -> str | None:
    node = kid(level, name)
    return None if node is None or node.text is None else node.text.strip()


def numeric(level: Node) -> bool:
    return level_value(level, "Num") == "Yes"


def width(level: Node) -> int:
    return int(level_value(level, "Length") or 0)


def numbered(kind: Callable[[Node], bool]) -> Sites:
    return lambda root: [
        c
        for c in categories(root)
        if (level := category_level(c)) is not None and kind(level)
    ]


@case(
    "oz.category-width", numbered(lambda lv: True), also=("oz.order", "oz.leading-zero")
)
def category_width(ctx: Context, category: Node) -> Node | None:
    # 3.4 §4.2.1: a number fills at most its declared length.
    level = category_level(category)
    assert level is not None
    category.set("RNoPart", "1" * (width(level) + 1))
    return category


@case("oz.category-digits", numbered(numeric), also=("oz.order",))
def category_digits(ctx: Context, category: Node) -> Node | None:
    # 3.4 §4.2.1, tgBoQBkdn/Num: a numeric level holds digits.
    category.set("RNoPart", "A")
    return category


def alphanumeric(ctx: Context, category: Node) -> None:
    """Declare the category's level alphanumeric (tgBoQBkdn/Num No)."""
    level = category_level(category)
    assert level is not None
    ctx.ensure(level, "Num", "No")


@case(
    "oz.category-characters",
    numbered(lambda lv: True),
    also=("oz.order", "oz.category-zero"),
)
def category_characters(ctx: Context, category: Node) -> Node | None:
    # 3.4 §4.2.1: an alphanumeric part needs a character besides space and
    # underscore. tgRNoPart also excludes characters outside the OZ alphabet,
    # so "-" and "." yield schema-invalid documents the rule must still flag.
    alphanumeric(ctx, category)
    category.set("RNoPart", ctx.draw(st.sampled_from(["_", "-", "."])))
    return category


@case(
    "oz.category-zero",
    numbered(lambda lv: True),
    also=("oz.order", "oz.category-characters"),
)
def category_zero(ctx: Context, category: Node) -> Node | None:
    # 3.2–3.4 §4.2.1: zero, space and underscore only with other characters.
    alphanumeric(ctx, category)
    category.set("RNoPart", "0")
    return category


@case(
    "oz.leading-zero",
    numbered(lambda lv: numeric(lv) and width(lv) > 1),
    also=("oz.order", "oz.category-duplicate", "oz.duplicate"),
)
def leading_zero(ctx: Context, category: Node) -> Node | None:
    # 3.2 §4.2.1: no leading zeros on numeric levels.
    value = (category.get("RNoPart") or "").lstrip("0") or "1"
    level = category_level(category)
    assert level is not None
    category.set("RNoPart", value.rjust(width(level), "0")[: width(level)])
    if category.get("RNoPart", "").startswith("0"):
        return category
    return None


@case(
    "oz.category-duplicate",
    lambda root: [
        c
        for c in categories(root)
        if [s for s in c.itersiblings(preceding=True) if local(s) == "BoQCtgy"]
    ],
    also=("oz.order", "oz.duplicate"),
)
def category_duplicate(ctx: Context, category: Node) -> Node | None:
    # 3.4 §4.2.3: sibling numbers are unique.
    before = next(
        s for s in category.itersiblings(preceding=True) if local(s) == "BoQCtgy"
    )
    category.set("RNoPart", before.get("RNoPart", ""))
    return category


def item_level(item: Node) -> Node | None:
    boq = next((a for a in item.iterancestors() if local(a) == "BoQ"), None)
    info = kid(boq, "BoQInfo") if boq is not None else None
    found = of_type(info, "Item") if info is not None else []
    return found[0] if found else None


def positioned(root: Node) -> list[Node]:
    return [i for i in items(root) if i.get("RNoPart") and item_level(i) is not None]


@case("oz.position-width", positioned, also=("oz.order",))
def position_width(ctx: Context, item: Node) -> Node | None:
    level = item_level(item)
    assert level is not None
    item.set("RNoPart", "1" * (width(level) + 1))
    return item


@case("oz.position-characters", positioned, also=("oz.order",))
def position_characters(ctx: Context, item: Node) -> Node | None:
    # tgBoQBkdn/Num: a numeric item level holds digits; the XSD pattern
    # already excludes characters other than letters, digits and underscore.
    level = item_level(item)
    if level is None or not numeric(level):
        return None
    item.set("RNoPart", "A")
    return item


@case("oz.position-index", positioned, also=("oz.order", "oz.duplicate"))
def position_index(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.2.1: an index needs a declared Index level and matches its Num;
    # the XSD pattern already limits it to one character.
    boq = next(a for a in item.iterancestors() if local(a) == "BoQ")
    info = kid(boq, "BoQInfo")
    index = of_type(info, "Index") if info is not None else []
    if index and not numeric(index[0]):
        return None
    item.set("RNoIndex", "A")
    return item


def siblings(root: Node) -> list[Node]:
    return [
        i
        for i in positioned(root)
        if any(
            local(s) == "Item" and s.get("RNoPart")
            for s in i.itersiblings(preceding=True)
        )
    ]


@case("oz.duplicate", siblings)
def oz_duplicate(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.2.1: the OZ is unique within the bill.
    before = next(
        s
        for s in item.itersiblings(preceding=True)
        if local(s) == "Item" and s.get("RNoPart")
    )
    for name in ("RNoPart", "RNoIndex"):
        value = before.get(name)
        if value is None:
            item.attrib.pop(name, None)
        else:
            item.set(name, value)
    return item


@case("oz.order", siblings)
def oz_order(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.2.1: the OZ ascends; the later position gets a smaller number.
    before = next(
        s
        for s in item.itersiblings(preceding=True)
        if local(s) == "Item" and s.get("RNoPart")
    )
    level = item_level(item)
    assert level is not None
    low = "0" * width(level) if numeric(level) else " " * (width(level) - 1) + "0"
    if (before.get("RNoPart") or "").rjust(width(level), "0") <= low:
        return None
    item.set("RNoPart", "0")
    item.attrib.pop("RNoIndex", None)
    return item


# --- §2.1.2 digits and decimals ----------------------------------------------


def priced(name: str) -> Sites:
    return lambda root: [
        n
        for n in root.iter("{*}" + name)
        if local(n.getparent()) in ("Item", "SubDescr")
    ]


@case("item.quantity-digits", priced("Qty"), also=("item.total", "item.split-total"))
def quantity_digits(ctx: Context, qty: Node) -> Node | None:
    # A lump sum has the quantity one (R070), so any other quantity breaks a
    # second rule there.
    parent = qty.getparent()
    if parent is None or lump(parent):
        return None
    qty.text = "123456789.000"
    return parent


@case("item.price-digits", priced("UP"), also=("item.total", "item.price-components"))
def price_digits(ctx: Context, up: Node) -> Node | None:
    up.text = "12345678901.00"
    return up.getparent()


@case("item.total-digits", priced("IT"), also=("item.total",))
def total_digits(ctx: Context, it: Node) -> Node | None:
    it.text = "123456789012.00"
    return it.getparent()


@case("item.price-decimals", priced("UP"), also=("item.total", "item.price-components"))
def price_decimals(ctx: Context, up: Node) -> Node | None:
    # §2.1.2, PrjInfo/UPFracDig: requested two decimals, three supplied.
    root = up.getroottree().getroot()
    info = kid(root, "PrjInfo")
    if info is None or not ctx.allows(info, "UPFracDig"):
        return None
    ctx.ensure(info, "UPFracDig", "2")
    up.text = "1.125"
    return up.getparent()


# --- Structure: rule tables, §4.4, §4.5, §4.6 ---------------------------------


@case(
    "item.component-label",
    lambda root: [i for i in items(root) if kid(i, "UPComp1") is not None],
    also=("boq.components",),
)
def component_label(ctx: Context, item: Node) -> Node | None:
    # BoQInfo 10: one LblUPCompN per component UPCompN; drop LblUPComp1.
    # NoUPComps then no longer matches the labels (BoQInfo 9).
    boq = next(a for a in item.iterancestors() if local(a) == "BoQ")
    info = kid(boq, "BoQInfo")
    if info is None or (label := kid(info, "LblUPComp1")) is None:
        return None
    remove(label)
    return item


@case(
    "boq.components",
    lambda root: [i for i in find(root, "BoQInfo") if kid(i, "NoUPComps") is not None],
    also=("item.component-label",),
)
def boq_components(ctx: Context, info: Node) -> Node | None:
    # BoQInfo 10: NoUPComps states the number of LblUPComp elements.
    declared = kid(info, "NoUPComps")
    assert declared is not None
    value = int(declared.text or 0)
    declared.text = str(value + 1 if value < 6 else value - 1)
    return info


@case(
    "total.discount",
    lambda root: [
        t
        for t in find(root, "Totals")
        if kid(t, "TotAfterDisc") is not None
        and (kid(t, "DiscountPcnt") is not None or kid(t, "DiscountAmt") is not None)
    ],
    also=("invoice.discount",),
)
def total_discount(ctx: Context, totals: Node) -> Node | None:
    # Totals 1: TotAfterDisc is Total less the discount.
    net = kid(totals, "TotAfterDisc")
    value = number(net)
    if net is None or value is None:
        return None
    net.text = str(value + Decimal("1.00"))
    return totals


@case(
    "total.category-tax",
    lambda root: [
        c
        for c in root.iter("{*}BoQCtgy")
        if kid(c, "Totals") is not None and kid(kid(c, "Totals"), "VAT") is None
    ],
)
def category_tax(ctx: Context, category: Node) -> Node | None:
    # 3.1 Totals 2: VAT only for the bill or a lot.
    level = category_level(category)
    if level is None or level_value(level, "Type") == "Lot":
        return None
    totals = kid(category, "Totals")
    assert totals is not None
    ctx.ensure(totals, "VAT", "19.00")
    return totals


@case(
    "boq.label",
    lambda root: [
        b
        for info in with_items(root)
        for b in of_type(info, "Item")
        if kid(b, "LblBoQBkdn") is None
    ],
)
def boq_label(ctx: Context, level: Node) -> Node | None:
    # BoQBkdn 1: a label only for a BoQLevel.
    if not ctx.allows(level, "LblBoQBkdn"):
        return None
    ctx.ensure(level, "LblBoQBkdn", "Position")
    return level


@case(
    "bill.provisional-total",
    lambda root: [i for i in items(root) if kid(i, "Provis") is not None],
)
def provisional_total(ctx: Context, item: Node) -> Node | None:
    # 3.1 §2.7.5.3: all provisional items of a bill use the same option.
    provis = kid(item, "Provis")
    assert provis is not None
    others = [
        text(kid(i, "Provis"))
        for i in items(item.getroottree().getroot())
        if i is not item and kid(i, "Provis") is not None
    ]
    if not others:
        return None
    provis.text = "WithTotal" if others[0] == "WithoutTotal" else "WithoutTotal"
    # The rule speaks about the bill: its provisional items disagree.
    return next(a for a in item.iterancestors() if local(a) == "BoQ")


def alternatives(root: Node) -> list[Node]:
    return [
        i
        for i in items(root)
        if number(kid(i, "ALNSerNo")) not in (None, Decimal(0))
        and kid(i, "ALNGroupNo") is not None
    ]


@case("oz.alternative", alternatives)
def oz_alternative(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.5.2: an alternative belongs to a base of the same group.
    groups = {number(kid(i, "ALNGroupNo")) for i in items(item.getroottree().getroot())}
    group = kid(item, "ALNGroupNo")
    assert group is not None
    free = next(n for n in range(1, 100) if Decimal(n) not in groups)
    group.text = str(free)
    return item


@case("ref.repetition", item_sites("RefRNo", "QU"), also=("item.lump-unit",))
def ref_repetition(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.4.4: the unit must not change against the base description.
    qu = kid(item, "QU")
    assert qu is not None
    qu.text = (qu.text or "") + "X"
    return item


def repetition_base(item: Node) -> Node | None:
    """The item a repetition's RefRNo points to."""
    ref = kid(item, "RefRNo")
    target = (ref.get("IDRef") or "").strip() if ref is not None else ""
    return (
        next(
            (
                i
                for i in item.getroottree().iter("{*}Item")
                if (i.get("ID") or "").strip() == target
            ),
            None,
        )
        if target
        else None
    )


def repetitions(root: Node) -> list[Node]:
    return [
        i
        for i in item_sites("RefRNo")(root)
        if repetition_base(i) is not None
        and next(root.iter("{*}SubDescr"), None) is not None
    ]


@case("ref.repetition-sub", repetitions)
def ref_repetition_sub(ctx: Context, item: Node) -> Node | None:
    # 3.4 §4.4.4: a repetition must not add sub-descriptions to its base; its
    # sub-description numbers refer to those of the base.
    base = repetition_base(item)
    assert base is not None
    numbers = [text(kid(p, "SubDNo")).strip() for p in kids(base, "SubDescr")]
    own = kids(item, "SubDescr")
    template = own[-1] if own else next(item.getroottree().iter("{*}SubDescr"))
    copy = deepcopy(template)
    ctx.fresh_ids(copy)
    no = kid(copy, "SubDNo")
    if no is None:
        return None
    no.text = str(max((int(n) for n in numbers if n.isdigit()), default=0) + 1)
    if own:
        own[-1].addnext(copy)
        return item
    # Without own sub-descriptions, SumDescr and SubDescr go together (tgItem)
    # after the nearest element that precedes them in the template's item.
    lead = kid(item, "SumDescr")
    if lead is None:
        model = kid(template.getparent(), "SumDescr")
        if model is None:
            return None
        lead = deepcopy(model)
        for previous in model.itersiblings(preceding=True):
            if found := kids(item, ET.QName(previous).localname):
                found[-1].addnext(lead)
                break
        else:
            return None
    lead.addnext(copy)
    return item


@case(
    "ref.performance",
    lambda root: [p for p in root.iter("{*}PerfDescr") if kid(p, "PerfNo") is not None],
)
def ref_performance(ctx: Context, perf: Node) -> Node | None:
    # PerfDescr 1: PerfNo is unique within the bill; add a twin description.
    copy = deepcopy(perf)
    ctx.fresh_ids(copy)
    perf.addnext(copy)
    return copy


@case(
    "ref.item",
    lambda root: [
        r for r in root.iter("{*}RefItem") if local(r.getparent()) == "MarkupSubQty"
    ],
)
def ref_item(ctx: Context, ref: Node) -> Node | None:
    # MarkupItem 3: MarkupSubQty names positions; point at a category instead.
    root = ref.getroottree().getroot()
    target = next(
        (c.get("ID") for c in root.iter("{*}BoQCtgy", "{*}Remark") if c.get("ID")), None
    )
    if target is None:
        return None
    ref.set("IDRef", target)
    return ref.getparent()


def bills(root: Node) -> list[Node]:
    return [b for b in root.iter("{*}BoQ") if kid(b, "BoQBody") is not None]


def has_lots(bill: Node) -> bool:
    info = kid(bill, "BoQInfo")
    found = levels(info) if info is not None else []
    return bool(found) and found[0][1] == "Lot"


@case(
    "oz.lot-group",
    lambda root: [
        b for b in bills(root) if not has_lots(b) and kid(b, "LotGrp") is None
    ],
    also=("ref.lot",),
)
def lot_group(ctx: Context, bill: Node) -> Node | None:
    # BoQBody 1: lot groups exist only in a bill divided into lots.
    if not ctx.allows(bill, "LotGrp"):
        return None
    group = ctx.ensure(bill, "LotGrp")
    root = bill.getroottree().getroot()
    target = next(
        (c.get("ID") for c in root.iter("{*}BoQCtgy", "{*}Item") if c.get("ID")), None
    )
    if target is None:
        return None
    for link in kids(group, "RefLotNo"):
        link.set("IDRef", target)
    return group


@case(
    "ref.lot",
    lambda root: [b for b in bills(root) if has_lots(b)],
    also=("oz.lot-group",),
)
def ref_lot(ctx: Context, bill: Node) -> Node | None:
    # LotGrp 1, tgRefBoQCtgy: RefLotNo names a lot, the top level categories.
    if not ctx.allows(bill, "LotGrp"):
        return None
    body = kid(bill, "BoQBody")
    assert body is not None
    lots = {c.get("ID") for c in kids(body, "BoQCtgy")}
    target = next(
        (
            n.get("ID")
            for n in body.iter("{*}BoQCtgy", "{*}Item")
            if n.get("ID") and n.get("ID") not in lots
        ),
        None,
    )
    if target is None:
        return None
    group = ctx.ensure(bill, "LotGrp")
    # The 3.2–3.4 X84 tgLotGrp has no RefLotNo; its lots are not linked there.
    if not kids(group, "RefLotNo") and not ctx.allows(group, "RefLotNo"):
        return None
    link = (kids(group, "RefLotNo") or [ctx.ensure(group, "RefLotNo")])[-1]
    link.set("IDRef", target)
    return link


def hold_out(item: Node) -> str | None:
    kind = kid(item, "HoldOutType")
    return None if kind is None else (kind.text or "").strip()


def linked(root: Node) -> list[Node]:
    """Items preceded by another item with an ID, both without hold-out type."""
    return [
        i
        for i in items(root)
        if kid(i, "QU") is not None
        and hold_out(i) is None
        and any(
            local(p) == "Item"
            and p.get("ID")
            and kid(p, "QU") is not None
            and hold_out(p) is None
            for p in i.itersiblings(preceding=True)
        )
    ]


def link_base(ctx: Context, item: Node, base_role: str, role: str) -> Node | None:
    base = next(
        p
        for p in item.itersiblings(preceding=True)
        if local(p) == "Item"
        and p.get("ID")
        and kid(p, "QU") is not None
        and hold_out(p) is None
    )
    if not ctx.allows(item, "HoldOutType") or not ctx.allows(base, "HoldOutType"):
        return None
    for node, kind in ((base, base_role), (item, role)):
        ctx.ensure(node, "HoldOutType", kind)
        ctx.ensure(node, "UseDur")
        ctx.ensure(node, "UseDurLblTime")
    ctx.ensure(item, "RefBaseItem").set("IDRef", base.get("ID", ""))
    return base


@case("ref.base-use", linked)
def ref_base_use(ctx: Context, item: Node) -> Node | None:
    # 3.2–3.4 §4.5.6: RefBaseItem leads from an extension to a base use item;
    # here it points at another extension.
    if link_base(ctx, item, "ExtUseItem", "ExtUseItem") is None:
        return None
    return item


@case("ref.use-unit", linked, also=("ref.repetition",))
def ref_use_unit(ctx: Context, item: Node) -> Node | None:
    # 3.2–3.4 §4.5.6: base and extension use items share the unit.
    base = link_base(ctx, item, "BaseUseItem", "ExtUseItem")
    if base is None:
        return None
    unit = kid(item, "QU")
    assert unit is not None
    unit.text = (text(kid(base, "QU")).strip() + "x")[:4]
    if unit.text == text(kid(base, "QU")).strip():
        unit.text = "Wo" if unit.text != "Wo" else "Mt"
    return item


@case(
    "markup.list",
    lambda root: [
        m for m in root.iter("{*}MarkupItem") if kid(m, "MarkupType") is not None
    ],
)
def markup_list(ctx: Context, markup: Node) -> Node | None:
    # MarkupItem 4: MarkupSubQty exactly with ListInSubQty.
    kind = kid(markup, "MarkupType")
    assert kind is not None
    if kind.text == "ListInSubQty":
        for sub in kids(markup, "MarkupSubQty"):
            remove(sub)
    elif kid(markup, "MarkupSubQty") is None:
        kind.text = "ListInSubQty"
    else:
        return None
    return markup


@case(
    "markup.group",
    lambda root: [
        m
        for m in root.iter("{*}MarkupItem")
        if (p := m.getprevious()) is not None
        and local(p) == "MarkupItem"
        and kid(p, "MarkupType") is not None
    ],
)
def markup_group(ctx: Context, markup: Node) -> Node | None:
    # 3.1 §2.8.2.11: consecutive markups use the same basis.
    before = kid(markup.getprevious(), "MarkupType")
    kind = kid(markup, "MarkupType")
    if before is None or kind is None or before.text not in ("AllInCat", "IdentAsMark"):
        return None
    for sub in kids(markup, "MarkupSubQty"):
        remove(sub)
    kind.text = "IdentAsMark" if before.text == "AllInCat" else "AllInCat"
    return markup


@case(
    "markup.vat",
    lambda root: [
        m
        for m in root.iter("{*}MarkupItem")
        if (text(kid(m, "MarkupType")) == "AllInCat")
    ],
)
def markup_vat(ctx: Context, markup: Node) -> Node | None:
    # 3.4 §4.6.14: the markup basis has a single VAT rate.
    # The basis are the items since the previous markup item (3.1 §2.8.2.11).
    basis = []
    for sibling in markup.itersiblings(preceding=True):
        if local(sibling) == "MarkupItem":
            break
        if local(sibling) == "Item":
            basis.append(sibling)
    if len(basis) < 2 or not ctx.allows(basis[0], "VAT"):
        return None
    for item in basis[:2]:
        if item.get("ID") is None:
            item.set("ID", f"m{next(ctx.ids)}")
    ctx.ensure(basis[0], "VAT", "7.00")
    ctx.ensure(basis[1], "VAT", "19.00")
    return markup


@case("award.maintenance", lambda root: list(root.iter("{*}AwardInfo")))
def award_maintenance(ctx: Context, info: Node) -> Node | None:
    # AwardInfo 1: MaintInfo only for a maintenance contract.
    if not ctx.allows(info, "MaintInfo") or not ctx.allows(info, "SpecialType"):
        return None
    if (other := kid(info, "MastAgrInfo")) is not None:
        remove(other)
    ctx.ensure(info, "SpecialType", "MastAgree")
    ctx.ensure(info, "MaintInfo")
    return info


@case("award.framework", lambda root: list(root.iter("{*}AwardInfo")))
def award_framework(ctx: Context, info: Node) -> Node | None:
    # AwardInfo 2: MastAgrInfo only for a framework agreement.
    if not ctx.allows(info, "MastAgrInfo") or not ctx.allows(info, "SpecialType"):
        return None
    if (other := kid(info, "MaintInfo")) is not None:
        remove(other)
    ctx.ensure(info, "SpecialType", "Maint")
    ctx.ensure(info, "MastAgrInfo")
    return info


# --- Texts: Description 1–2, 3.4 §§4.6.10, 4.6.16 ------------------------------


def complements(root: Node, body: str, kind: str) -> list[Node]:
    return [
        d
        for d in root.iter("{*}Description")
        if (full := kid(d, "CompleteText")) is not None
        and any(
            c.get("Kind") == kind
            for b in full.iter("{*}" + body)
            for c in b.iter("{*}TextComplement")
        )
    ]


@case("text.owner", lambda root: complements(root, "DetailTxt", "Owner"))
def text_owner(ctx: Context, description: Node) -> Node | None:
    # Description 1: owner additions in DetailTxt need ComplTSA.
    full = kid(description, "CompleteText")
    assert full is not None
    flag = kid(full, "ComplTSA")
    if flag is None:
        return None
    remove(flag)
    return description


@case("text.bidder", lambda root: complements(root, "DetailTxt", "Bidder"))
def text_bidder(ctx: Context, description: Node) -> Node | None:
    # Description 1: bidder additions in DetailTxt need ComplTSB.
    full = kid(description, "CompleteText")
    assert full is not None
    flag = kid(full, "ComplTSB")
    if flag is None:
        return None
    remove(flag)
    return description


@case(
    "text.outline",
    lambda root: [
        d
        for d in root.iter("{*}Description")
        if kid(d, "CompleteText") is not None
        and kid(kid(d, "CompleteText"), "OutlineText") is not None
        and kid(kid(d, "CompleteText"), "DetailTxt") is not None
    ],
)
def text_outline(ctx: Context, description: Node) -> Node | None:
    # Description 2: an addition in OutlTxt needs ComplTSA (3.1: ComplTSB).
    full = kid(description, "CompleteText")
    assert full is not None
    outline = kid(kid(full, "OutlineText"), "OutlTxt")
    detail = kid(full, "DetailTxt")
    source = (
        next((c for c in detail.iter("{*}TextComplement")), None)
        if detail is not None
        else None
    )
    if outline is None or source is None:
        return None
    addition = deepcopy(source)
    addition.tail = None
    addition.set("Kind", "Owner")
    addition.set("MarkLbl", str(9000 + next(ctx.ids)))
    host = next(iter(outline.iter("{*}span", "{*}p")), outline)
    host.append(addition)
    for name in ("ComplTSA", "ComplTSB"):
        if (flag := kid(full, name)) is not None:
            remove(flag)
    assert detail is not None
    for complement in list(detail.iter("{*}TextComplement")):
        remove(complement)
    return description


@case(
    "text.label",
    lambda root: [
        d
        for d in root.iter("{*}Description")
        if len([c for c in d.iter("{*}TextComplement") if c.get("MarkLbl")]) >= 2
    ],
)
def text_label(ctx: Context, description: Node) -> Node | None:
    # 3.4 §4.6.16: MarkLbl identifies an addition within its description.
    labelled = [c for c in description.iter("{*}TextComplement") if c.get("MarkLbl")]
    labelled[1].set("MarkLbl", labelled[0].get("MarkLbl", ""))
    return description


@case(
    "text.short-bidder",
    lambda root: list(root.iter("{*}OutlTxt")),
    also=("text.outline", "text.short"),
)
def text_short_bidder(ctx: Context, outline: Node) -> Node | None:
    # 3.4 §4.6.16 (§4.6.10): only the issuer completes outline text; add a
    # bidder addition where the outline text admits one.
    host = next((n for n in outline.iter("*") if ctx.allows(n, "TextComplement")), None)
    if host is None:
        return None
    addition = ctx.build(host, "TextComplement")
    addition.set("Kind", "Bidder")
    addition.set("MarkLbl", str(9000 + next(ctx.ids)))
    host.append(addition)
    return addition


@case(
    "text.short",
    lambda root: [
        d
        for d in root.iter("{*}Description")
        if kid(d, "CompleteText") is None
        and kid(d, "OutlineText") is not None
        and any(True for _ in d.iter("{*}TextComplement"))
    ],
)
def text_short(ctx: Context, description: Node) -> Node | None:
    # 3.4 §4.6.10: a short-text addition is flagged by OutlTSA.
    flag = kid(kid(description, "OutlineText"), "OutlTSA")
    if flag is None:
        return None
    remove(flag)
    return description


# --- Takeoffs: 3.4 §§7.2–7.6 -----------------------------------------------


def rows(root: Node) -> list[Node]:
    return [
        t
        for t in root.iter("{*}QTakeoff")
        if t.get("Row") and len(t.get("Row", "")) >= 75
    ]


def set_row(takeoff: Node, start: int, text: str) -> None:
    row = takeoff.get("Row", "").ljust(80)
    takeoff.set("Row", row[:start] + text + row[start + len(text) :])


@case("measurement.address", rows)
def measurement_address(ctx: Context, takeoff: Node) -> Node | None:
    # 3.4 §7.2.2, REB-VB 23.003: columns 70–75 hold sheet, line and index.
    set_row(takeoff, 69, "@@@@@@")
    return takeoff.getparent()


def reb_2009(takeoff: Node) -> bool:
    """The bill of the row declares REB-VB 23.003 (2009) as its method."""
    return any(
        (method.text or "").strip() == "REB23003-2009"
        for scope in takeoff.iterancestors()
        for header in (kid(scope, "BoQInfo"), scope)
        if header is not None
        for info in kids(header, "QtyDetermInfo")
        for method in kids(info, "MethodDescription")
    )


def formula(takeoff: Node) -> int | None:
    row = takeoff.get("Row", "").ljust(80)
    # REB-VB 23.003 (2009) table 1: formula numbers 00 to 90.
    if not reb_2009(takeoff) or row[12] == "*" or not row[29:31].strip().isdigit():
        return None
    return int(row[29:31]) if int(row[29:31]) <= 90 else None


@case(
    "measurement.sign",
    lambda root: [t for t in rows(root) if formula(t) not in (None, 21, 22, 23, 25)],
    also=("measurement.total",),
)
def measurement_sign(ctx: Context, takeoff: Node) -> Node | None:
    # REB-VB 23.003 §§2.1.2–3: only coordinates and stations carry signs in
    # the fixed fields; put a minus into the first field of another formula.
    set_row(takeoff, 31, "-")
    return takeoff.getparent()


@case(
    "measurement.operator",
    lambda root: [t for t in rows(root) if formula(t) in (0, 30)],
    also=("measurement.total",),
)
def measurement_operator(ctx: Context, takeoff: Node) -> Node | None:
    # REB-VB 23.003 §2.2.2.2: FN 00 and 30 join the fields with + - * / or =.
    set_row(takeoff, 40, "x")
    return takeoff.getparent()


@case(
    "measurement.duplicate",
    lambda root: [
        t
        for t in rows(root)
        if any(
            local(s) == "QDetermItem" for s in parent(t).itersiblings(preceding=True)
        )
    ],
)
def measurement_duplicate(ctx: Context, takeoff: Node) -> Node | None:
    # REB-VB 23.003: the sheet and line address is unique.
    before = next(
        s
        for s in parent(takeoff).itersiblings(preceding=True)
        if local(s) == "QDetermItem"
    )
    other = kid(before, "QTakeoff")
    if other is None:
        return None
    set_row(takeoff, 69, other.get("Row", "").ljust(80)[69:75])
    return takeoff.getparent()


@case(
    "measurement.method",
    lambda root: [b for b in bills(root) if kid(b, "BoQInfo") is not None and items(b)],
    also=("measurement.address",),
)
def measurement_method(ctx: Context, bill: Node) -> Node | None:
    # 3.2–3.4 §§7.2.1–2: takeoff rows need the procedure (MethodDescription)
    # of the bill. Give a position a takeoff row and drop the optional
    # QtyDetermInfo of the bill.
    header = kid(bill, "BoQInfo")
    assert header is not None
    item = items(bill)[0]
    if not ctx.allows(item, "QtyDeterm") or not ctx.allows(header, "QtyDetermInfo"):
        return None
    if (info := kid(header, "QtyDetermInfo")) is not None:
        remove(info)
    determination = ctx.ensure(item, "QtyDeterm")
    line = ctx.ensure(determination, "QDetermItem")
    ctx.ensure(line, "QTakeoff").set("Row", (" " * 12 + "*").ljust(80))
    return header


@case("measurement.explanation", lambda root: list(root.iter("{BVBS}Explanation")))
def measurement_explanation(ctx: Context, explanation: Node) -> Node | None:
    # 3.4 §7.6 rule 1: the first nine characters equal the row explanation.
    text = explanation.text or ""
    explanation.text = ("Z" if not text.startswith("Z") else "Y") + text[1:]
    return explanation.getparent()


@case("measurement.length", lambda root: list(root.iter("{BVBS}Explanation")))
def measurement_length(ctx: Context, explanation: Node) -> Node | None:
    # 3.4 §7.6: BVBS:Explanation has at most 56 characters.
    explanation.text = (explanation.text or "").ljust(9).ljust(57, "x")
    return explanation.getparent()


@case(
    "measurement.comment",
    lambda root: [
        t for t in root.iter("{*}QTakeoff") if (t.get("Row") or "").ljust(80)[12] == "*"
    ],
)
def measurement_comment(ctx: Context, takeoff: Node) -> Node | None:
    # 3.3/2023, 3.4 §7.6 rule 3: a comment row has no long explanation.
    item = takeoff.getparent()
    assert item is not None
    if kids(item, "Explanation"):
        return None
    explanation = ET.SubElement(item, "{BVBS}Explanation", nsmap={"BVBS": "BVBS"})
    explanation.text = "Kommentar"
    return item


@case(
    "measurement.total",
    lambda root: [
        q
        for q in root.iter("{*}QtyDeterm")
        if local(q.getparent()) == "Item" and kid(q, "Qty") is not None and rows(q)
    ],
)
def measurement_total(ctx: Context, determination: Node) -> Node | None:
    # 3.4 §7.3: the total of a position is the sum of its takeoff rows.
    qty = kid(determination, "Qty")
    value = number(qty)
    if qty is None or value is None:
        return None
    qty.text = bump(value)
    return determination


def attachment(ctx: Context, catalog: Node, name: str, data: str) -> Node:
    """A new Attachment from the XSD with the given Name and Data."""
    node = ctx.insert(catalog, ctx.build(catalog, "Attachment"))
    ctx.ensure(node, "Name", name)
    ctx.ensure(node, "Data", data)
    return node


@case(
    "measurement.attachment-name",
    lambda root: [c for c in root.iter("{*}CtlgAttachment") if kids(c, "Attachment")],
)
def attachment_name(ctx: Context, catalog: Node) -> Node | None:
    # 3.3/2023, 3.4 §7.4: equal names denote one embedded attachment; a second
    # attachment reuses the name of the first.
    name = kid(kids(catalog, "Attachment")[0], "Name")
    assert name is not None
    return attachment(ctx, catalog, name.text or "", "QUJD")


@case("measurement.attachment-data", lambda root: list(root.iter("{*}CtlgAttachment")))
def attachment_data(ctx: Context, catalog: Node) -> Node | None:
    # 3.3/2023, 3.4 §7.4: the data are Base64 (XML Schema Part 2 §3.2.16);
    # five characters are not a complete Base64 quantum.
    return attachment(ctx, catalog, f"m{next(ctx.ids)}.txt", "QUJDA")


# --- Sustainability: 3.4 §11.3.1 -----------------------------------------------


@case("sustainability.catalog", lambda root: list(root.iter("{*}CtlgSustainability")))
def sustainability_catalog(ctx: Context, entry: Node) -> Node | None:
    copy = deepcopy(entry)
    entry.addnext(copy)
    return copy


@case(
    "sustainability.indicator",
    lambda root: [
        i for i in root.iter("{*}Indicator") if local(i.getparent()) == "Sustainability"
    ],
    also=("sustainability.source", "sustainability.value"),
)
def sustainability_indicator(ctx: Context, indicator: Node) -> Node | None:
    # 3.4 §11.3.1: an indicator appears once per position; the copy repeats
    # the faults of its original.
    copy = fresh(indicator)
    indicator.addnext(copy)
    return copy


@case("sustainability.stage", lambda root: list(root.iter("{*}Stage")))
def sustainability_stage(ctx: Context, stage: Node) -> Node | None:
    copy = deepcopy(stage)
    stage.addnext(copy)
    return stage.getparent()


@case(
    "sustainability.value",
    lambda root: [i for i in root.iter("{*}Indicator") if i.get("Value")],
)
def sustainability_value(ctx: Context, indicator: Node) -> Node | None:
    indicator.set("Value", "-1.5")
    return indicator


@case(
    "sustainability.source",
    lambda root: list(root.iter("{*}Source")),
    also=("sustainability.indicator", "sustainability.value"),
)
def sustainability_source(ctx: Context, source: Node) -> Node | None:
    # 3.4 §11.3.1: Source is a valid URL; a new indicator names none. The
    # copy repeats its original's indicator and value.
    indicator = source.getparent()
    assert indicator is not None
    copy = fresh(indicator)
    found = kid(copy, "Source")
    assert found is not None
    found.text = "quelle"
    indicator.addnext(copy)
    return copy


# --- Invoices: 3.4 §§4.6.17, 8.1.3, 8.2.2 ---------------------------------------


@case(
    "invoice.total",
    lambda root: [t for t in root.iter("{*}Totals") if kid(t, "Total") is not None],
)
def invoice_total(ctx: Context, totals: Node) -> Node | None:
    total = kid(totals, "Total")
    value = number(total)
    if total is None or value is None:
        return None
    total.text = str(value + Decimal("1.00"))
    return totals


@case(
    "invoice.discount",
    lambda root: [
        t
        for t in root.iter("{*}Totals")
        if kid(t, "TotAfterDisc") is not None and kid(t, "DiscountPcnt") is not None
    ],
)
def invoice_discount(ctx: Context, totals: Node) -> Node | None:
    net = kid(totals, "TotAfterDisc")
    value = number(net)
    if net is None or value is None:
        return None
    net.text = str(value + Decimal("1.00"))
    return totals


@case(
    "invoice.amount",
    lambda root: [
        i for i in items(root) if kid(i, "IT") is not None and kid(i, "UP") is not None
    ],
    also=("invoice.total",),
)
def invoice_amount(ctx: Context, item: Node) -> Node | None:
    it = kid(item, "IT")
    value = number(it)
    if it is None or value is None:
        return None
    it.text = str(value + Decimal("1.00"))
    return item


@case(
    "invoice.approval",
    lambda root: [
        i
        for i in items(root)
        if kid(i, "CONo") is not None and kid(i, "COStatus") is not None
    ],
)
def invoice_approval(ctx: Context, item: Node) -> Node | None:
    # 3.4 §8.1.3.8: a supplement is billed only when Approved.
    status = kid(item, "COStatus")
    assert status is not None
    other = [v for v in ctx.enum(status) if v != "Approved"]
    if not other:
        return None
    status.text = other[0]
    return item


# --- Orders: 3.4 §9 -------------------------------------------------------------


@case("order.call", lambda root: list(root.iter("{*}OrderInfo")))
def order_call(ctx: Context, info: Node) -> Node | None:
    # 3.4 §9.1: a call-off order (V) exists in X93 and X97 only.
    if not ctx.allows(info, "CallOrder"):
        return None
    call = ctx.ensure(info, "CallOrder")
    if "V" not in ctx.enum(call):
        return None
    call.text = "V"
    return info


@case("order.delivery", lambda root: list(root.iter("{*}OrderItem")))
def order_delivery(ctx: Context, item: Node) -> Node | None:
    # 3.4 §9.1, tgOrderItem: an inquiry has no delivery indicator.
    if not ctx.allows(item, "DeliveryChara"):
        return None
    ctx.ensure(item, "DeliveryChara")
    return item


# --- Costs: 3.4 §10.3.2 ----------------------------------------------------------


# A copied cost type repeats the faults of its original.
FIELDS = ("cost.description", "cost.unit", "cost.markup")


@case("cost.key-duplicate", lambda root: list(root.iter("{*}CostType")), also=FIELDS)
def cost_key_duplicate(ctx: Context, kind: Node) -> Node | None:
    # 3.4 §10.3.2: the Key of a cost type is unique.
    copy = fresh(kind)
    kind.addnext(copy)
    return copy


def cost_field(code: str, name: str) -> None:
    @case(
        code,
        lambda root: [k for k in root.iter("{*}CostType") if kid(k, name) is not None],
        also=tuple(f for f in FIELDS if f != code),
    )
    def drop(ctx: Context, kind: Node) -> Node | None:
        # 3.4 §10.3.2: each cost type has key, description, unit and markup;
        # a new cost type with its own key lacks the field.
        copy = fresh(kind)
        copy.set("Key", f"m{next(ctx.ids)}")
        kind.addnext(copy)
        field_ = kid(copy, name)
        assert field_ is not None
        remove(field_)
        return copy


cost_field("cost.description", "CostDescription")
cost_field("cost.unit", "CostTypeUnit")
cost_field("cost.markup", "Markup")


@case("cost.key-missing", lambda root: list(root.iter("{*}CostApproach")))
def cost_key_missing(ctx: Context, approach: Node) -> Node | None:
    # 3.4 §10.3.2: each cost approach references a cost type.
    copy = fresh(approach)
    copy.set("Key", f"unknown-{next(ctx.ids)}")
    approach.addnext(copy)
    return copy


@case(
    "invoice.image",
    lambda root: [
        p for item in items(root) for p in item.iterfind(".//{*}DetailTxt/{*}Text/{*}p")
    ],
)
def invoice_image(ctx: Context, paragraph: Node) -> Node | None:
    # 3.2 §8.3: images are not transmitted in the long text of an invoice.
    image = ET.SubElement(paragraph, ET.QName(paragraph, "image"), Type="image/png")
    image.text = "iVBORw0KGgo="
    return paragraph


@case(
    "text.style",
    lambda root: [
        n
        for item in items(root)
        for n in item.iterfind(".//{*}DetailTxt//*")
        if n.get("style") is not None or ET.QName(n).localname == "p"
    ],
)
def text_style(ctx: Context, node: Node) -> Node | None:
    # 3.1 §5.5, 3.2/3.3 §11.3.2, 3.4 §12.3.2: every property of a style comes
    # from the table of formatting properties; text-shadow is not in it.
    declarations = [d for d in (node.get("style") or "").split(";") if d.strip()]
    node.set("style", "; ".join([*declarations, "text-shadow: none"]))
    return node
