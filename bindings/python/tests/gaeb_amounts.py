"""Calculates the amounts of a GAEB file independently of the library.

It works directly on the XML, uses exact fractions and follows the documentation
of GAEB (chapters 4.5 and 4.6, and the rules for markup items).
"""

from collections.abc import Callable, Iterator
from contextlib import suppress
from copy import deepcopy
from fractions import Fraction
from math import floor
from typing import NamedTuple

from gaeb_quantities import determine
from lxml import etree

Node = etree._Element
Parts = dict[Fraction | None, Fraction]

# The elements that follow an amount in the schema, to insert it at the right place.
BEHIND = {
    ("Item", "IT"): "VAT PriceInfo TimeQu Description BidComm SumDescr SubDescr "
    "Product AlterBidStatus CostApproach QtyDeterm Sustainability",
    ("MarkupItem", "IT"): "Description CtlgAssign AlterBidStatus",
    ("MarkupItem", "ITMarkup"): "Markup DiscountPcnt IT Description CtlgAssign "
    "AlterBidStatus",
    ("BoQInfo", "Totals"): "Ctlg CtlgSustainability CostType QtyDetermInfo",
    ("BoQCtgy", "Totals"): "AlterBidStatus",
    ("LotGrp", "Totals"): "CtlgAssign",
}
AGREED = {"DiscountPcnt", "DiscountAmt", "TotalLSUM", "VAT"}
COMPONENTS = range(1, 7)


class TooLargeError(Exception):
    """An amount has more than the 13 digits of the schema."""


class Sums(NamedTuple):
    """The sums of a bill, a category or a lot group."""

    total: Fraction
    net: Fraction
    parts: Parts
    components: dict[int, Fraction]


def name(node: Node) -> str:
    return etree.QName(node).localname


def text(node: Node | None, path: str) -> str | None:
    found = (
        None
        if node is None
        else node.find("/".join(f"{{*}}{p}" for p in path.split("/")))
    )
    return None if found is None else (found.text or "").strip()


def number(node: Node | None, path: str) -> Fraction | None:
    value = text(node, path)
    return None if value is None else Fraction(value)


def rounded(amount: Fraction) -> Fraction:
    """Rounds to the cent, with half a cent rounded away from zero."""
    cents = floor(abs(amount) * 100 + Fraction(1, 2))
    if cents >= 10**13:
        raise TooLargeError
    return Fraction(cents if amount >= 0 else -cents, 100)


def less(amount: Fraction, percent: Fraction | None) -> Fraction:
    return rounded(amount * (1 - (percent or Fraction(0)) / 100))


def split(parts: Parts, amount: Fraction, rate: Fraction | None) -> Parts:
    """Splits the amount in proportion to the parts, so that the cents add up."""
    total = sum(parts.values())
    if parts and total == amount:
        return parts
    if total == 0:
        return {rate: amount}
    exact = {key: part * amount / total * 100 for key, part in parts.items()}
    cents = {key: floor(share) for key, share in exact.items()}
    left = int(amount * 100 - sum(cents.values()))
    # `sorted` is stable, so parts with equal remainders keep their order.
    for key in sorted(exact, key=lambda key: cents[key] - exact[key])[:left]:
        cents[key] += 1
    return {key: Fraction(count, 100) for key, count in cents.items()}


def add(parts: Parts, others: Parts) -> None:
    for rate, amount in others.items():
        parts[rate] = rounded(parts.get(rate, Fraction(0)) + amount)


# The places of the bill of quantities. Phase 31 has another one.
BILL, TAKEOFF = "{*}Award/{*}BoQ", "{*}QtyDeterm/{*}BoQ"


