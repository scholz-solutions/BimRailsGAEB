"""Checks the amounts in a GAEB file with its own figures, as the recipient would.

Each amount has to follow from the figures next to it and one level below it, by the
documentation of GAEB (chapters 4.5, 4.6, 5.2 and 10.3.2, and the rules for markup
items and `TotalNetPart` in the schema).
"""

from collections.abc import Callable, Iterable, Iterator
from copy import deepcopy
from decimal import Decimal
from fractions import Fraction
from itertools import takewhile
from math import floor
from typing import TypeAlias

from gaeb_schemas import XML_SPACE, is_invoice, is_time_contract
from lxml import etree

Node: TypeAlias = etree._Element
# Net amounts by VAT rate. The rate is `None` where it is unknown.
Parts: TypeAlias = dict[Fraction | None, Fraction]

GROUPS = {"BoQBody", "Itemlist", "MastAgrItems", "ECBody"}
LEVELS = {"BoQ", "BoQCtgy", "LotGrp", "ElementalCosting", "ECCtgy"}
ITEMS = {"Item", "HourItem"}
MASTER_MARKUPS = {"MarkupItemOWN", "MarkupItemCTR"}
MARKUPS = {"MarkupItem", *MASTER_MARKUPS}
ENTRIES = {"BoQCtgy", "ECCtgy", "CostElement", *ITEMS, *MARKUPS}
# What the parties agree on, so the library does not calculate it.
AGREED = {"DiscountPcnt", "DiscountAmt", "TotalLSUM", "VAT"}


class UnknownError(Exception):
    """An amount depends on something that is not a number or has too many digits."""


def name(node: Node) -> str:
    return etree.QName(node).localname


def text(node: Node, path: str) -> str | None:
    found = node.find("{*}" + path.replace("/", "/{*}"))
    return None if found is None else (found.text or "").strip(XML_SPACE)


def number(node: Node, path: str) -> Fraction | None:
    value = text(node, path)
    try:
        return None if value is None else Fraction(value)
    except ValueError:
        raise UnknownError from None


def rounded(amount: Fraction | int) -> Fraction:
    """Rounds to the cent, with half a cent rounded away from zero."""
    cents = floor(abs(amount) * 100 + Fraction(1, 2))
    if cents >= 10**13:
        raise UnknownError
    return Fraction(cents if amount >= 0 else -cents, 100)


def less(amount: Fraction, percent: Fraction | None) -> Fraction:
    return rounded(amount * (1 - (percent or Fraction(0)) / 100))


# Returns an amount, or `None` if there is none.
Calculate: TypeAlias = Callable[[], Fraction | None]


def add_up(amounts: Iterable[Fraction | None]) -> Fraction:
    total = Fraction(0)
    for amount in amounts:
        total = rounded(total + (amount or 0))
    return total


def known(calculate: Calculate) -> Fraction | None:
    try:
        return calculate()
    except UnknownError:
        return None


def totals(level: Node) -> Node:
    info = {"BoQ": "BoQInfo", "ElementalCosting": "ECInfo"}.get(name(level))
    found = level.find(f"{{*}}{info}/{{*}}Totals" if info else "{*}Totals")
    return etree.Element("Totals") if found is None else found


def net(level: Node, total: Fraction) -> Fraction:
    """The agreed lump sum, or else the total less the discount."""
    own = totals(level)
    agreed = number(own, "TotalLSUM")
    if agreed is not None:
        after = rounded(agreed)
    else:
        after = rounded(total - (number(own, "DiscountAmt") or 0))
        after = less(after, number(own, "DiscountPcnt"))
    # What this takes off is an amount too, so its digits are limited.
    rounded(total - after)
    return after


def split(parts: Parts, amount: Fraction, rate: Fraction | None) -> Parts:
    """The parts after a discount, by the rules of the schema for `TotalNetPart`."""
    total = sum(parts.values())
    if parts and total == amount:
        return parts
    if not total:
        return {rate: amount}
    discount = total - amount
    left = {it: part - rounded(discount * part / total) for it, part in parts.items()}
    # What rounding leaves over goes to the largest part, or to the higher rate. An
    # unknown rate is the lowest.
    largest = max(parts, key=lambda it: (abs(parts[it]), it is not None, it or 0))
    left[largest] += amount - sum(left.values())
    return left


