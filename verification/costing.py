"""Cost data built by rule with lxml and recomputed with Python's decimal.

No publisher X50, X51 or X52 exists (DECISIONS.md). These builders take a
bill of quantities that the reference validator accepted (an X80 drawn from
the official XSD, or a publisher bill moved into the X80 namespace) and a
document drawn from the target XSD, and fill in what the Fachdokumentation
describes (GAEB 3.2 §10.2, 3.3/3.4 §§10.1-10.3.2):

- every main cost type (BoQInfo/CostType) has a unique key, a description,
  a unit and a markup percentage;
- every position may carry cost approaches (Item/CostApproach) that refer
  to a cost type by key, with a quantity, an optional unit, an optional
  performance and a calculation value (KW); a surcharge position carries
  none;
- calculation values are in the bill currency;
- bidder additions answer the bill's requested additions (§4.6.16 analog).

The expectations below read only what lxml finds in the documents: the unit
an approach uses (its own, else its cost type's), the cost per unit
K/E = KW x Leistung / Kostenansatz-Menge rounded half up to cents, and item
amounts Qty x UP rounded half up to cents (3.3/3.4 §4.6.17 point 1).
"""

import string
from collections import Counter
from collections.abc import Callable, Iterable
from copy import deepcopy
from decimal import ROUND_HALF_UP, Decimal, localcontext
from typing import NamedTuple

import bimrails_gaeb as gaeb
import transitions as T
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry
from rule_violations import Context, kid, kids, local

Node = ET._Element
PARSER = ET.XMLParser(remove_blank_text=True, no_network=True, resolve_entities=False)
CENT = Decimal("0.01")
WHITESPACE = str.maketrans("\t\r\n", "   ")


def namespace(node: Node) -> str:
    return ET.QName(node).namespace or ""


def moved(node: Node, target: str) -> Node:
    """A copy of ``node`` in the namespace ``target``."""
    raw = ET.tostring(node).replace(namespace(node).encode(), target.encode())
    return ET.fromstring(raw, PARSER)


def prune(node: Node, path: tuple[str, ...], shape: T.Shape) -> None:
    """Drop elements and attributes the target XSD does not declare at their path."""
    for name in list(node.attrib):
        if not name.startswith("{") and not shape.allows(path, name):
            del node.attrib[name]
    for child in list(node):
        if not isinstance(child.tag, str):
            node.remove(child)
            continue
        step = (*path, local(child))
        if shape.allows(step):
            prune(child, step, shape)
        else:
            node.remove(child)


def as_bill(tree: Node, row: Entry, draw: Draw) -> Node:
    """A publisher bill as an X80: the X80 namespace, DP 80, its declared content.

    The X80 requires a bill label (LblBoQ) that a request may omit; the bill's
    name stands in for it.
    """
    out = moved(tree, row.namespace)
    award = kid(out, "Award")
    assert award is not None
    dp = kid(award, "DP")
    assert dp is not None
    dp.text = "80"
    prune(out, ("GAEB",), T.shape(row.xsd))
    info = out.find("{*}Award/{*}BoQ/{*}BoQInfo")
    if info is not None and kid(info, "LblBoQ") is None:
        name = scalar(info, "Name") or "LV"
        Context(row, draw).ensure(info, "LblBoQ", name)
    return out


def resolved(root: Node, target: str | None) -> None:
    """IDREFs of drawn header content that named the replaced bill name the new one."""
    known = {n.get("ID") for n in root.iter("*") if n.get("ID")}
    for node in root.iter("*"):
        if node.get("IDRef") is not None and node.get("IDRef") not in known and target:
            node.set("IDRef", target)


def positions(root: Node) -> list[Node]:
    return [
        n
        for n in root.iter("{*}Item", "{*}MarkupItem")
        if n.getparent() is not None and local(n.getparent()) == "Itemlist"
    ]


