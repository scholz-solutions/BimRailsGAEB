"""Calculates the amounts of a GAEB file independently of the library.

It works directly on the XML, uses exact fractions and follows the documentation
of GAEB (chapters 4.5 and 4.6, and the rules for markup items).
"""

from collections.abc import Callable, Iterator
from contextlib import suppress
from copy import deepcopy
from fractions import Fraction
from itertools import chain
from math import floor
from typing import NamedTuple

from gaeb_quantities import as_quantity, determine, evaluate
from gaeb_schemas import is_invoice, is_time_contract
from lxml import etree

Node = etree._Element
Parts = dict[Fraction | None, Fraction]
# The sum of each unit price component, or `None` where it is unknown.
Components = dict[int, Fraction | None]

# The elements that follow an amount in the schema, to insert it at the right place.
BEHIND_ITEM = (
    "VAT PriceInfo TimeQu Description BidComm SumDescr SubDescr "
    "Product AlterBidStatus CostApproach QtyDeterm Sustainability"
)
BEHIND = {
    ("Item", "IT"): BEHIND_ITEM,
    ("AddItem", "IT"): BEHIND_ITEM,
    ("HourItem", "IT"): "Description CtlgAssign",
    ("CostElement", "IT"): "UPFrom UPAvg UPTo RefGroup CostElement",
    ("Property", "ValueQuantityApproach"): "QU Type CAD_ID",
    ("ElementalCosting", "ECInfo"): "ECBody",
    ("BoQ", "BoQInfo"): "BoQBody",
    ("ECInfo", "Totals"): "AddText",
    ("ECCtgy", "Totals"): "CtlgAssign",
    ("MarkupItem", "IT"): "Description CtlgAssign AlterBidStatus",
    ("MarkupItem", "ITMarkup"): "Markup DiscountPcnt IT Description CtlgAssign "
    "AlterBidStatus",
    ("BoQInfo", "Totals"): "Ctlg CtlgSustainability CostType QtyDetermInfo",
    ("BoQCtgy", "Totals"): "AlterBidStatus",
    ("LotGrp", "Totals"): "CtlgAssign",
}
AGREED = {"DiscountPcnt", "DiscountAmt", "TotalLSUM", "VAT"}
# The places of bills of quantities and of the costs of a project.
BILLS = [
    f"{{*}}{kind}/{{*}}BoQ"
    for kind in ("Award", "Invoice", "QtyDeterm", "ElementalCosting")
]
COSTS = "{*}ElementalCosting"
COMPONENTS = range(1, 7)
# The element with the totals, if it is not directly in the entry.
INFO = {"BoQ": "BoQInfo/", "ElementalCosting": "ECInfo/"}
MASTER_MARKUPS = {"MarkupItemOWN", "MarkupItemCTR"}
MARKUPS = {"MarkupItem", *MASTER_MARKUPS}
ENTRIES = {"BoQCtgy", "Item", "HourItem", *MARKUPS, "ECCtgy", "CostElement"}


class TooLargeError(Exception):
    """An amount has more than the 13 digits of the schema."""


class Sums(NamedTuple):
    """The sums of a bill, a category or a lot group."""

    total: Fraction
    net: Fraction
    parts: Parts
    components: Components


def name(node: Node) -> str:
    return etree.QName(node).localname


def text(node: Node | None, path: str) -> str | None:
    steps = [step if step == "*" else f"{{*}}{step}" for step in path.split("/")]
    found = None if node is None else node.find("/".join(steps))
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


def _known_sum(*amounts: Fraction | None) -> Fraction | None:
    """The sum of the amounts, or `None` if one is unknown or it is too large."""
    known = [amount for amount in amounts if amount is not None]
    with suppress(TooLargeError):
        return rounded(Fraction(sum(known))) if len(known) == len(amounts) else None
    return None