class Bill:
    """The amounts of the bill of quantities of a file."""

    def __init__(self, document: Node) -> None:
        phase = text(document, "Award/DP") or "31"
        self.root = document.find(BILL if phase != "31" else TAKEOFF)
        self.is_3_1 = text(document, "GAEBInfo/Version") == "3.1"
        # Only version 3.1 allows amounts in a tender. A quantity takeoff has none.
        self.has_amounts = self.is_3_1 or phase not in {"83", "31"}
        nodes = [] if self.root is None else self.root.iter("{*}Item", "{*}BoQCtgy")
        self.by_id = {node.get("ID"): node for node in nodes}

    def rate(self, node: Node | None) -> Fraction | None:
        """The VAT rate of an entry: its own, or else the inherited one."""
        if node is None:
            return None
        own = {"Item": "VAT", "BoQ": "BoQInfo/Totals/VAT"}
        rate = number(node, own.get(name(node), "Totals/VAT"))
        return self.rate(node.getparent()) if rate is None else rate

    def counts(self, node: Node) -> bool:
        above = [it for it in node.iterancestors() if name(it) == "BoQCtgy"]
        return not any(self._is_out(it) for it in [node, *above])

    def _is_out(self, node: Node) -> bool:
        accepted = text(node, "Accepted")
        serial = number(node, "ALNSerNo") or number(node, "ALNBSerNo")
        return (
            accepted == "BasReject"
            or (bool(serial) and accepted != "AltAccept")
            or "Yes" in (text(node, "NotAppl"), text(node, "NotApplBoQ"))
            or text(node, "AlterBidStatus") == "N/A"
            or (
                text(node, "Provis") == "WithoutTotal"
                and text(node, "ProvisAccpt") != "Yes"
            )
        )

    def quantity(self, item: Node) -> Fraction | None:
        quantity = number(item, "Qty")
        is_lump_sum = text(item, "LumpSumItem") == "Yes"
        return Fraction(1) if quantity is None and is_lump_sum else quantity

    def priced(self, item: Node, quantity: Fraction | None) -> Fraction | None:
        price = number(item, "UP")
        if price is None or quantity is None:
            return None
        return less(rounded(quantity * price), number(item, "DiscountPcnt"))

    def position(self, node: Node) -> Parts | None:
        """The total of an item or markup item by VAT rates."""
        if name(node) == "Item":
            total = self.priced(node, self.quantity(node))
            return None if total is None else {self.rate(node): total}
        markup = number(node, "Markup")
        if markup is None or not self.counts(node):
            # It adds nothing, even if the items it applies to are too large to sum up.
            return {}
        marked = self.marked(node)
        total = rounded(rounded(Fraction(sum(marked.values()))) * markup / 100)
        discount = number(node, "DiscountPcnt")
        return split(marked, less(total, discount), self.rate(node))

    def marked(self, node: Node) -> Parts:
        """The totals of the items that a markup item applies to."""
        kind = text(node, "MarkupType")
        if kind == "ListInSubQty":
            return self._listed(node)
        marked: Parts = {}
        if kind in {"AllInCat", "IdentAsMark"}:
            items = [*self._items_above(node, kind == "IdentAsMark")]
            for item in reversed(items):
                if self.counts(item):
                    add(marked, self.position(item) or {})
        return marked

    def _listed(self, node: Node) -> Parts:
        listed: Parts = {}
        for it in node.iterfind("{*}MarkupSubQty"):
            item = self.by_id.get(next(it.iterfind("{*}RefItem")).get("IDRef"))
            if item is not None and name(item) == "Item" and self.counts(item):
                quantity = number(it, "SubQty")
                quantity = self.quantity(item) if quantity is None else quantity
                total = self.priced(item, quantity)
                add(listed, {} if total is None else {self.rate(item): total})
        return listed

    @staticmethod
    def _items_above(node: Node, is_marked: bool) -> Iterator[Node]:
        has_items = False
        for above in node.itersiblings(preceding=True):
            if name(above) == "MarkupItem" and is_marked and has_items:
                return
            if name(above) == "Item":
                has_items = True
                if not is_marked or text(above, "MarkupIt") == "Yes":
                    yield above

    def entries(self, level: Node) -> list[Node]:
        body = level.find("{*}BoQBody")
        nodes = [] if body is None else [*body, *body.iterfind("{*}Itemlist/*")]
        return [it for it in nodes if name(it) in {"BoQCtgy", "Item", "MarkupItem"}]

    def sums(self, level: Node) -> Sums:
        parts: Parts = {}
        components: dict[int, Fraction] = {}
        for node in self._summands(level):
            net, shares = self._summand(node)
            add(parts, net)
            for i, share in shares.items():
                components[i] = rounded(components.get(i, Fraction(0)) + share)
        return self._discounted(level, parts, components)

    def _summand(self, node: Node) -> tuple[Parts, dict[int, Fraction]]:
        if name(node) == "BoQCtgy":
            below = self.sums(node)
            return below.parts, below.components
        return self.position(node) or {}, self._components(node)

    def _summands(self, level: Node) -> list[Node]:
        if name(level) != "LotGrp":
            return [it for it in self.entries(level) if self.counts(it)]
        ids = [it.get("IDRef") for it in level.iterfind("{*}RefLotNo")]
        lots = [self.by_id[id] for id in ids if id in self.by_id]
        return [lot for lot in lots if name(lot) == "BoQCtgy"]

    def _discounted(
        self, level: Node, parts: Parts, components: dict[int, Fraction]
    ) -> Sums:
        total = rounded(Fraction(sum(parts.values())))
        above = "BoQInfo/Totals" if name(level) == "BoQ" else "Totals"
        net = number(level, f"{above}/TotalLSUM")
        if net is None:
            net = total - (number(level, f"{above}/DiscountAmt") or 0)
            net = less(net, number(level, f"{above}/DiscountPcnt"))
        if total:
            components = {
                i: rounded(part * net / total) for i, part in components.items()
            }
        return Sums(total, net, split(parts, net, self.rate(level)), components)

    def _components(self, node: Node) -> dict[int, Fraction]:
        quantity = None if name(node) != "Item" else self.quantity(node)
        prices = {i: number(node, f"UPComp{i}") for i in COMPONENTS}
        shares = {}
        for i, price in prices.items():
            if price is not None and quantity is not None:
                with suppress(TooLargeError):
                    share = rounded(quantity * price)
                    shares[i] = less(share, number(node, "DiscountPcnt"))
        return shares