def oz(node: Node) -> tuple[str, ...]:
    """The complete OZ: category parts, item part and index (3.2-3.4 §4.2.1)."""
    parts = [
        str(a.get("RNoPart", "")).strip() for a in node.iterancestors("{*}BoQCtgy")
    ]
    index = (node.get("RNoIndex") or "").strip()
    return (*reversed(parts), str(node.get("RNoPart", "")).strip(), index)


def key(node: Node) -> str:
    """tgNormalizedString: tab, carriage return and line feed read as spaces."""
    return str(node.get("Key", "")).translate(WHITESPACE)


def scalar(node: Node | None, name: str) -> str | None:
    found = kid(node, name)
    if found is None or len(found):
        return None
    return found.text or ""


def number(node: Node | None, name: str) -> Decimal | None:
    value = scalar(node, name)
    if value is None or not value.strip():
        return None
    return Decimal(value.strip())


def rounded(value: Decimal) -> Decimal:
    return value.quantize(CENT, ROUND_HALF_UP)


# Drawing ---------------------------------------------------------------------

keys = st.text(string.ascii_uppercase + string.digits, min_size=1, max_size=6)
units = st.sampled_from(["h", "m", "m2", "m3", "t", "St", "psch", "kg"])
words = st.text(string.ascii_letters + string.digits, min_size=1, max_size=12)
operands = st.decimals(Decimal(0), Decimal("99999.999"), places=3)
values = st.decimals(Decimal(0), Decimal("9999999.999"), places=3)
performances = st.decimals(Decimal(0), Decimal("999.999"), places=3)
percents = st.decimals(Decimal(0), Decimal("99.999999"), places=6)


def leaf_text(node: Node, text: str) -> None:
    """Write ``text`` into the first place of an ML text that holds characters."""
    target = next((n for n in node.iter("{*}span", "{*}p") if not len(n)), None)
    (target if target is not None else node).text = text


def ensure(ctx: Context, parent: Node, name: str, text: str) -> Node:
    node = ctx.ensure(parent, name)
    kind = ctx.decl(node).type
    if kind.is_simple() or kind.has_simple_content():
        node.text = text
    else:
        # tgpMLText and tgMLText hold their characters in span elements.
        for child in list(node):
            node.remove(child)
        ET.SubElement(node, f"{{{namespace(node)}}}span").text = text
    return node


def cost_type(ctx: Context, info: Node, name: str) -> Node:
    """A main cost type with key, description, unit and markup (§10.3.2)."""
    node = ctx.insert(info, ctx.build(info, "CostType"))
    node.set("Key", name)
    ensure(ctx, node, "CostDescription", ctx.draw(words))
    ensure(ctx, node, "CostTypeUnit", ctx.draw(units))
    ensure(ctx, node, "Markup", str(ctx.draw(percents)))
    return node


def approach(ctx: Context, item: Node, name: str) -> Node:
    """A cost approach on cost type ``name``: quantity, unit, performance, value."""
    node = ctx.insert(item, ctx.build(item, "CostApproach"))
    node.set("Key", name)
    ensure(ctx, node, "CostApproachQty", str(ctx.draw(operands)))
    own = ctx.draw(st.none() | units | st.just(""))
    if own is not None:
        # A blank unit transfers none: the cost type's unit applies (§10.3.2).
        ensure(ctx, node, "CostApproachQU", own)
    else:
        unit = kid(node, "CostApproachQU")
        if unit is not None:
            node.remove(unit)
    performance = ctx.draw(st.none() | performances)
    if performance is not None:
        ensure(ctx, node, "Performance", str(performance))
    else:
        old = kid(node, "Performance")
        if old is not None:
            node.remove(old)
    ensure(ctx, node, "Value", str(ctx.draw(values)))
    return node


def worded(node: Node | None) -> bool:
    return node is not None and any((t or "").strip() for t in node.itertext())