class Bill:
    """The amounts of a bill of quantities or a cost determination."""

    def __init__(self, document: Node, root: Node) -> None:
        phase = text(document, "*/DP")
        self.root = root
        # Everything in an invoice counts, because the work was done.
        self.is_invoice = is_invoice(phase or "")
        self.is_3_1 = text(document, "GAEBInfo/Version") == "3.1"
        # Only version 3.1 allows amounts in a tender. Quantity takeoffs and time
        # contracts have none.
        has_none = phase in {"83", "31"} or is_time_contract(phase or "")
        self.has_amounts = self.is_3_1 or not has_none
        nodes = root.iter("{*}Item", "{*}HourItem", "{*}BoQCtgy")
        self.by_id = {node.get("ID"): node for node in nodes}

    def rate(self, node: Node | None) -> Fraction | None:
        """The VAT rate of an entry: its own, or else the inherited one."""
        if node is None:
            return None
        kind = name(node)
        own = "VAT" if kind == "Item" else f"{INFO.get(kind, '')}Totals/VAT"
        rate = number(node, own)
        if node is self.root:
            return rate
        return self.rate(node.getparent()) if rate is None else rate

    def counts(self, node: Node) -> bool:
        above = [it for it in node.iterancestors() if name(it) == "BoQCtgy"]
        return self.is_invoice or not any(self._is_out(it) for it in [node, *above])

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
        kinds = ["BillQty", "Qty"] if self.is_invoice else ["Qty", "BillQty"]
        given = [number(item, kind) for kind in kinds]
        quantity = given[1] if given[0] is None else given[0]
        is_lump_sum = text(item, "LumpSumItem") == "Yes"
        return Fraction(1) if quantity is None and is_lump_sum else quantity

    def priced(self, item: Node, quantity: Fraction | None) -> Fraction | None:
        price = number(item, "UP")
        if price is None or quantity is None:
            return None
        return less(rounded(quantity * price), number(item, "DiscountPcnt"))

    def position(self, node: Node) -> Parts | None:
        """The total of an item or markup item by VAT rates."""
        if name(node) in {"Item", "HourItem"}:
            total = self.priced(node, self.quantity(node))
            return None if total is None else {self.rate(node): total}
        if name(node) == "CostElement":
            total = self.cost(node)
            return None if total is None else {self.rate(node): total}
        markup = number(node, "Markup")
        if markup is None or not self.counts(node):
            # It adds nothing, even if the items it applies to are too large to sum up.
            return {}
        marked = self.marked(node)
        total = rounded(rounded(Fraction(sum(marked.values()))) * markup / 100)
        discount = number(node, "DiscountPcnt")
        return split(marked, less(total, discount), self.rate(node))

    def cost(self, element: Node) -> Fraction | None:
        """The total of a cost element. A given one counts if there is no other."""
        total, given = self.calculated_cost(element), number(element, "IT")
        return rounded(given) if total is None and given is not None else total

    def calculated_cost(self, element: Node) -> Fraction | None:
        quantity, price = number(element, "Qty"), number(element, "UP")
        if quantity is not None and price is not None:
            total = rounded(quantity * price)
        else:
            parts = [self.cost(it) for it in element.iterfind("{*}CostElement")]
            known = [part for part in parts if part is not None]
            if not known:
                return None
            total = rounded(Fraction(sum(known)))
        return rounded(total + rounded(total * (number(element, "Markup") or 0) / 100))

    def replaced(self, item: Node) -> Fraction | None:
        """The total of an item, of which `AddItem` replaces some values."""
        base = self.by_id.get(next(item.iterancestors()).get("IDRef"))
        if base is None or name(base) == "BoQCtgy" or not self.counts(base):
            return self.priced(item, self.quantity(item))
        both = deepcopy(base)
        for kind in ["Qty", "LumpSumItem", "UP", "DiscountPcnt"]:
            own = item.find(f"{{*}}{kind}")
            if own is not None:
                for old in both.findall(f"{{*}}{kind}"):
                    both.remove(old)
                both.append(deepcopy(own))
        quantity = self.quantity(item)
        return self.priced(both, self.quantity(base) if quantity is None else quantity)

    def marked(self, node: Node) -> Parts:
        """The totals of the items that a markup item applies to."""
        if name(node) in MASTER_MARKUPS:
            return self._listed(node, "RefItem")
        kind = text(node, "MarkupType")
        if kind == "ListInSubQty":
            return self._listed(node, "MarkupSubQty/{*}RefItem")
        marked: Parts = {}
        if kind in {"AllInCat", "IdentAsMark"}:
            items = [*self._items_above(node, kind == "IdentAsMark")]
            for item in reversed(items):
                if self.counts(item):
                    add(marked, self.position(item) or {})
        return marked

    def _listed(self, node: Node, path: str) -> Parts:
        listed: Parts = {}
        for reference in node.iterfind(f"{{*}}{path}"):
            item = self.by_id.get(reference.get("IDRef"))
            if item is not None and name(item) != "BoQCtgy" and self.counts(item):
                quantity = number(reference.getparent(), "SubQty")
                quantity = self.quantity(item) if quantity is None else quantity
                total = self.priced(item, quantity)
                add(listed, {} if total is None else {self.rate(item): total})
        return listed

    @staticmethod
    def _items_above(node: Node, is_marked: bool) -> Iterator[Node]:
        siblings = [*node.itersiblings(preceding=True)]
        groups = [
            reversed(it) if name(it) == "MastAgrItems" else [it] for it in siblings
        ]
        has_items = False
        for above in chain(*groups):
            if name(above) == "MarkupItem" and is_marked and has_items:
                return
            if name(above) in {"Item", "HourItem"}:
                has_items = True
                if not is_marked or text(above, "MarkupIt") == "Yes":
                    yield above

    def entries(self, level: Node) -> list[Node]:
        paths = ["BoQBody/*", "BoQBody/{*}Itemlist/*", "ECBody/*"]
        paths.append("BoQBody/{*}Itemlist/{*}MastAgrItems/*")
        nodes = [node for path in paths for node in level.iterfind(f"{{*}}{path}")]
        nodes = [node for node in nodes if name(node) in ENTRIES]
        # The order of the entries decides which rate gets a remaining cent.
        places = {node: i for i, node in enumerate(level.iter())}
        return sorted(nodes, key=places.__getitem__)

    def sums(self, level: Node) -> Sums:
        parts: Parts = {}
        components: Components = {}
        for node in self._summands(level):
            net, shares = self._summand(node)
            add(parts, net)
            for i, share in shares.items():
                components[i] = _known_sum(components.get(i, Fraction(0)), share)
        return self._discounted(level, parts, components)

    def _summand(self, node: Node) -> tuple[Parts, Components]:
        if name(node) in {"BoQCtgy", "ECCtgy"}:
            below = self.sums(node)
            return below.parts, below.components
        return self.position(node) or {}, self._components(node)

    def _summands(self, level: Node) -> list[Node]:
        if name(level) != "LotGrp":
            return [it for it in self.entries(level) if self.counts(it)]
        ids = [it.get("IDRef") for it in level.iterfind("{*}RefLotNo")]
        lots = [self.by_id[id] for id in ids if id in self.by_id]
        return [lot for lot in lots if name(lot) == "BoQCtgy"]

    def _discounted(self, level: Node, parts: Parts, components: Components) -> Sums:
        total = rounded(Fraction(sum(parts.values())))
        above = f"{INFO.get(name(level), '')}Totals"
        net = number(level, f"{above}/TotalLSUM")
        if net is None:
            net = total - (number(level, f"{above}/DiscountAmt") or 0)
            net = less(net, number(level, f"{above}/DiscountPcnt"))
        if total:
            components = {
                i: None if part is None else _known_sum(part * net / total)
                for i, part in components.items()
            }
        return Sums(total, net, split(parts, net, self.rate(level)), components)

    def _components(self, node: Node) -> Components:
        quantity = None if name(node) != "Item" else self.quantity(node)
        prices = {i: number(node, f"UPComp{i}") for i in COMPONENTS}
        shares: Components = {}
        for i, price in prices.items():
            if price is not None and quantity is not None:
                shares[i] = None
                with suppress(TooLargeError):
                    share = rounded(quantity * price)
                    shares[i] = less(share, number(node, "DiscountPcnt"))
        return shares