class Bill:
    """A bill of quantities or a cost determination."""

    def __init__(self, document: Node, root: Node) -> None:
        self.root = root
        phase = document.findtext("*/{*}DP", "").strip(XML_SPACE)
        # Everything that is billed in an invoice counts, because the work was done.
        self.is_invoice = is_invoice(phase)
        self.is_bid = phase == "84"
        self.is_order = phase.startswith(("86", "87"))
        # Only version 3.1 allows amounts in a tender. Quantity takeoffs and time
        # contracts have none.
        self.is_3_1 = text(document, "GAEBInfo/Version") == "3.1"
        has_none = phase in {"83", "31"} or is_time_contract(phase)
        self.has_amounts = self.is_3_1 or not has_none
        nodes = root.iter("{*}Item", "{*}HourItem", "{*}BoQCtgy")
        self.by_id = {node.get("ID"): node for node in nodes}
        entries = root.iter("{*}Item", "{*}MarkupItem", "{*}BoQCtgy")
        # The groups in which an alternative is awarded.
        self.awarded = {
            self._group(node)
            for node in entries
            if text(node, "Accepted") == "AltAccept" and self._serial(node)
        }

    def check(self) -> None:
        for node in self.root.iter("{*}*"):
            above = next(node.iterancestors("{*}BoQ", "{*}ElementalCosting"), None)
            if node is self.root or (above is self.root and name(node) != "BoQ"):
                # The bills in a cost determination have their own check.
                self._check_entry(node)

    def _check_entry(self, node: Node) -> None:
        if name(node) in LEVELS:
            self._check_totals(node)
        if name(node) in {"Item", "HourItem", "MarkupItem", "CostElement"}:
            self._check_amount(node, "IT", lambda: self.total(node))
        if name(node) == "MarkupItem":
            marked = lambda: add_up(self.marked(node).values())
            self._check_amount(node, "ITMarkup", marked)
        if name(node) == "AddItem":
            self._check_amount(node, "IT", lambda: self.replaced(node))

    def _check_amount(self, node: Node, path: str, calculate: Calculate) -> None:
        amount = known(calculate) if self.has_amounts else None
        assert number(node, path) == amount

    @staticmethod
    def _serial(node: Node) -> Fraction | None:
        """The number of an alternative. The base has the number 0."""
        return number(node, "ALNSerNo") or number(node, "ALNBSerNo")

    @staticmethod
    def _group(node: Node) -> tuple[object, Fraction | None]:
        """The group of a base and its alternatives (chapter 4.5.2).

        Items belong together within a category, and categories within a level of the
        bill.
        """
        if name(node) == "BoQCtgy":
            level = len([*node.iterancestors("{*}BoQCtgy")])
            bill = next(node.iterancestors("{*}BoQ"))
            return (bill, level), number(node, "ALNBGroupNo")
        return next(node.iterancestors()), number(node, "ALNGroupNo")

    def counts(self, node: Node) -> bool:
        if self.is_invoice:
            return name(node) not in ITEMS or text(node, "BillQty") is not None
        levels = [node, *node.iterancestors("{*}BoQCtgy")]
        return not self._is_refused(node) and not any(map(self._is_out, levels))

    def _is_refused(self, node: Node) -> bool:
        """Whether the change order does not count, and in a category nothing in it."""
        # The status of an item takes precedence over that of the change order.
        nearest = [node, *node.iterancestors("{*}BoQCtgy")]
        # A cost determination can contain several bills.
        for bill in node.iterancestors("{*}BoQ"):
            nearest += bill.iterfind("{*}BoQInfo")
        status = next(filter(None, (text(it, "COStatus") for it in nearest)), None)
        # An order says what is ordered, and that is only what is approved.
        is_open = self.is_order and status not in {None, "Approved"}
        if not is_open and status not in {"Rejected", "ObjToRecj", "Withdrawn"}:
            return False
        return all(
            "Yes" in (text(it, "NotAppl"), text(it, "NotApplBoQ"))
            or self._is_refused(it)
            for level in node.iterfind("{*}BoQBody")
            for it in self.entries(level)
        )

    def _is_out(self, node: Node) -> bool:
        accepted = text(node, "Accepted")
        is_replaced = self._serial(node) or self._group(node) in self.awarded
        return (
            accepted == "BasReject"
            or (bool(is_replaced) and accepted != "AltAccept")
            or "Yes" in (text(node, "NotAppl"), text(node, "NotApplBoQ"))
            or text(node, "AlterBidStatus") == "N/A"
            # A bid has no marks, but only a unit price for what does not count.
            or (self.is_bid and name(node) != "BoQCtgy" and self._is_unpaid(node))
            or (
                text(node, "Provis") == "WithoutTotal"
                and text(node, "ProvisAccpt") != "Yes"
            )
        )

    def rate(self, node: Node) -> Fraction | None:
        """The VAT rate of an entry: its own, or else the inherited one."""
        own = None
        if name(node) == "Item":
            own = number(node, "VAT")
        elif name(node) in LEVELS:
            own = number(totals(node), "VAT")
        if own is not None or node is self.root:
            return own
        return self.rate(next(node.iterancestors()))

    def entries(self, level: Node) -> Iterator[Node]:
        for node in level:
            if name(node) in GROUPS:
                yield from self.entries(node)
            elif name(node) in ENTRIES:
                yield node

    def summands(self, level: Node) -> list[Node]:
        if name(level) != "LotGrp":
            return [it for it in self.entries(level) if self.counts(it)]
        lots = [self.by_id.get(it.get("IDRef")) for it in level.iterfind("{*}RefLotNo")]
        return [lot for lot in lots if lot is not None and name(lot) == "BoQCtgy"]

    def quantity(self, item: Node) -> Fraction | None:
        if self.is_invoice:
            return number(item, "BillQty")
        kinds = ["Qty", "BillQty"]
        given = [it for kind in kinds if (it := number(item, kind)) is not None]
        if not given and text(item, "LumpSumItem") == "Yes":
            return Fraction(1)
        return given[0] if given else None

    def priced(self, item: Node, quantity: Fraction | None = None) -> Fraction | None:
        quantity = self.quantity(item) if quantity is None else quantity
        price = number(item, "UP")
        if price is None or quantity is None:
            return None
        return self.after_discount(item, quantity * price)

    def after_discount(self, item: Node, amount: Fraction) -> Fraction:
        amount = less(rounded(amount), number(item, "DiscountPcnt"))
        return less(amount, -self.markup(item))

    def markup(self, item: Node) -> Fraction:
        """The markup of a time contract, which is set on one level only.

        The other levels have none or zero. Hourly paid work has none (chapter 5.2).
        """
        nodes = [item, *item.iterancestors("{*}BoQCtgy")]
        given = (number(node, "BidUpDownPct") for node in nodes)
        return (name(item) == "Item" and next(filter(None, given), None)) or Fraction(0)

    def total(self, node: Node) -> Fraction | None:
        """The total of an item, a markup item or a cost element."""
        if name(node) == "CostElement":
            return self._cost(node)
        if name(node) in ITEMS:
            return self.priced(node) if self.counts(node) else None
        return self._marked_up(node) if self.counts(node) else Fraction(0)

    def _marked_up(self, node: Node) -> Fraction:
        markup = number(node, "Markup")
        if not markup:
            return Fraction(0)
        total = rounded(add_up(self.marked(node).values()) * markup / 100)
        return less(total, number(node, "DiscountPcnt"))

    def _is_unpaid(self, node: Node) -> bool:
        """Whether an entry has no total although its figures give one."""
        if name(node) in ITEMS:
            return self.priced(node) is not None and number(node, "IT") is None
        # A markup item that does not count has a total of zero.
        return bool(self._marked_up(node)) and not number(node, "IT")

    def _cost(self, element: Node) -> Fraction | None:
        quantity, price = number(element, "Qty"), number(element, "UP")
        if quantity is not None and price is not None:
            total = rounded(quantity * price)
        else:
            parts = [self._cost(it) for it in element.iterfind("{*}CostElement")]
            if parts == [None] * len(parts):
                # A given total counts only if there is no other.
                return number(element, "IT")
            total = add_up(parts)
        return less(total, -(number(element, "Markup") or Fraction(0)))

    def replaced(self, item: Node) -> Fraction | None:
        """The total of an item, of which `AddItem` replaces some values."""
        base = self.by_id.get(next(item.iterancestors()).get("IDRef"))
        if base is None or name(base) == "BoQCtgy" or not self.counts(base):
            return self.priced(item)
        # The first value counts, which is that of the item if it has one.
        both = etree.Element("Item")
        markup = etree.SubElement(both, "BidUpDownPct")
        markup.text = str(self.markup(item) or self.markup(base))
        both.extend(deepcopy([*item, *base]))
        quantity = self.quantity(item)
        return self.priced(both, self.quantity(base) if quantity is None else quantity)

    def marked(self, node: Node) -> Parts:
        """The totals of the items that a markup item applies to, by VAT rate."""
        if text(node, "MarkupType") is None and name(node) == "MarkupItem":
            # Nothing says which items these are.
            marked = number(node, "ITMarkup")
            if marked is None:
                raise UnknownError
            return {self.rate(node): marked}
        parts: Parts = {}
        for item, quantity in self._marked_items(node):
            total = self.priced(item, quantity) if self.counts(item) else None
            if total is not None:
                rate = self.rate(item)
                parts[rate] = add_up([parts.get(rate), total])
        return parts

    def _marked_items(self, node: Node) -> list[tuple[Node, Fraction | None]]:
        """The items, and the quantities that replace their own."""
        kind = text(node, "MarkupType")
        if name(node) in MASTER_MARKUPS or kind == "ListInSubQty":
            listed = [
                (
                    self.by_id.get(it.get("IDRef")),
                    number(next(it.iterancestors()), "SubQty"),
                )
                for it in node.iter("{*}RefItem")
            ]
            return [(it, q) for it, q in listed if it is not None and name(it) in ITEMS]
        if kind not in {"AllInCat", "IdentAsMark"}:
            return []
        items: list[Node] = []
        is_complete = False
        above = takewhile(
            lambda it: it is not node, self.entries(next(node.iterancestors()))
        )
        for it in above:
            if name(it) in MARKUPS:
                is_complete = kind == "IdentAsMark"
            elif name(it) in ITEMS:
                if is_complete:
                    # The next item after a markup item starts a new selection.
                    items, is_complete = [], False
                if kind == "AllInCat" or text(it, "MarkupIt") == "Yes":
                    items.append(it)
        return [(it, None) for it in items]

    def sum(self, level: Node) -> Fraction:
        if name(level) == "LotGrp" and level.find("{*}RefLotNo") is None:
            # Nothing says which lots these are.
            return number(totals(level), "Total") or Fraction(0)
        return add_up(map(self.net, self.summands(level)))

    def net(self, node: Node) -> Fraction:
        """What an entry adds to the level above it."""
        if name(node) not in LEVELS:
            return self.total(node) or Fraction(0)
        total = number(totals(node), "Total")
        if total is None:
            raise UnknownError
        return net(node, total)

    def component(self, node: Node, i: int) -> Fraction | None:
        """The share of a unit price component in the net amount."""
        if name(node) in LEVELS:
            shares = [self.component(it, i) for it in self.summands(node)]
            if shares == [None] * len(shares):
                return None
            share, total = add_up(shares), number(totals(node), "Total")
            return rounded(share * self.net(node) / total) if total else share
        if name(node) != "Item" or self.priced(node) is None:
            return None
        price, quantity = number(node, f"UPComp{i}"), self.quantity(node)
        if price is None or quantity is None:
            return None
        return self.after_discount(node, quantity * price)

    def parts(self, node: Node) -> Parts:
        """The net amounts by VAT rate."""
        amount = self.net(node)
        parts: Parts = {}
        if name(node) in LEVELS:
            for own in map(self.parts, self.summands(node)):
                for rate, part in own.items():
                    parts[rate] = add_up([parts.get(rate), part])
        elif name(node) in MARKUPS and amount:
            # The markup is taxed like the items it applies to.
            parts = self.marked(node)
        elif name(node) in MARKUPS or self.total(node) is None:
            return {}
        return split(parts, amount, self.rate(node))

    def _check_totals(self, level: Node) -> None:
        """Checks the totals of a bill, a category or a lot group."""
        own = totals(level)
        kinds = {name(it) for it in own}
        total = known(lambda: self.sum(level))
        after = known(lambda: net(level, self.sum(level)))
        if after is None or not self.has_amounts:
            assert kinds <= AGREED
            return
        assert number(own, "Total") == total
        has_discount = kinds & {"DiscountPcnt", "DiscountAmt"}
        is_shown = has_discount and "TotalLSUM" not in kinds
        assert number(own, "TotAfterDisc") == (after if is_shown else None)
        if not self.is_3_1:
            assert number(own, "TotalNet") == after
        if not self.is_3_1:
            for i in range(1, 7):
                share = known(lambda i=i: self.component(level, i))
                assert number(own, f"TotalNetUpComp/UpComp{i}") == share
        self._check_vat(level, after)

    def _check_vat(self, level: Node, after: Fraction) -> None:
        own = totals(level)
        by_rate = self.parts(level)
        parts = {it: part for it, part in by_rate.items() if it is not None}
        is_unknown = bool(by_rate.get(None)) or not parts

        def tax(rate: Fraction) -> Fraction:
            return rounded(parts[rate] * rate / 100)

        vat = None if is_unknown else known(lambda: add_up(map(tax, parts)))
        gross = None if vat is None else known(lambda: rounded(after + vat))
        assert number(own, "TotalGross") == gross
        if self.is_3_1:
            # It has no other figures for the VAT.
            return
        assert number(own, "VATAmount") == vat
        shown = {
            Fraction(it.get("VATPcnt", "")): (
                number(it, "TotalNetPart"),
                number(it, "VATAmount"),
            )
            for it in own.iterfind("{*}VATPart")
        }
        if vat is None:
            assert not shown
        else:
            assert shown == {it: (part, tax(it)) for it, part in parts.items()}


