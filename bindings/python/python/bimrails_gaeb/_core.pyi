"""Type stubs for the native extension module."""

from collections.abc import Sequence
from decimal import Decimal
from os import PathLike
from typing import final

__all__ = [
    "Award",
    "BidRow",
    "BidStatistics",
    "Bidder",
    "BillEdit",
    "BillEntry",
    "BillTotal",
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
    "line_amounts",
    "profiles",
    "version",
]

def version() -> str:
    """Return the version of the underlying Rust crate."""

@final
class Profile:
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
class Diagnostic:
    @property
    def code(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def rule_source(self) -> str | None: ...
    @property
    def line(self) -> int | None: ...
    @property
    def column(self) -> int | None: ...

class GaebError(ValueError):
    code: str
    message: str
    rule_source: str | None
    line: int | None
    column: int | None

@final
class Field:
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
    def __new__(
        cls,
        source_id: str,
        *,
        id: str | None = None,
        quantity: Decimal | None = None,
        material: Decimal | None = None,
        references: list[str] | None = None,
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
    def references(self) -> list[str]: ...

@final
class Indicator:
    def __new__(
        cls,
        value: Decimal | None = None,
        *,
        unit: str | None = None,
        conversion_factor: Decimal | None = None,
        stages: dict[str, Decimal] | None = None,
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
    def statistics(self) -> BidStatistics | None: ...
    @property
    def categories(self) -> list[str]: ...
    @property
    def item(self) -> str: ...
    @property
    def index(self) -> str | None: ...
    @property
    def offers(self) -> list[Offer]: ...

@final
class CostApproach:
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
    @property
    def categories(self) -> list[str]: ...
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
    @property
    def id(self) -> str: ...
    @property
    def categories(self) -> list[str]: ...
    @property
    def item(self) -> str: ...
    @property
    def index(self) -> str | None: ...
    @property
    def rows(self) -> list[Takeoff]: ...
    @property
    def total(self) -> Decimal | None: ...
    @property
    def stated(self) -> Decimal | None: ...
    @property
    def estimated(self) -> bool: ...

@final
class BillTotal:
    @property
    def id(self) -> str: ...
    @property
    def net(self) -> Decimal | None: ...
    @property
    def gross(self) -> Decimal | None: ...

@final
class Loss:
    @property
    def path(self) -> str: ...
    @property
    def reason(self) -> str: ...
    @property
    def original(self) -> bytes: ...
    @property
    def offset(self) -> int: ...

@final
class Conversion:
    @property
    def document(self) -> Document: ...
    @property
    def losses(self) -> list[Loss]: ...
    @property
    def open(self) -> list[Diagnostic]: ...

@final
class Derivation:
    @property
    def document(self) -> Document: ...
    @property
    def losses(self) -> list[Loss]: ...
    @property
    def open(self) -> list[Diagnostic]: ...

@final
class Difference:
    @property
    def path(self) -> str: ...
    @property
    def before(self) -> str | None: ...
    @property
    def after(self) -> str | None: ...

@final
class Line:
    @property
    def id(self) -> str | None: ...
    @property
    def categories(self) -> list[str]: ...
    @property
    def item(self) -> str | None: ...
    @property
    def index(self) -> str | None: ...
    @property
    def source(self) -> tuple[int, int] | None: ...
    @property
    def quantity(self) -> Decimal | None: ...
    @property
    def unit_price(self) -> Decimal | None: ...
    @property
    def total(self) -> Decimal | None: ...

@final
class Award:
    @property
    def name(self) -> str | None: ...
    @property
    def project(self) -> str | None: ...
    @property
    def project_id(self) -> str | None: ...
    @property
    def currency(self) -> str | None: ...
    @property
    def lines(self) -> list[Line]: ...
    def export_tender(
        self, date: str, program: str, *, boq_id: str | None = None
    ) -> tuple[Derivation, Derivation]: ...
    def request_supplement(
        self,
        date: str,
        program: str,
        *,
        items: list[str] | None = None,
        boq_id: str | None = None,
    ) -> Derivation: ...
    def prepare_bid(
        self,
        date: str,
        program: str,
        *,
        bidder: Bidder | None = None,
        prices: dict[str, Decimal] | None = None,
        quantities: dict[str, Decimal] | None = None,
        markups: dict[str, Decimal] | None = None,
        complements: dict[tuple[str, str], str] | None = None,
        components: dict[str, list[Decimal | None]] | None = None,
        vat: Decimal | None = None,
        sustainability: dict[tuple[str, str], Indicator] | None = None,
        comments: dict[str, list[str]] | None = None,
        discounts: dict[str, Decimal] | None = None,
        section_discounts: dict[str, Decimal] | None = None,
        section_amounts: dict[str, Decimal] | None = None,
        not_offered: list[str] | None = None,
        subitems: dict[tuple[str, int], SubBid] | None = None,
        sub_complements: dict[tuple[str, int, str], str] | None = None,
    ) -> Derivation: ...
    def prepare_alternative(
        self,
        date: str,
        program: str,
        *,
        statuses: dict[str, str] | None = None,
        permitted: bool = False,
        reference_name: str | None = None,
        bidder: Bidder | None = None,
        prices: dict[str, Decimal] | None = None,
        quantities: dict[str, Decimal] | None = None,
        markups: dict[str, Decimal] | None = None,
        complements: dict[tuple[str, str], str] | None = None,
        components: dict[str, list[Decimal | None]] | None = None,
        vat: Decimal | None = None,
        sustainability: dict[tuple[str, str], Indicator] | None = None,
        comments: dict[str, list[str]] | None = None,
        discounts: dict[str, Decimal] | None = None,
        section_discounts: dict[str, Decimal] | None = None,
        section_amounts: dict[str, Decimal] | None = None,
        subitems: dict[tuple[str, int], SubBid] | None = None,
        sub_complements: dict[tuple[str, int, str], str] | None = None,
    ) -> Derivation: ...
    def prepare_estimate(
        self,
        date: str,
        program: str,
        *,
        prices: dict[str, Decimal] | None = None,
        markups: dict[str, Decimal] | None = None,
        quantities: dict[str, Decimal] | None = None,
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
        alternatives: dict[str, str] | None = None,
        provisional: dict[str, bool] | None = None,
        supplements: dict[str, str] | None = None,
        reference: tuple[str, Document] | None = None,
    ) -> Derivation: ...
    def prepare_inquiry(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        articles: dict[tuple[str, int], Decimal | None] | None = None,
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
        quantities: dict[str, Decimal] | None = None,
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
        percentages: dict[str, Decimal] | None = None,
        prices: dict[str, Decimal] | None = None,
        markups: dict[str, Decimal] | None = None,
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
        sites: list[Bidder] | None = None,
        lines: list[CallOffLine] | None = None,
        award_number: str | None = None,
    ) -> Derivation: ...
    def check_call_off(self, order: Document) -> list[Diagnostic]: ...
    def check_alternative(self, bid: Document) -> list[Diagnostic]: ...
    def check_difference_bid(
        self, bid: Document, reference_name: str
    ) -> list[Diagnostic]: ...
    def check_bid(self, bid: Document) -> list[Diagnostic]: ...
    def compare_bids(self, bids: list[Document]) -> list[BidRow]: ...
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
    def category(self, id: str, number: str, label: str) -> BillEntry: ...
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
    @property
    def lines(self) -> list[Line]: ...
    def check_measurements(self, reply: Document) -> list[Diagnostic]: ...
    def prepare_measurements(
        self, date: str, program: str, *, method: str | None = None
    ) -> Derivation: ...
    def measurements(self) -> list[Measurement]: ...

@final
class Order:
    @property
    def lines(self) -> list[Line]: ...
    def prepare_purchase(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        call_order: str | None = None,
        quantities: dict[str, Decimal] | None = None,
    ) -> Derivation: ...
    def prepare_order_reply(
        self,
        date: str,
        program: str,
        *,
        number: str | None = None,
        prices: dict[str, OrderPrice] | None = None,
        unavailable: list[str] | None = None,
    ) -> Derivation: ...
    def check_order(self, reply: Document) -> list[Diagnostic]: ...

@final
class QtyDeterm:
    @property
    def lines(self) -> list[Line]: ...
    def add_takeoffs(
        self, schema: Schema, date: str, program: str, rows: dict[str, list[str]]
    ) -> Document: ...
    def measurements(self) -> list[Measurement]: ...

@final
class ElementalCosting:
    @property
    def currency(self) -> str | None: ...
    @property
    def approaches(self) -> list[CostApproach]: ...
    def item_amounts(self) -> list[tuple[str, Decimal | None]]: ...
    def reconcile_items(self, other: Document) -> list[Reconciliation]: ...
    def cost_approaches(self) -> list[CostApproach]: ...
    def check_calculation(self, calculation: Document) -> list[Diagnostic]: ...

@final
class Document:
    def model(self) -> Award | Invoice | Order | QtyDeterm | ElementalCosting: ...
    def __new__(cls, data: bytes) -> Document: ...
    def to_bytes(self) -> bytes: ...
    def derive(
        self, phase: str, date: str, program: str, *, boq_id: str | None = None
    ) -> Derivation: ...
    def convert(self, version: str) -> Conversion: ...
    def convert_release(self, version: str, release: str) -> Conversion: ...
    def reissue(self, schema: Schema, date: str, program: str) -> Document: ...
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
    def diagnostics(self) -> list[Diagnostic]: ...
    @property
    def decimals(self) -> list[Field]: ...

@final
class Element:
    def entry(self, id: str, number: str, index: str | None = None) -> BillEntry: ...
    def to_bytes(self) -> bytes: ...

@final
class BillEntry:
    @staticmethod
    def read(data: bytes) -> BillEntry: ...

@final
class BillEdit:
    @staticmethod
    def renumber(id: str, number: str, index: str | None = None) -> BillEdit: ...
    @staticmethod
    def remove(id: str) -> BillEdit: ...
    @staticmethod
    def insert_before(id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def replace(id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def append(parent_id: str, entry: BillEntry) -> BillEdit: ...
    @staticmethod
    def move_before(id: str, anchor_id: str) -> BillEdit: ...
    @staticmethod
    def move_to(id: str, parent_id: str) -> BillEdit: ...

@final
class Editor:
    def apply_edits(self, edits: Sequence[BillEdit]) -> None: ...
    def document(self) -> Document: ...
    def element(self, id: str) -> Element: ...
    def renumber(self, id: str, number: str, index: str | None = None) -> None: ...
    def remove(self, id: str) -> None: ...
    def replace(self, id: str, entry: BillEntry) -> None: ...
    def insert_before(self, id: str, entry: BillEntry) -> None: ...
    def append(self, parent_id: str, entry: BillEntry) -> None: ...
    def move_to(self, id: str, parent_id: str) -> None: ...
    def move_before(self, id: str, anchor_id: str) -> None: ...

@final
class Schema:
    def __new__(cls, path: str | PathLike[str]) -> Schema: ...
    def validate(self, document: Document) -> list[Diagnostic]: ...

@final
class LineAmounts:
    @property
    def before_discount(self) -> Decimal: ...
    @property
    def discount(self) -> Decimal: ...
    @property
    def after_discount(self) -> Decimal: ...

def bid_subtotal(
    rows: list[BidRow], column: int, categories: list[str]
) -> Decimal | None: ...
def line_amounts(
    quantity: Decimal, unit_price: Decimal, discount_percent: Decimal | None = None
) -> LineAmounts: ...