def complete(kind: Node) -> bool:
    """§10.3.2: a cost type with key, description, unit and markup."""
    return (
        worded(kid(kind, "CostDescription"))
        and worded(kid(kind, "CostTypeUnit"))
        and kid(kind, "Markup") is not None
    )


def calculation_types(ctx: Context, info: Node, bill: Node | None) -> list[str]:
    """Fresh cost types, and at times a complete one the bill already defines."""
    for old in kids(info, "CostType"):
        info.remove(old)
    taken = {key(k) for k in (bill.iter("{*}CostType") if bill is not None else ())}
    names = ctx.draw(
        st.lists(keys.map(lambda k: f"K{k}"), min_size=1, max_size=4, unique=True)
    )
    names = [n for n in names if n not in taken]
    for name in names:
        cost_type(ctx, info, name)
    shared = [
        k for k in (bill.iter("{*}CostType") if bill is not None else ()) if complete(k)
    ]
    counts = Counter(key(k) for k in shared)
    shared = [k for k in shared if counts[key(k)] == 1]
    copy: bool = ctx.draw(st.booleans()) if shared else False
    if copy:
        kind = moved(ctx.draw(st.sampled_from(shared)), namespace(info))
        ctx.insert(info, kind)
        names.append(key(kind))
    return names


def fill(ctx: Context, bill: Node, bill_of_quantities: Node | None) -> None:
    """Cost types in BoQInfo and approaches on items, never on surcharges."""
    info = kid(bill, "BoQInfo")
    assert info is not None
    names = calculation_types(ctx, info, bill_of_quantities)
    for node in positions(bill):
        for old in kids(node, "CostApproach"):
            node.remove(old)
        if local(node) != "Item" or not names:
            continue
        for _ in range(ctx.draw(st.integers(0, 3))):
            approach(ctx, node, ctx.draw(st.sampled_from(names)))


def answer_complements(draw: Draw, bill: Node) -> None:
    """Bidder additions answered with a drawn text (3.3/3.4 §4.6.16 analog)."""
    for gap in bill.iter("{*}TextComplement"):
        if gap.get("Kind") != "Bidder" or not draw(st.booleans()):
            continue
        gap.attrib.pop("Empty", None)
        for name in ("ComplBodyInt", "ComplBodyDec"):
            old = kid(gap, name)
            if old is not None:
                gap.remove(old)
        body = kid(gap, "ComplBody")
        if body is not None:
            for child in list(body):
                body.remove(child)
            ET.SubElement(body, f"{{{namespace(gap)}}}span").text = draw(words)


def described(ctx: Context, bill: Node) -> None:
    """The X52 tgDescription needs a text where an X80 may leave it empty."""
    for description in list(bill.iter("{*}Description")):
        if not any(isinstance(c.tag, str) for c in description):
            ctx.insert(description, ctx.build(description, "CompleteText"))


def calculation(ctx: Context, header: Node, x80: Node) -> Node:
    """An X52 on the bill of ``x80``, with the header drawn from the X52 XSD."""
    out = deepcopy(header)
    award = kid(out, "Award")
    assert award is not None
    source = x80.find("{*}Award/{*}BoQ")
    assert source is not None
    bill = moved(source, ctx.row.namespace)
    prune(bill, ("GAEB", "Award", "BoQ"), T.shape(ctx.row.xsd))
    old = kid(award, "BoQ")
    if old is None:
        award.append(bill)
    else:
        old.addprevious(bill)
        award.remove(old)
    # §10.3.2: values in the currency of the bill.
    currency = x80.findtext("{*}Award/{*}AwardInfo/{*}Cur")
    info = kid(award, "AwardInfo")
    if info is not None and currency is not None and ctx.allows(info, "Cur"):
        ctx.ensure(info, "Cur", currency)
    # 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2: the exporting program names itself.
    header_info = kid(out, "GAEBInfo")
    assert header_info is not None
    ctx.ensure(header_info, "ProgSystem", f"Kalkulation {ctx.draw(words)}")
    resolved(out, bill.get("ID"))
    described(ctx, bill)
    fill(ctx, bill, source)
    answer_complements(ctx.draw, bill)
    return out