def bills(document: Node) -> list[Node]:
    """The bills of quantities, and the costs of the project."""
    nodes = [node for path in [*BILLS, COSTS] for node in document.iterfind(path)]
    # An element that only names the phase has no content.
    return [node for node in nodes if [name(it) for it in node] != ["DP"]]


def costs_by_type(document: Node, bill: Node) -> list[Fraction | None]:
    """The costs of each cost type of a bill (chapter 10.3.2)."""
    amounts = Bill(document, bill)
    approaches = [
        it
        for it in bill.iterfind(".//{*}Item/{*}CostApproach")
        if amounts.counts(next(it.iterancestors()))
    ]

    def cost(approach: Node) -> Fraction:
        quantity = amounts.quantity(next(approach.iterancestors()))
        value = number(approach, "Value")
        return rounded((value or Fraction(0)) * (quantity or Fraction(0)))

    costs = []
    for kind in bill.iterfind("{*}BoQInfo/{*}CostType"):
        own = [it for it in approaches if it.get("Key") == kind.get("Key")]
        total = None
        with suppress(TooLargeError):
            total = rounded(Fraction(sum(map(cost, own)))) if own else None
        costs.append(total)
    return costs


def cost_per_unit(approach: Node) -> str | None:
    """The value times the output, divided by the quantity (chapter 10.3.2)."""
    value, quantity = number(approach, "Value"), number(approach, "CostApproachQty")
    if value is None or quantity is None:
        return None
    cost = value * (number(approach, "Performance") or 1) / quantity
    count = floor(abs(cost) * 1000 + Fraction(1, 2))
    return as_quantity(-count if cost < 0 else count, 13)