def bills(document: Node) -> list[Bill]:
    """The bills of quantities, and the costs of the project."""
    kinds = ["Award", "Invoice", "QtyDeterm", "ElementalCosting"]
    paths = [*[f"{{*}}{kind}/{{*}}BoQ" for kind in kinds], "{*}ElementalCosting"]
    nodes = [node for path in paths for node in document.iterfind(path)]
    # An element that only names the phase has no content.
    has_content = [node for node in nodes if [name(it) for it in node] != ["DP"]]
    return [Bill(document, node) for node in has_content]


def check_amounts(document: Node) -> None:
    for bill in bills(document):
        bill.check()


def with_quantities(document: Node) -> Node:
    """The document with the quantities that follow from the totals and unit prices."""
    document = deepcopy(document)
    phase = document.findtext("*/{*}DP", "").strip(XML_SPACE)
    if is_invoice(phase) or is_time_contract(phase):
        return document
    for bill in bills(document):
        for item in bill.root.iter("{*}Item", "{*}HourItem"):
            has_quantity = text(item, "LumpSumItem") == "Yes" or any(
                text(item, kind) is not None for kind in ["Qty", "PredQty", "BillQty"]
            )
            quantity = None if has_quantity else _derived_quantity(item)
            if quantity is not None:
                node = etree.Element(f"{{{etree.QName(item).namespace}}}Qty")
                node.text = f"{Decimal(quantity).scaleb(-3):.3f}"
                after = {"QtySplit", "QU", "CtlgAssign", "UP"}
                next(it for it in item if name(it) in after).addprevious(node)
    return document


