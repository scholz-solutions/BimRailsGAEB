"""Invoice amounts recomputed from the contract with Python's decimal.

Nothing here reads a value the library computed: unit prices, discounts,
markup rates and section terms come from the X86 contract, quantities from
the caller, and the arithmetic follows the Fachdokumentationen:

- An item amount is quantity x unit price rounded half up to cents; a
  percentage discount applies to that rounded amount and is rounded again
  (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 points 1, 2, 6, 7).
- A markup is billed proportionally (3.2 §8.4.10, 3.3/3.4 §§8.1.3.9,
  8.2.2.9): its basis is the billed amounts it refers to (MarkupItem rules
  1-3 of 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3) and its amount the rounded
  percentage of that basis. AllInCat and IdentAsMark take the items since
  the previous group of markups, as the published BVBS AVA 3.3 X86 does
  (1.30.20.40/50/70: 1400, 1400, 100). A ListInSubQty entry with SubQty
  covers that share of the contract Qty, so its basis is the billed amount
  times SubQty / Qty, rounded half up to cents.
- A section total is the sum of its rounded amounts; its net applies the
  section's discount or lump sum and carries upwards (§2.1.2, §4.6.17 point 5).
"""

from collections.abc import Mapping
from dataclasses import dataclass, field
from decimal import ROUND_HALF_UP, Decimal, localcontext

from lxml import etree as ET

Node = ET._Element
CENT = Decimal("0.01")


def local(node: Node) -> str:
    return ET.QName(node).localname


def value(node: Node | None, name: str) -> Decimal | None:
    found = None if node is None else node.find(f"{{*}}{name}")
    if found is None or not (found.text or "").strip():
        return None
    return Decimal(found.text.strip())  # type: ignore[union-attr]


def rounded(amount: Decimal) -> Decimal:
    return amount.quantize(CENT, ROUND_HALF_UP)


def discounted(amount: Decimal, percent: Decimal | None) -> Decimal:
    """§4.6.17 points 6, 7: the discount applies to the rounded amount."""
    amount = rounded(amount)
    if percent is None:
        return amount
    return rounded(amount * (1 - percent / 100))


@dataclass
class Expected:
    """Billed amounts by ID: item and markup totals, markup bases, section totals."""

    amounts: dict[str, Decimal] = field(default_factory=dict)
    bases: dict[str, Decimal] = field(default_factory=dict)
    totals: dict[str, Decimal] = field(default_factory=dict)
    # Net after the section's discount, where the contract states one.
    nets: dict[str, Decimal] = field(default_factory=dict)
    # Lines whose amount the contract does not determine (no unit price, a
    # listed basis with partial quantities or an unbilled reference).
    undetermined: set[str] = field(default_factory=set)


class Recompute:
    """Walk the billed structure of an invoice with the contract's terms."""

    def __init__(
        self, contract: Node, quantities: Mapping[str, Decimal], expected: Expected
    ) -> None:
        self.terms = {n.get("ID"): n for n in contract.iter("*") if n.get("ID")}
        self.quantities = quantities
        self.out = expected

    def item(self, node: Node) -> Decimal | None:
        ident = node.get("ID") or ""
        term = self.terms.get(ident)
        price = value(term, "UP")
        quantity = self.quantities.get(ident)
        if price is None or quantity is None:
            self.out.undetermined.add(ident)
            return None
        amount = discounted(quantity * price, value(term, "DiscountPcnt"))
        self.out.amounts[ident] = amount
        return amount

    def listed(self, entry: Node) -> Decimal | None:
        """A listed position, or the share SubQty / contract Qty of its billed amount."""
        ref = entry.find("{*}RefItem")
        ident = "" if ref is None else ref.get("IDRef") or ""
        amount = self.out.amounts.get(ident)
        sub = value(entry, "SubQty")
        if amount is None or sub is None:
            return amount
        whole = value(self.terms.get(ident), "Qty")
        if not whole:
            return None
        return rounded(amount * sub / whole)

    def basis(
        self, node: Node, run: list[tuple[bool, Decimal | None]]
    ) -> Decimal | None:
        term = self.terms.get(node.get("ID") or "")
        kind = (term.findtext("{*}MarkupType") if term is not None else "") or ""
        if kind == "AllInCat":
            parts = [amount for _, amount in run]
        elif kind == "IdentAsMark":
            parts = [amount for marked, amount in run if marked]
        elif kind == "ListInSubQty" and term is not None:
            parts = [self.listed(r) for r in term.findall("{*}MarkupSubQty")]
        else:
            return None
        if any(p is None for p in parts):
            return None
        return sum((p for p in parts if p is not None), Decimal(0))

    def markup(
        self, node: Node, run: list[tuple[bool, Decimal | None]]
    ) -> Decimal | None:
        ident = node.get("ID") or ""
        term = self.terms.get(ident)
        basis = self.basis(node, run)
        rate = value(term, "Markup")
        if basis is None or rate is None:
            self.out.undetermined.add(ident)
            return None
        self.out.bases[ident] = basis
        amount = discounted(basis * rate / 100, value(term, "DiscountPcnt"))
        self.out.amounts[ident] = amount
        return amount

    def rows(self, itemlist: Node) -> list[Decimal | None]:
        parts: list[Decimal | None] = []
        run: list[tuple[bool, Decimal | None]] = []
        after_markup = False
        # ListInSubQty may refer to items further down: price items first.
        rows = [r for r in itemlist if isinstance(r.tag, str)]
        for row in rows:
            if local(row) == "Item":
                self.item(row)
        for row in rows:
            if local(row) == "Item":
                if after_markup:
                    run, after_markup = [], False
                term = self.terms.get(row.get("ID") or "")
                marked = term is not None and term.findtext("{*}MarkupIt") == "Yes"
                amount = self.out.amounts.get(row.get("ID") or "")
                run.append((marked, amount))
                parts.append(amount)
            elif local(row) == "MarkupItem":
                after_markup = True
                parts.append(self.markup(row, run))
        return parts

    def section(self, node: Node) -> Decimal | None:
        body = node.find("{*}BoQBody")
        if body is None:
            return None
        itemlist = body.find("{*}Itemlist")
        if itemlist is not None:
            parts = self.rows(itemlist)
        else:
            parts = [self.section(c) for c in body.findall("{*}BoQCtgy")]
        ident = node.get("ID") or ""
        if any(p is None for p in parts):
            self.out.undetermined.add(ident)
            return None
        total = sum((p for p in parts if p is not None), Decimal(0))
        self.out.totals[ident] = total
        term = self.terms.get(ident)
        holder = term
        if term is not None and local(node) == "BoQ":
            holder = term.find("{*}BoQInfo")
        totals = None if holder is None else holder.find("{*}Totals")
        lump = value(totals, "TotalLSUM")
        percent = value(totals, "DiscountPcnt")
        fixed = value(totals, "DiscountAmt")
        if lump is not None:
            return lump
        if percent is not None:
            net = discounted(total, percent)
        elif fixed is not None:
            net = total - fixed
        else:
            return total
        self.out.nets[ident] = net
        return net


def expected(
    contract: Node, invoice: Node, quantities: Mapping[str, Decimal]
) -> Expected:
    """Amounts of the lines the invoice bills, from the contract's terms."""
    out = Expected()
    with localcontext() as context:
        context.prec = 80
        walk = Recompute(contract, quantities, out)
        for bill in invoice.iter("{*}BoQ"):
            walk.section(bill)
    return out