# Expectations -----------------------------------------------------------------


class Approach(NamedTuple):
    item_id: str
    key: str
    unit: str
    quantity: Decimal | None
    performance: Decimal | None
    value: Decimal | None
    unit_cost: Decimal | None


def unit_cost(
    quantity: Decimal | None, performance: Decimal | None, value: Decimal | None
) -> Decimal | None:
    """K/E = KW x Leistung / Kostenansatz-Menge (§10.3.2); no Leistung divides by one."""
    factor = Decimal(1) if performance is None else performance
    if quantity is None or value is None or quantity == 0 or factor == 0:
        return None
    with localcontext() as context:
        context.prec = 60
        return rounded(value * factor / quantity)


def bills(root: Node) -> list[Node]:
    return [
        b for family in root if isinstance(family.tag, str) for b in kids(family, "BoQ")
    ]


def units_of(bill: Node) -> dict[str, str | None]:
    """The unit of each cost type key; a key defined twice has none."""
    info = kid(bill, "BoQInfo")
    catalogue: dict[str, str | None] = {}
    for kind in kids(info, "CostType") if info is not None else []:
        unit = scalar(kind, "CostTypeUnit")
        catalogue[key(kind)] = None if key(kind) in catalogue else unit
    return catalogue


def approach_of(
    item: Node, node: Node, catalogue: dict[str, str | None]
) -> Approach | str:
    """One approach; a blank own unit takes the cost type's (§10.3.2)."""
    if item.get("ID") is None:
        return "gaeb.missing"
    own = scalar(node, "CostApproachQU")
    unit = own if own and own.strip() else catalogue.get(key(node))
    if not unit or not unit.strip():
        return "cost.unit"
    quantity, performance, value = (
        number(node, n) for n in ("CostApproachQty", "Performance", "Value")
    )
    return Approach(
        str(item.get("ID")),
        key(node),
        unit,
        quantity,
        performance,
        value,
        unit_cost(quantity, performance, value),
    )


def approaches(root: Node) -> list[Approach] | str:
    """Every cost approach in document order, or the code of the first gap."""
    rows: list[Approach] = []
    for bill in bills(root):
        catalogue = units_of(bill)
        for item in (n for n in positions(bill) if local(n) == "Item"):
            for node in kids(item, "CostApproach"):
                found = approach_of(item, node, catalogue)
                if isinstance(found, str):
                    return found
                rows.append(found)
    return rows


def observed(found: Iterable[gaeb.CostApproach]) -> list[Approach]:
    return [
        Approach(
            a.item_id, a.key, a.unit, a.quantity, a.performance, a.value, a.unit_cost
        )
        for a in found
    ]


def shape(node: Node) -> tuple[object, ...]:
    """Content without namespace: name, attributes, text and children."""
    return (
        local(node),
        tuple(sorted(node.attrib.items())),
        (node.text or "").strip(),
        tuple(shape(c) for c in node if isinstance(c.tag, str)),
    )


# Import (§10.3.2) ---------------------------------------------------------------


def answers(item: Node) -> list[Node]:
    return [
        n
        for n in item.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder" and n.get("Empty") is None
    ]


def requests(item: Node) -> Counter[str | None]:
    return Counter(
        n.get("MarkLbl")
        for n in item.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder"
    )


def by_number(root: Node) -> dict[tuple[str, ...], list[Node]]:
    found: dict[tuple[str, ...], list[Node]] = {}
    for node in positions(root):
        found.setdefault(oz(node), []).append(node)
    return found


def costed(item: Node) -> bool:
    """An X52 line the comparison covers: it carries approaches or additions."""
    return bool(kids(item, "CostApproach")) or any(
        n.get("Kind") == "Bidder" for n in item.iter("{*}TextComplement")
    )


