"""Python bindings for bimrails-gaeb: lossless GAEB DA XML 3.1–3.4 documents.

Read a document with ``Document(data)``, inspect ``document.model()``, and
derive, convert or edit it. Amounts cross the boundary exactly as
``decimal.Decimal``, never as float. Document operations release the GIL.

Exceptions:

- GaebError (a ValueError subclass) for everything the GAEB core rejects:
  unsupported versions or phases, invalid dates, documents that cannot be
  read, failed checks. ``code``, ``message``, ``rule_source``, ``path``,
  ``oz``, ``line`` and ``column`` describe the cause.
- OSError subclasses for files: ``Schema(path)`` raises FileNotFoundError,
  PermissionError or OSError.
- TypeError for an argument of the wrong type and ValueError for an unusable
  argument value (a non-finite decimal, a decimal longer than 1024 characters
  in plain notation, two keys that convert to the same key). The message
  names the argument, and for a container the entry.
- ReferenceError from an ``Element`` whose element was deleted.

Value classes (Profile, Diagnostic, Field, Bidder, Line, Loss, Difference and
the amount records) are immutable, compare and hash by content, and pickle;
their ``repr`` evaluates to an equal object given ``from decimal import
Decimal``. Decimals inside them compare by spelling: ``Decimal('1.0')`` and
``Decimal('1.00')`` differ, as GAEB documents keep trailing zeroes.
"""

from collections.abc import Mapping, Sequence
from decimal import Decimal
from os import PathLike
from typing import Any, Literal, TypeAlias, final

# collections.abc.Buffer needs Python 3.12; the floor is 3.11.
_Bytes: TypeAlias = bytes | bytearray | memoryview

__all__ = [
    "Award",
    "BidRow",
    "BidStatistics",
    "Bidder",
    "BillEdit",
    "BillEntry",
    "BillTotal",
    "BusinessRule",
    "CallOffLine",
    "Conversion",
    "CostApproach",
    "Derivation",
    "Diagnostic",
    "Difference",
    "Document",
    "Editor",
    "Element",
    "ElementalCosting",
    "Field",
    "GaebError",
    "Indicator",
    "Invoice",
    "Line",
    "LineAmounts",
    "Loss",
    "Measurement",
    "Offer",
    "Order",
    "OrderPrice",
    "Profile",
    "QtyDeterm",
    "Reconciliation",
    "Schema",
    "SubBid",
    "Takeoff",
    "bid_subtotal",
    "business_rules",
    "line_amounts",
    "profiles",
    "version",
]

def version() -> str:
    """Return the version of the underlying Rust crate."""

@final
class Profile:
    """A supported DA XML identity: version, phase, namespace and family.

    ``Profile(version=..., phase=...)`` raises GaebError for an unknown pair.
    """

    def __new__(cls, *, version: str, phase: str) -> Profile: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def version(self) -> str: ...
    @property
    def phase(self) -> str: ...
    @property
    def namespace(self) -> str: ...
    @property
    def family(self) -> str: ...

def profiles() -> list[Profile]: ...