def _derived_quantity(item: Node) -> int | None:
    """The quantity in thousandths that gives the total of the item."""
    total, price = number(item, "IT"), number(item, "UP")
    discount = number(item, "DiscountPcnt")
    paid = (price or 0) * (1 - (discount or Fraction(0)) / 100)
    if not (total and price and paid):
        return None
    exact = 1000 * total / paid
    nearest = floor(abs(exact) + Fraction(1, 2)) * (1 if exact > 0 else -1)
    if abs(nearest) >= 10**11:
        return None
    # The total was rounded before and after the discount, so a neighbour can fit better.
    for quantity in [nearest, nearest - 1, nearest + 1]:
        amount = quantity * price / 1000
        if known(lambda amount=amount: less(rounded(amount), discount)) == total:
            return quantity
    return nearest


def costs_by_type(document: Node) -> list[Fraction | None]:
    """The costs of each cost type of all bills (chapter 10.3.2)."""
    costs = []
    for bill in bills(document):
        items = [it for it in bill.root.iterfind(".//{*}Item") if bill.counts(it)]
        for kind in bill.root.iterfind("{*}BoQInfo/{*}CostType"):
            path = f"{{*}}CostApproach[@Key='{kind.get('Key')}']"
            own = [
                (bill.quantity(item) or 0) * (number(approach, "Value") or 0)
                for item in items
                for approach in item.iterfind(path)
            ]
            costs.append(
                known(lambda own=own: add_up(map(rounded, own))) if own else None
            )
    return costs