def misplaced(bill: Node, calculation: Node) -> list[Node]:
    """§§4.2.1, 10.3.2: costed X52 lines without one bill position of their OZ."""
    numbers = by_number(bill)
    return [
        line
        for line in positions(calculation)
        if costed(line) and len(numbers.get(oz(line), [])) != 1
    ]


def refusal(bill: Node, calculation: Node) -> str | None:
    """The code the import must refuse with, from the rule texts alone."""
    if misplaced(bill, calculation):
        return "cost.position"
    info = bill.find("{*}Award/{*}BoQ/{*}BoQInfo")
    defined = (
        Counter(key(k) for k in kids(info, "CostType"))
        if info is not None
        else Counter()
    )
    if any(n > 1 for n in defined.values()):
        return "cost.key-duplicate"
    numbers = by_number(bill)
    for line in positions(calculation):
        found = numbers.get(oz(line), [])
        if len(found) != 1:
            continue
        wanted = requests(found[0])
        if any(wanted[a.get("MarkLbl")] != 1 for a in answers(line)):
            return "cost.complement"
    return None


def answered(ctx: Context, gap: Node, answer: Node) -> None:
    """The bill's addition takes the answer's body (§4.6.16 analog)."""
    ns = namespace(gap)
    gap.attrib.pop("Empty", None)
    for name in ("ComplBodyInt", "ComplBodyDec"):
        old = kid(gap, name)
        if old is not None:
            gap.remove(old)
    body = kid(gap, "ComplBody")
    assert body is not None
    for name in ("ComplBodyInt", "ComplBodyDec", "ComplBody"):
        new = kid(answer, name)
        if new is not None:
            body.addprevious(moved(new, ns))
    gap.remove(body)


def imported(ctx: Context, bill: Node, calculation: Node) -> Node:
    """The X80 after the import, built with lxml from §10.3.2.

    New cost types join the bill's; per position the calculation's approaches
    replace those with the same key and the others stay; answered bidder
    additions fill the requested ones. Nothing else changes.
    """
    out = deepcopy(bill)
    ns = namespace(out)
    info = out.find("{*}Award/{*}BoQ/{*}BoQInfo")
    source = calculation.find("{*}Award/{*}BoQ/{*}BoQInfo")
    assert info is not None
    assert source is not None
    known = {key(k) for k in kids(info, "CostType")}
    for kind in kids(source, "CostType"):
        if key(kind) not in known:
            ctx.insert(info, moved(kind, ns))
    numbers = by_number(out)
    for line in positions(calculation):
        targets = numbers.get(oz(line), [])
        if targets:
            transfer(ctx, line, targets[-1])
    return out


def transfer(ctx: Context, line: Node, item: Node) -> None:
    """One position takes the line's approaches by key and its answers."""
    ns = namespace(item)
    new = kids(line, "CostApproach")
    replaced = {key(n) for n in new}
    for old in kids(item, "CostApproach"):
        if key(old) in replaced:
            item.remove(old)
    for node in new:
        ctx.insert(item, moved(node, ns))
    gaps = {
        n.get("MarkLbl"): n
        for n in item.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder"
    }
    for answer in answers(line):
        answered(ctx, gaps[answer.get("MarkLbl")], answer)


def without_header(root: Node) -> tuple[object, ...]:
    copy = deepcopy(root)
    header = kid(copy, "GAEBInfo")
    if header is not None:
        copy.remove(header)
    return shape(copy)


# Item amounts (§4.6.17) ----------------------------------------------------------

CHOICES = (
    "Provis",
    "ALNGroupNo",
    "ALNSerNo",
    "Accepted",
    "NotAppl",
    "LumpSumItem",
    "QtyTBD",
    "HourIt",
    "KeyIt",
    "QtySplit",
)