@final
class BusinessRule:
    """A registered business rule with its reference, severity and scope.

    Raises ValueError if ``severity`` is neither ``"error"`` nor ``"hint"``.
    """

    def __new__(
        cls,
        *,
        code: str,
        source: str,
        message: str,
        severity: Literal["error", "hint"],
        versions: Sequence[str],
        phases: Sequence[str],
    ) -> BusinessRule: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def code(self) -> str: ...
    @property
    def source(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def severity(self) -> Literal["error", "hint"]: ...
    @property
    def versions(self) -> tuple[str, ...]: ...
    @property
    def phases(self) -> tuple[str, ...]: ...

def business_rules() -> list[BusinessRule]: ...

@final
class Diagnostic:
    """A finding or failure, at an element path and OZ where they exist.

    Only a file that is not well-formed XML has line and column instead.
    """

    def __new__(
        cls,
        *,
        code: str,
        message: str,
        severity: Literal["error", "hint"] = "error",
        rule_source: str | None = None,
        path: str | None = None,
        oz: str | None = None,
        line: int | None = None,
        column: int | None = None,
    ) -> Diagnostic: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def code(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def severity(self) -> Literal["error", "hint"]: ...
    @property
    def rule_source(self) -> str | None: ...
    @property
    def path(self) -> str | None: ...
    @property
    def oz(self) -> str | None: ...
    @property
    def line(self) -> int | None: ...
    @property
    def column(self) -> int | None: ...

class GaebError(ValueError):
    """A GAEB diagnostic that stopped an operation."""

    code: str
    message: str
    severity: Literal["error", "hint"]
    rule_source: str | None
    path: str | None
    oz: str | None
    line: int | None
    column: int | None

@final
class Field:
    """A decimal occurrence paired with its unmodified character data."""

    def __new__(cls, *, name: str, offset: int, lexical: str) -> Field: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def name(self) -> str: ...
    @property
    def offset(self) -> int: ...
    @property
    def lexical(self) -> str: ...
    @property
    def value(self) -> Decimal: ...

@final
class Bidder:
    """A bidder, owner or site address."""

    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def __new__(cls, name: str, street: str, postal_code: str, city: str) -> Bidder: ...
    @property
    def name(self) -> str: ...
    @property
    def street(self) -> str: ...
    @property
    def postal_code(self) -> str: ...
    @property
    def city(self) -> str: ...

@final
class CallOffLine:
    """One ordered service of a call-off (X86ZE)."""

    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def __new__(
        cls,
        source_id: str,
        *,
        id: str | None = None,
        quantity: Decimal | None = None,
        material: Decimal | None = None,
        references: Sequence[str] | None = None,
    ) -> CallOffLine: ...
    @property
    def source_id(self) -> str: ...
    @property
    def id(self) -> str | None: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def material(self) -> Decimal | None: ...
    @property
    def references(self) -> tuple[str, ...]: ...

@final
class Indicator:
    """Values for one sustainability indicator (GAEB 3.4 §11.1.2)."""

    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def __new__(
        cls,
        value: Decimal | None = None,
        *,
        unit: str | None = None,
        conversion_factor: Decimal | None = None,
        stages: Mapping[str, Decimal] | None = None,
        source: str | None = None,
        comment: str | None = None,
    ) -> Indicator: ...
    @property
    def value(self) -> Decimal | None: ...
    @property
    def unit(self) -> str | None: ...
    @property
    def conversion_factor(self) -> Decimal | None: ...
    @property
    def stages(self) -> dict[str, Decimal]: ...
    @property
    def source(self) -> str | None: ...
    @property
    def comment(self) -> str | None: ...

@final
class SubBid:
    """Bidder entries for one numbered subdescription."""

    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def __new__(
        cls,
        price: Decimal | None = None,
        quantity: Decimal | None = None,
        components: Sequence[Decimal | None] = (),
    ) -> SubBid: ...
    @property
    def price(self) -> Decimal | None: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def components(self) -> tuple[Decimal | None, ...]: ...

@final
class OrderPrice:
    """Supplier prices of one order item."""

    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def __new__(
        cls,
        net_price: Decimal | None = None,
        price_basis: Decimal | None = None,
        offer_price: Decimal | None = None,
    ) -> OrderPrice: ...
    @property
    def net_price(self) -> Decimal | None: ...
    @property
    def price_basis(self) -> Decimal | None: ...
    @property
    def offer_price(self) -> Decimal | None: ...

@final
class Offer:
    """One bid's entry in a row of the price table."""

    def __new__(
        cls,
        *,
        not_offered: bool = False,
        quantity: Decimal | None = None,
        unit_price: Decimal | None = None,
        markup_percent: Decimal | None = None,
        contribution: Decimal | None = None,
    ) -> Offer: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def not_offered(self) -> bool: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def unit_price(self) -> Decimal | None: ...
    @property
    def markup_percent(self) -> Decimal | None: ...
    @property
    def contribution(self) -> Decimal | None: ...

@final
class BidStatistics:
    """Count, minimum, maximum and mean of a row's offered unit prices."""

    def __new__(
        cls, *, count: int, minimum: Decimal, maximum: Decimal, mean: Decimal
    ) -> BidStatistics: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def count(self) -> int: ...
    @property
    def minimum(self) -> Decimal: ...
    @property
    def maximum(self) -> Decimal: ...
    @property
    def mean(self) -> Decimal: ...

@final
class BidRow:
    """One row of the price table that ``Award.compare_bids`` returns."""

    def __new__(
        cls,
        *,
        categories: Sequence[str],
        item: str,
        index: str | None = None,
        offers: Sequence[Offer] = (),
    ) -> BidRow: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def statistics(self) -> BidStatistics | None: ...
    @property
    def categories(self) -> tuple[str, ...]: ...
    @property
    def item(self) -> str: ...
    @property
    def index(self) -> str | None: ...
    @property
    def offers(self) -> tuple[Offer, ...]: ...

@final
class CostApproach:
    """One cost approach of an item."""

    def __new__(
        cls,
        *,
        item_id: str,
        key: str,
        unit: str,
        quantity: Decimal | None = None,
        performance: Decimal | None = None,
        value: Decimal | None = None,
        unit_cost: Decimal | None = None,
    ) -> CostApproach: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def item_id(self) -> str: ...
    @property
    def key(self) -> str: ...
    @property
    def unit(self) -> str: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def performance(self) -> Decimal | None: ...
    @property
    def value(self) -> Decimal | None: ...
    @property
    def unit_cost(self) -> Decimal | None: ...

@final
class Reconciliation:
    """Item totals of two documents side by side."""

    def __new__(
        cls,
        *,
        categories: Sequence[str],
        item: str,
        index: str | None = None,
        left: Decimal | None = None,
        right: Decimal | None = None,
        difference: Decimal | None = None,
    ) -> Reconciliation: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def categories(self) -> tuple[str, ...]: ...
    @property
    def item(self) -> str: ...
    @property
    def index(self) -> str | None: ...
    @property
    def left(self) -> Decimal | None: ...
    @property
    def right(self) -> Decimal | None: ...
    @property
    def difference(self) -> Decimal | None: ...

@final
class Takeoff:
    """One quantity takeoff row."""

    def __new__(
        cls,
        *,
        row: str,
        address: str,
        explanation: str,
        image: str | None = None,
        value: Decimal | None = None,
    ) -> Takeoff: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def row(self) -> str: ...
    @property
    def address(self) -> str: ...
    @property
    def explanation(self) -> str: ...
    @property
    def image(self) -> str | None: ...
    @property
    def value(self) -> Decimal | None: ...

@final
class Measurement:
    """The measured quantity of one position with its takeoff rows."""

    def __new__(
        cls,
        *,
        id: str,
        categories: Sequence[str],
        item: str,
        index: str | None = None,
        rows: Sequence[Takeoff] = (),
        total: Decimal | None = None,
        stated: Decimal | None = None,
        estimated: bool = False,
    ) -> Measurement: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def id(self) -> str: ...
    @property
    def categories(self) -> tuple[str, ...]: ...
    @property
    def item(self) -> str: ...
    @property
    def index(self) -> str | None: ...
    @property
    def rows(self) -> tuple[Takeoff, ...]: ...
    @property
    def total(self) -> Decimal | None: ...
    @property
    def stated(self) -> Decimal | None: ...
    @property
    def estimated(self) -> bool: ...

@final
class BillTotal:
    """Net and gross amount of one bill."""

    def __new__(
        cls, *, id: str, net: Decimal | None = None, gross: Decimal | None = None
    ) -> BillTotal: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def id(self) -> str: ...
    @property
    def net(self) -> Decimal | None: ...
    @property
    def gross(self) -> Decimal | None: ...

@final
class Loss:
    """Content that a conversion or derivation could not carry over."""

    def __new__(cls, *, path: str, reason: str, oz: str | None = None) -> Loss: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def path(self) -> str: ...
    @property
    def oz(self) -> str | None: ...
    @property
    def reason(self) -> str: ...

@final
class Conversion:
    """A converted document, the content it lost, and open findings."""

    @property
    def document(self) -> Document: ...
    @property
    def losses(self) -> tuple[Loss, ...]: ...
    @property
    def open(self) -> tuple[Diagnostic, ...]: ...

@final
class Derivation:
    """A follow-up document, the content it lost, and open findings."""

    @property
    def document(self) -> Document: ...
    @property
    def losses(self) -> tuple[Loss, ...]: ...
    @property
    def open(self) -> tuple[Diagnostic, ...]: ...

@final
class Difference:
    """One content difference between two documents."""

    def __new__(
        cls, *, path: str, before: str | None = None, after: str | None = None
    ) -> Difference: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def path(self) -> str: ...
    @property
    def before(self) -> str | None: ...
    @property
    def after(self) -> str | None: ...

@final
class Line:
    """One position line; amounts keep the document's spelling."""

    def __new__(
        cls,
        *,
        id: str | None = None,
        categories: Sequence[str] = (),
        item: str | None = None,
        index: str | None = None,
        source: str | None = None,
        quantity: Decimal | None = None,
        unit_price: Decimal | None = None,
        total: Decimal | None = None,
    ) -> Line: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def id(self) -> str | None: ...
    @property
    def categories(self) -> tuple[str, ...]: ...
    @property
    def item(self) -> str | None: ...
    @property
    def index(self) -> str | None: ...
    @property
    def source(self) -> str | None: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def unit_price(self) -> Decimal | None: ...
    @property
    def total(self) -> Decimal | None: ...

@final
class Award:
    """The model of an Award document: a bill of quantities and its phase."""

    @property
    def name(self) -> str | None: ...
    @property
    def project(self) -> str | None: ...
    @property
    def project_id(self) -> str | None: ...
    @property
    def currency(self) -> str | None: ...
    @property
    def lines(self) -> tuple[Line, ...]: ...
    def export_tender(
        self, date: str, program: str, *, boq_id: str | None = None
    ) -> tuple[Derivation, Derivation]: ...
    def request_supplement(
        self,
        date: str,
        program: str,
        *,
        items: Sequence[str] | None = None,
        boq_id: str | None = None,
    ) -> Derivation: ...
    def prepare_bid(
        self,
        date: str,
        program: str,
        *,
        bidder: Bidder | None = None,
        prices: Mapping[str, Decimal] | None = None,
        quantities: Mapping[str, Decimal] | None = None,
        markups: Mapping[str, Decimal] | None = None,
        complements: Mapping[tuple[str, str], str] | None = None,
        components: Mapping[str, Sequence[Decimal | None]] | None = None,
        vat: Decimal | None = None,
        sustainability: Mapping[tuple[str, str], Indicator] | None = None,
        comments: Mapping[str, Sequence[str]] | None = None,
        discounts: Mapping[str, Decimal] | None = None,
        section_discounts: Mapping[str, Decimal] | None = None,
        section_amounts: Mapping[str, Decimal] | None = None,
        not_offered: Sequence[str] | None = None,
        subitems: Mapping[tuple[str, int], SubBid] | None = None,
        sub_complements: Mapping[tuple[str, int, str], str] | None = None,
    ) -> Derivation: ...
    def prepare_alternative(
        self,
        date: str,
        program: str,
        *,
        statuses: Mapping[str, str] | None = None,
        permitted: bool = False,
        reference_name: str | None = None,
        bidder: Bidder | None = None,
        prices: Mapping[str, Decimal] | None = None,
        quantities: Mapping[str, Decimal] | None = None,
        markups: Mapping[str, Decimal] | None = None,
        complements: Mapping[tuple[str, str], str] | None = None,
        components: Mapping[str, Sequence[Decimal | None]] | None = None,
        vat: Decimal | None = None,
        sustainability: Mapping[tuple[str, str], Indicator] | None = None,
        comments: Mapping[str, Sequence[str]] | None = None,
        discounts: Mapping[str, Decimal] | None = None,
        section_discounts: Mapping[str, Decimal] | None = None,
        section_amounts: Mapping[str, Decimal] | None = None,
        subitems: Mapping[tuple[str, int], SubBid] | None = None,
        sub_complements: Mapping[tuple[str, int, str], str] | None = None,
    ) -> Derivation: ...
    def prepare_estimate(
        self,
        date: str,
        program: str,
        *,
        prices: Mapping[str, Decimal] | None = None,
        markups: Mapping[str, Decimal] | None = None,
        quantities: Mapping[str, Decimal] | None = None,
    ) -> Derivation: ...
    def award_bid(
        self,
        bid: Document,
        date: str,
        program: str,
        *,
        contract_number: str | None = None,
        contract_date: str | None = None,
        owner: Bidder | None = None,
        alternatives: Mapping[str, str] | None = None,
        provisional: Mapping[str, bool] | None = None,
        supplements: Mapping[str, str] | None = None,
        reference: tuple[str, Document] | None = None,
    ) -> Derivation: ...
    def prepare_inquiry(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        articles: Mapping[tuple[str, int], Decimal | None] | None = None,
    ) -> Derivation: ...
    def bid_totals(self, bid: Document) -> list[tuple[str, Decimal | None]]: ...
    def contract_amounts(self) -> list[tuple[str, Decimal | None]]: ...
    def bill_totals(self) -> list[BillTotal]: ...
    def check_award(
        self,
        bid: Document,
        contract: Document,
        *,
        reference: tuple[str, Document] | None = None,
    ) -> list[Diagnostic]: ...
    def prepare_invoice(
        self,
        phase: str,
        date: str,
        program: str,
        *,
        quantities: Mapping[str, Decimal] | None = None,
        details: Document | None = None,
    ) -> Derivation: ...
    def import_calculation(
        self, calculation: Document, date: str, program: str
    ) -> Derivation: ...
    def check_invoice(self, reply: Document) -> list[Diagnostic]: ...
    def check_confirmation(self, reply: Document) -> list[Diagnostic]: ...
    def prepare_time_bid(
        self,
        date: str,
        program: str,
        *,
        time: str | None = None,
        program_name: str | None = None,
        bid_date: str | None = None,
        bidder: Bidder | None = None,
        percentages: Mapping[str, Decimal] | None = None,
        prices: Mapping[str, Decimal] | None = None,
        markups: Mapping[str, Decimal] | None = None,
    ) -> Derivation: ...
    def check_time_bid(self, bid: Document) -> list[Diagnostic]: ...
    def award_time_bid(
        self,
        bid: Document,
        date: str,
        program: str,
        *,
        time: str | None = None,
        program_name: str | None = None,
        agreement_date: str | None = None,
    ) -> Derivation: ...
    def check_time_award(
        self, bid: Document, contract: Document
    ) -> list[Diagnostic]: ...
    def prepare_call_off(
        self,
        date: str,
        program: str,
        *,
        time: str | None = None,
        program_name: str | None = None,
        contract_number: str | None = None,
        contract_date: str | None = None,
        bill_date: str | None = None,
        start: str | None = None,
        end: str | None = None,
        sites: Sequence[Bidder] | None = None,
        lines: Sequence[CallOffLine] | None = None,
        award_number: str | None = None,
    ) -> Derivation: ...
    def check_call_off(self, order: Document) -> list[Diagnostic]: ...
    def check_alternative(self, bid: Document) -> list[Diagnostic]: ...
    def check_difference_bid(
        self, bid: Document, reference_name: str
    ) -> list[Diagnostic]: ...
    def check_bid(self, bid: Document) -> list[Diagnostic]: ...
    def compare_bids(self, bids: Sequence[Document]) -> list[BidRow]: ...
    def prepare_invoice_without_items(
        self,
        phase: str,
        date: str,
        program: str,
        *,
        details: Document | None = None,
    ) -> Derivation: ...
    def item(
        self,
        id: str,
        number: str,
        quantity: Decimal,
        unit: str,
        short_text: str,
        index: str | None = None,
    ) -> BillEntry: ...
    def category(self, id: str, *, number: str, label: str) -> BillEntry: ...
    def editor(self, schema: Schema) -> Editor: ...
    def check_measurements(self, reply: Document) -> list[Diagnostic]: ...
    def prepare_measurements(
        self, date: str, program: str, *, method: str | None = None
    ) -> Derivation: ...
    def measurements(self) -> list[Measurement]: ...
    def item_amounts(self) -> list[tuple[str, Decimal | None]]: ...
    def reconcile_items(self, other: Document) -> list[Reconciliation]: ...
    def cost_approaches(self) -> list[CostApproach]: ...
    def check_calculation(self, calculation: Document) -> list[Diagnostic]: ...

@final
class Invoice:
    """The model of an Invoice document."""

    @property
    def lines(self) -> tuple[Line, ...]: ...
    def check_measurements(self, reply: Document) -> list[Diagnostic]: ...
    def prepare_measurements(
        self, date: str, program: str, *, method: str | None = None
    ) -> Derivation: ...
    def measurements(self) -> list[Measurement]: ...

@final
class Order:
    """The model of an Order document."""

    @property
    def lines(self) -> tuple[Line, ...]: ...
    def prepare_purchase(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        call_order: str | None = None,
        quantities: Mapping[str, Decimal] | None = None,
    ) -> Derivation: ...
    def prepare_order_reply(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        prices: Mapping[str, OrderPrice] | None = None,
        unavailable: Sequence[str] | None = None,
    ) -> Derivation: ...
    def check_order(self, reply: Document) -> list[Diagnostic]: ...

@final
class QtyDeterm:
    """The model of a QtyDeterm (quantity determination) document."""

    @property
    def lines(self) -> tuple[Line, ...]: ...
    def add_takeoffs(
        self, schema: Schema, date: str, program: str, rows: Mapping[str, Sequence[str]]
    ) -> Document: ...
    def measurements(self) -> list[Measurement]: ...

@final
class ElementalCosting:
    """The model of an ElementalCosting document."""

    @property
    def currency(self) -> str | None: ...
    def item_amounts(self) -> list[tuple[str, Decimal | None]]: ...
    def reconcile_items(self, other: Document) -> list[Reconciliation]: ...
    def cost_approaches(self) -> list[CostApproach]: ...
    def check_calculation(self, calculation: Document) -> list[Diagnostic]: ...

@final
class Document:
    """An immutable GAEB DA XML document.

    ``Document(data)`` never raises for malformed content: parsing and identity
    problems appear in ``diagnostics``. ``model()``, ``diagnostics`` and
    ``decimals`` are built on first use. Documents pickle as their bytes.
    """

    def model(self) -> Award | Invoice | Order | QtyDeterm | ElementalCosting: ...
    def __new__(cls, data: _Bytes) -> Document: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    def to_bytes(self) -> bytes: ...
    def as_bytes(self) -> bytes: ...
    def derive(
        self, phase: str, date: str, program: str, *, boq_id: str | None = None
    ) -> Derivation: ...
    def convert(self, version: str) -> Conversion: ...
    def convert_release(self, version: str, release: str) -> Conversion: ...
    def reissue(self, schema: Schema, *, date: str, program: str) -> Document: ...
    def differences(self, other: Document) -> list[Difference]: ...
    def check_rules(self) -> list[Diagnostic]: ...
    @property
    def version(self) -> str: ...
    @property
    def phase(self) -> str: ...
    @property
    def namespace(self) -> str: ...
    @property
    def family(self) -> str: ...
    @property
    def diagnostics(self) -> tuple[Diagnostic, ...]: ...
    @property
    def warnings(self) -> tuple[Diagnostic, ...]: ...
    @property
    def decimals(self) -> tuple[Field, ...]: ...

@final
class Element:
    """A handle to one element; raises ReferenceError once it is deleted."""

    def entry(self, id: str, *, number: str, index: str | None = None) -> BillEntry: ...
    def to_bytes(self) -> bytes: ...

@final
class BillEntry:
    @staticmethod
    def read(data: _Bytes) -> BillEntry: ...

@final
class BillEdit:
    @staticmethod
    def renumber(id: str, *, number: str, index: str | None = None) -> BillEdit: ...
    @staticmethod
    def remove(id: str) -> BillEdit: ...
    @staticmethod
    def insert_before(id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def replace(id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def append(parent_id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def move_before(id: str, *, anchor_id: str) -> BillEdit: ...
    @staticmethod
    def move_to(id: str, *, parent_id: str) -> BillEdit: ...

@final
class Editor:
    """A validating working copy of an Award document's bill of quantities."""

    def apply_edits(self, edits: Sequence[BillEdit]) -> None: ...
    def document(self) -> Document: ...
    def element(self, id: str) -> Element: ...
    def renumber(self, id: str, *, number: str, index: str | None = None) -> None: ...
    def remove(self, id: str) -> None: ...
    def replace(self, id: str, entry: BillEntry) -> None: ...
    def insert_before(self, id: str, entry: BillEntry) -> None: ...
    def append(self, parent_id: str, entry: BillEntry) -> None: ...
    def move_to(self, id: str, *, parent_id: str) -> None: ...
    def move_before(self, id: str, *, anchor_id: str) -> None: ...

@final
class Schema:
    """A reusable XSD validator compiled from a trusted local schema file.

    Raises OSError (FileNotFoundError, PermissionError) if the file cannot be
    read or compiled. In a process forked after compilation, use raises
    GaebError with code ``xsd.forked``; compile a new Schema there.
    """

    def __new__(cls, path: str | PathLike[str]) -> Schema: ...
    def validate(self, document: Document) -> list[Diagnostic]: ...

@final
class LineAmounts:
    """Rounded amounts before and after the signed discount."""

    def __new__(
        cls, *, before_discount: Decimal, discount: Decimal, after_discount: Decimal
    ) -> LineAmounts: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __reduce__(self) -> tuple[Any, ...]: ...
    @property
    def before_discount(self) -> Decimal: ...
    @property
    def discount(self) -> Decimal: ...
    @property
    def after_discount(self) -> Decimal: ...

def bid_subtotal(
    rows: Sequence[BidRow], column: int, categories: Sequence[str]
) -> Decimal | None: ...
def line_amounts(
    quantity: Decimal, unit_price: Decimal, discount_percent: Decimal | None = None
) -> LineAmounts: ...