def calculated(document: Node) -> Node:
    """Returns a copy of the document with the correct quantities and amounts."""
    old, new = Bill(document), deepcopy(document)
    determine(new)
    if old.root is None:
        return new
    # The amounts are calculated from the original, which is not changed.
    # Both have the same entries in the same order.
    copy = next(new.iterfind(BILL if new.find(BILL) is not None else TAKEOFF))
    kinds = [f"{{*}}{kind}" for kind in ("Item", "MarkupItem", "BoQCtgy", "LotGrp")]
    nodes = [(old.root, copy)]
    nodes += zip(old.root.iter(kinds), copy.iter(kinds), strict=True)
    for before, node in nodes:
        if name(node) in {"Item", "MarkupItem"}:
            _fill_position(old, before, node)
        elif name(node) in {"BoQ", "BoQCtgy", "LotGrp"}:
            _fill_totals(old, before, node)
    return new


def _put(node: Node, kind: str, new: Node | None) -> None:
    for old in node.findall(f"{{*}}{kind}"):
        node.remove(old)
    if new is not None:
        behind = BEHIND[name(node), kind].split()
        places = [i for i, child in enumerate(node) if name(child) in behind]
        node.insert(places[0] if places else len(node), new)


def _element(parent: Node, kind: str, amount: Fraction | None = None) -> Node:
    node = etree.Element(etree.QName(etree.QName(parent).namespace, kind))
    if amount is not None:
        node.text = f"{float(amount):.2f}" if abs(amount) < 10**9 else _long(amount)
    return node


def _long(amount: Fraction) -> str:
    cents = int(abs(amount) * 100)
    return f"{'-' if amount < 0 else ''}{cents // 100}.{cents % 100:02}"


def _sum(calculate: Callable[[Node], Parts | None], node: Node) -> Fraction | None:
    with suppress(TooLargeError):
        parts = calculate(node)
        return None if parts is None else rounded(Fraction(sum(parts.values())))
    return None


def _fill_position(bill: Bill, before: Node, node: Node) -> None:
    amounts = {"IT": _sum(bill.position, before)}
    if name(node) == "MarkupItem":
        amounts["ITMarkup"] = _sum(bill.marked, before)
    elif not bill.counts(before):
        amounts["IT"] = None
    for kind, amount in amounts.items():
        is_known = bill.has_amounts and amount is not None
        _put(node, kind, _element(node, kind, amount) if is_known else None)


def _fill_totals(bill: Bill, before: Node, node: Node) -> None:
    if name(node) == "BoQ":
        node = next(node.iterfind("{*}BoQInfo"), node)
    totals = _element(node, "Totals")
    old = node.find("{*}Totals")
    agreed = {} if old is None else {name(it): it for it in old if name(it) in AGREED}
    vat = agreed.pop("VAT", None)
    sums = None
    if bill.has_amounts:
        with suppress(TooLargeError):
            sums = bill.sums(before)
    if sums is not None:
        totals.append(_element(node, "Total", sums.total))
    totals.extend(agreed.values())
    if sums is not None and agreed and "TotalLSUM" not in agreed:
        totals.append(_element(node, "TotAfterDisc", sums.net))
    if vat is not None:
        totals.append(vat)
    if sums is not None:
        _add_vat(totals, sums, is_3_1=bill.is_3_1)
    _put(node, "Totals", totals if len(totals) else None)


def _add_vat(totals: Node, sums: Sums, *, is_3_1: bool) -> None:
    taxes = _taxes(sums)
    vat = Fraction(sum(taxes.values()))
    if not is_3_1:
        totals.append(_element(totals, "TotalNet", sums.net))
        if sums.components:
            components = _element(totals, "TotalNetUpComp")
            for i, amount in sorted(sums.components.items()):
                components.append(_element(totals, f"UpComp{i}", amount))
            totals.append(components)
        for rate, tax in taxes.items():
            part = _element(totals, "VATPart")
            part.set("VATPcnt", f"{float(rate):.2f}".rstrip("0").rstrip("."))
            part.append(_element(totals, "TotalNetPart", sums.parts[rate]))
            part.append(_element(totals, "VATAmount", tax))
            totals.append(part)
        if taxes:
            totals.append(_element(totals, "VATAmount", vat))
    if taxes:
        with suppress(TooLargeError):
            totals.append(_element(totals, "TotalGross", rounded(sums.net + vat)))


def _taxes(sums: Sums) -> dict[Fraction, Fraction]:
    """The VAT of each rate; empty if a part has no rate or the VAT is too large."""
    parts = {rate: net for rate, net in sums.parts.items() if rate is not None or net}
    taxes = {}
    with suppress(TooLargeError):
        for rate, net in parts.items():
            if rate is not None:
                taxes[rate] = rounded(net * rate / 100)
        rounded(Fraction(sum(taxes.values())))
        return taxes if len(taxes) == len(parts) else {}
    return {}