def plain(item: Node) -> bool:
    """A priced position whose amount is Qty x UP (§4.6.17 points 1, 6, 7)."""
    if local(item) != "Item" or any(kid(item, n) is not None for n in CHOICES):
        return False
    if any(
        kid(c, n) is not None
        for c in item.iterancestors("{*}BoQCtgy")
        for n in ("ALNBGroupNo", "ALNBSerNo", "NotApplBoQ", "Accepted")
    ):
        return False
    return number(item, "Qty") is not None and number(item, "UP") is not None


def amount(item: Node) -> Decimal:
    qty, price = number(item, "Qty"), number(item, "UP")
    assert qty is not None
    assert price is not None
    total = rounded(qty * price)
    percent = number(item, "DiscountPcnt")
    if percent is None:
        return total
    return rounded(total * (1 - percent / 100))


# Rule violations (§10.3.2) --------------------------------------------------------

Mutate = Callable[[Context, Node, Node], "Node | None"]


def unique_lines(bill: Node, calculation: Node, tag: str) -> list[Node]:
    numbers = by_number(bill)
    return [
        n
        for n in positions(calculation)
        if local(n) == tag and len(numbers.get(oz(n), [])) == 1
    ]


def currency(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """Calculation values in another currency than the bill's."""
    ordered = bill.findtext("{*}Award/{*}AwardInfo/{*}Cur")
    node = calculation.find("{*}Award/{*}AwardInfo/{*}Cur")
    if ordered is None or node is None:
        return None
    node.text = ctx.draw(
        st.sampled_from(["EUR", "CHF", "USD", "GBP"]).filter(lambda c: c != ordered)
    )
    return node


def unknown_position(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """Approaches on an OZ the bill does not have."""
    lines = [
        n for n in unique_lines(bill, calculation, "Item") if kids(n, "CostApproach")
    ]
    if not lines:
        return None
    line = ctx.draw(st.sampled_from(lines))
    taken = set(by_number(bill))
    width = len(str(line.get("RNoPart", "")).strip()) or 1
    for candidate in range(min(10**width, 1000)):
        part = str(candidate).zfill(width)
        if (*oz(line)[:-2], part, oz(line)[-1]) not in taken:
            line.set("RNoPart", part)
            return line
    return None


def surcharge(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """§10.3.2: a surcharge position carries no cost approaches."""
    markups = unique_lines(bill, calculation, "MarkupItem")
    info = calculation.find("{*}Award/{*}BoQ/{*}BoQInfo")
    names = [key(k) for k in kids(info, "CostType")] if info is not None else []
    if not markups or not names:
        return None
    markup = ctx.draw(st.sampled_from(markups))
    item = ctx.build(markup.getparent(), "Item")  # type: ignore[arg-type]
    for name in ("RNoPart", "RNoIndex"):
        if markup.get(name) is not None:
            item.set(name, str(markup.get(name)))
    markup.addprevious(item)
    markup.getparent().remove(markup)  # type: ignore[union-attr]
    return approach(ctx, item, names[0])


def complement(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """§4.6.16 analog: an addition the bill position did not request."""
    numbers = by_number(bill)
    gaps = [
        (g, line)
        for line in unique_lines(bill, calculation, "Item")
        for g in line.iter("{*}TextComplement")
        if g.get("Kind") == "Bidder"
    ]
    if not gaps:
        return None
    gap, line = ctx.draw(st.sampled_from(gaps))
    (original,) = numbers[oz(line)]
    used = {int(n.get("MarkLbl", "0")) for n in original.iter("{*}TextComplement")}
    gap.set("MarkLbl", str(max(used | {0}) + 1))
    return gap


def missing_key(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """A cost approach refers to a cost type of the same bill."""
    del bill
    found = list(calculation.iter("{*}CostApproach"))
    if not found:
        return None
    node = ctx.draw(st.sampled_from(found))
    known = {key(k) for k in calculation.iter("{*}CostType")}
    node.set("Key", "Z" + "".join(sorted(known)) + "Z")
    return node


def types(calculation: Node) -> list[Node]:
    return list(calculation.iter("{*}CostType"))


def duplicate_key(ctx: Context, calculation: Node, bill: Node) -> Node | None:
    """Each cost type has a unique key."""
    del bill
    if not types(calculation):
        return None
    kind = ctx.draw(st.sampled_from(types(calculation)))
    copy = deepcopy(kind)
    kind.addnext(copy)
    return copy


def without(name: str) -> Mutate:
    def apply(ctx: Context, calculation: Node, bill: Node) -> Node | None:
        """Each cost type has a description, a unit and a markup."""
        del bill
        if not types(calculation):
            return None
        kind = ctx.draw(st.sampled_from(types(calculation)))
        old = kid(kind, name)
        if old is None:
            return None
        kind.remove(old)
        return kind

    return apply


MUTATIONS: dict[str, tuple[Mutate, str]] = {
    "other currency": (currency, "cost.currency"),
    "unknown position": (unknown_position, "cost.position"),
    "approach on a surcharge": (surcharge, "cost.surcharge"),
    "unrequested addition": (complement, "cost.complement"),
    "unknown cost type": (missing_key, "cost.key-missing"),
    "duplicate cost type": (duplicate_key, "cost.key-duplicate"),
    "cost type without description": (without("CostDescription"), "cost.description"),
    "cost type without unit": (without("CostTypeUnit"), "cost.unit"),
    "cost type without markup": (without("Markup"), "cost.markup"),
}


# Elemental costing: X50 and X51 (3.3/3.4 §§10.1-10.2) -------------------------


def dotted(number: tuple[str, ...]) -> str:
    """§10.1: the complete identifier, levels separated by a point."""
    return ".".join(p for p in number if p)


def cost_element(
    ctx: Context, body: Node, name: str, item: Node | None, bill_name: str
) -> Node:
    """A cost element with a quantity and a price, an amount, or a markup."""
    node = ctx.insert(body, ctx.build(body, "CostElement"))
    for extra in (
        "CostElement",
        "RefGroup",
        "Qty",
        "UP",
        "IT",
        "Markup",
        "UPFrom",
        "UPAvg",
        "UPTo",
    ):
        for old in kids(node, extra):
            node.remove(old)
    if ctx.row.phase.endswith(".2"):
        ensure(ctx, node, "EleNo", name)
    else:
        node.set("ElePart", name)
    ensure(ctx, node, "Descr", ctx.draw(words))
    ensure(ctx, node, "QU", ctx.draw(units))
    priced(ctx, node)
    if item is not None and ctx.allows(node, "RefGroup"):
        refer(ctx, node, item, bill_name)
    return node


def priced(ctx: Context, node: Node) -> None:
    """Quantity with a price, an amount, or a price with a markup and amount."""
    mode = ctx.draw(st.sampled_from(["price", "amount", "markup"]))
    ensure(ctx, node, "Qty", str(ctx.draw(operands)))
    if mode != "amount":
        ensure(ctx, node, "UP", str(ctx.draw(values)))
    if mode == "markup":
        ensure(ctx, node, "Markup", str(ctx.draw(percents.filter(bool))))
    if mode != "price":
        amount = ctx.draw(st.decimals(Decimal(0), Decimal("99999999.99"), places=2))
        ensure(ctx, node, "IT", str(amount))


def refer(ctx: Context, node: Node, item: Node, bill_name: str) -> None:
    """The element names the bill position it costs, where the phase allows."""
    group = ctx.insert(node, ctx.build(node, "RefGroup"))
    if not ctx.allows(group, "ProjectBoQItemRef"):
        # The object-neutral X50 names no project bill (§10.1).
        node.remove(group)
        return
    for old in list(group):
        if isinstance(old.tag, str) and local(old) != "Title":
            group.remove(old)
    ref = ctx.insert(group, ctx.build(group, "ProjectBoQItemRef"))
    ensure(ctx, ref, "BoQName", bill_name)
    ensure(ctx, ref, "BoQItemRNo", dotted(oz(item)))


def referable(bill: Node) -> list[Node]:
    numbers = by_number(bill)
    return [
        n for n in positions(bill) if local(n) == "Item" and len(numbers[oz(n)]) == 1
    ]


def elemental(
    ctx: Context, header: Node, bill: Node, names: list[str], *, embed: bool
) -> Node:
    """An X50 or X51: cost elements ``names``, each on a drawn bill position.

    With ``embed`` the bill itself is carried along with cost types and
    approaches, as Lib5x tgElementalCosting/BoQ allows.
    """
    out = deepcopy(header)
    family = kid(out, "ElementalCosting")
    assert family is not None
    for old in kids(family, "BoQ"):
        family.remove(old)
    header_info = kid(out, "GAEBInfo")
    assert header_info is not None
    ctx.ensure(header_info, "ProgSystem", f"Kosten {ctx.draw(words)}")
    info, body = kid(family, "ECInfo"), kid(family, "ECBody")
    assert info is not None
    assert body is not None
    currency = bill.findtext("{*}Award/{*}AwardInfo/{*}Cur")
    if currency is not None:
        ctx.ensure(info, "Cur", currency)
    for old in list(body):
        body.remove(old)
    source = bill.find("{*}Award/{*}BoQ")
    assert source is not None
    bill_name = source.findtext("{*}BoQInfo/{*}Name") or ""
    targets = referable(bill)
    for name in names:
        item = (
            ctx.draw(st.sampled_from(targets))
            if targets and bill_name.strip()
            else None
        )
        cost_element(ctx, body, name, item, bill_name)
    if embed:
        moved_bill = moved(source, ctx.row.namespace)
        prune(moved_bill, ("GAEB", "ElementalCosting", "BoQ"), T.shape(ctx.row.xsd))
        renamed(moved_bill, {n.get("ID") for n in out.iter("*") if n.get("ID")})
        info.addprevious(moved_bill)
        described(ctx, moved_bill)
        fill(ctx, moved_bill, source)
    resolved(out, family.get("ID"))
    return out


def renamed(bill: Node, taken: set[str | None]) -> None:
    """Fresh IDs for a carried bill whose IDs the host document already uses."""
    names = {
        str(n.get("ID")): f"b{index}"
        for index, n in enumerate(bill.iter("*"))
        if n.get("ID") is not None
    }
    if not set(names) & taken:
        return
    for node in bill.iter("*"):
        for attribute in ("ID", "IDRef"):
            value = node.get(attribute)
            if value is not None and value in names:
                node.set(attribute, names[value])


def element_total(node: Node) -> Decimal | None:
    """Qty x UP rounded half up to cents (§4.6.17 point 1 analog), else IT.

    Lib5x tgCostElement gives no basis for Markup, so an element with a
    markup counts with its stated IT.
    """
    qty, price, markup = (number(node, n) for n in ("Qty", "UP", "Markup"))
    if qty is not None and price is not None and not markup:
        return rounded(qty * price)
    return number(node, "IT")


def elements(root: Node) -> list[Node]:
    return list(root.iter("{*}CostElement"))


def element_number(node: Node, phase: str) -> tuple[str, ...]:
    if phase.endswith(".2"):
        return (*str(scalar(node, "EleNo")).split("."), "")
    return (str(node.get("ElePart")), "")


def references(node: Node) -> tuple[str, ...] | None:
    """The bill position an element names, as a complete OZ (Lib5x tgProjectBoQItemRef)."""
    ref = node.find("{*}RefGroup/{*}ProjectBoQItemRef")
    return (
        None if ref is None else tuple((ref.findtext("{*}BoQItemRNo") or "").split("."))
    )