def calculated(document: Node) -> Node:
    """Returns a copy of the document with the correct quantities and amounts."""
    new = deepcopy(document)
    determine(new)
    _fill_properties(new)
    # The amounts are calculated from the original, which is not changed.
    # Both have the same entries in the same order.
    pairs = zip(bills(document), bills(new), strict=True)
    for old, copy in [*pairs]:
        amounts = Bill(document, old)
        kinds = [f"{{*}}{kind}" for kind in FILLS]
        # The bills in a cost determination are separate.
        both = [
            [node for node in root.iter(kinds) if not _is_in_other(node, root)]
            for root in (old, copy)
        ]
        _fill_totals(amounts, old, copy)
        for before, node in zip(*both, strict=True):
            FILLS[name(node)](amounts, before, node)
    return new


def _is_in_other(node: Node, root: Node) -> bool:
    """Whether the node is in a bill within `root`."""
    above = [name(it) for it in node.iterancestors()]
    return name(root) != "BoQ" and "BoQ" in above


def _fill_properties(document: Node) -> None:
    for node in document.iter("{*}Property"):
        value = evaluate(text(node, "ArithmeticQuantityApproach") or "")
        if value is not None:
            new = _element(node, "ValueQuantityApproach")
            new.text = value
            _put(node, "ValueQuantityApproach", new)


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


def _fill_cost(bill: Bill, before: Node, node: Node) -> None:
    amount = None
    with suppress(TooLargeError):
        if name(node) == "AddItem":
            amount = bill.replaced(before)
        else:
            amount = bill.calculated_cost(before)
            if amount is None:
                return
    _put(node, "IT", None if amount is None else _element(node, "IT", amount))


def _fill_totals(bill: Bill, before: Node, node: Node) -> None:
    entry, info = node, INFO.get(name(node), "").rstrip("/")
    if info:
        # An incomplete file may lack the element that contains the totals.
        found = entry.find(f"{{*}}{info}")
        node = _element(entry, info) if found is None else found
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
    if len(totals) and info and node.getparent() is None:
        _put(entry, info, node)


FILLS = {
    "Item": _fill_position,
    "HourItem": _fill_position,
    "MarkupItem": _fill_position,
    "BoQCtgy": _fill_totals,
    "LotGrp": _fill_totals,
    "ECCtgy": _fill_totals,
    "CostElement": _fill_cost,
    "AddItem": _fill_cost,
}


def _add_vat(totals: Node, sums: Sums, *, is_3_1: bool) -> None:
    taxes = _taxes(sums)
    vat = Fraction(sum(taxes.values()))
    if not is_3_1:
        totals.append(_element(totals, "TotalNet", sums.net))
        known = {i: it for i, it in sums.components.items() if it is not None}
        if known:
            components = _element(totals, "TotalNetUpComp")
            for i, amount in sorted(known.items()):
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
