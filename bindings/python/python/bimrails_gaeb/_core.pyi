"""
Native extension module `bimrails_gaeb._core`.
"""

from _typeshed import SupportsGetItem
from typing import Any, Final, SupportsIndex, final
from typing_extensions import disjoint_base

__all__ = ["AdditionalText", "Address", "Alternative", "Article", "AwardInfo", "Bank", "BillOfQuantities", "Breakdown", "CashDiscount", "Catalogue", "CatalogueAssignment", "Category", "ChangeOrder", "ChangeOrderMark", "Communication", "ComplementValue", "ComponentLabel", "ComponentTotals", "Content", "ContractParty", "CostApproach", "CostType", "CpvCode", "Creation", "Currency", "Description", "Document", "Entry", "Image", "IndividualOrder", "Insurance", "Item", "ItemFlags", "LifeCycleStage", "Loss", "LotGroup", "Maintenance", "MarkedQuantity", "MarkupItem", "MasterAgreement", "NamedAddress", "PaymentDays", "PerformanceDescription", "Price", "PriceRange", "Product", "Project", "QuantityDetermination", "QuantityDeterminationInfo", "QuantityDeterminationLine", "QuantitySplit", "Remark", "Site", "Span", "StlbBau", "StlbCharacteristic", "SubDescription", "SustainabilityIndicator", "SustainabilityIndicatorInfo", "Table", "Text", "TextComplement", "TextNode", "TextSource", "Totals", "Usage", "VatPart", "Version", "WageChange", "WageChangeGroup", "WageChangePart", "convert", "edit", "find", "insert_entry", "move_entry", "read_str", "remove_entry", "renumber", "take_over_bid", "version", "write_string"]

@final
class AdditionalText:
    """
    An additional text.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, outline: Text | None = None, detail: Text | None = None) -> AdditionalText: ...
    def __replace__(self, /, **changes) -> AdditionalText:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def detail(self, /) -> Text | None:
        """
        Long text.
        """
    @property
    def outline(self, /) -> Text | None:
        """
        Short text.
        """

@final
class Address:
    """
    A postal address with contact data.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, name2: str | None = None, name3: str | None = None, name4: str | None = None, street: str | None = None, postal_code: str | None = None, city: str | None = None, country: str | None = None, location_number: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., contact: str | None = None, phone: str | None = None, fax: str | None = None, email: str | None = None, vat_id: str | None = None, banks: SupportsGetItem[int, Bank] = ...) -> Address: ...
    def __replace__(self, /, **changes) -> Address:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def banks(self, /) -> tuple[Bank, ...]:
        """
        Bank accounts.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def city(self, /) -> str | None:
        """
        City.
        """
    @property
    def contact(self, /) -> str | None:
        """
        Contact person.
        """
    @property
    def country(self, /) -> str | None:
        """
        Country.
        """
    @property
    def email(self, /) -> str | None:
        """
        E-mail address.
        """
    @property
    def fax(self, /) -> str | None:
        """
        Fax number.
        """
    @property
    def location_number(self, /) -> str | None:
        """
        International location number (ILN, GLN).
        """
    @property
    def name(self, /) -> str | None:
        """
        Name, line 1.
        """
    @property
    def name2(self, /) -> str | None:
        """
        Name, line 2.
        """
    @property
    def name3(self, /) -> str | None:
        """
        Name, line 3.
        """
    @property
    def name4(self, /) -> str | None:
        """
        Name, line 4.
        """
    @property
    def phone(self, /) -> str | None:
        """
        Phone number.
        """
    @property
    def postal_code(self, /) -> str | None:
        """
        Postal code.
        """
    @property
    def street(self, /) -> str | None:
        """
        Street and number, or post office box.
        """
    @property
    def vat_id(self, /) -> str | None:
        """
        VAT identification number.
        """

@final
class Alternative:
    """
    Position of a category or item in a group of a base and its alternatives.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, group: str | None = None, number: str | None = None, accepted: str | None = None) -> Alternative: ...
    def __replace__(self, /, **changes) -> Alternative:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def accepted(self, /) -> str | None:
        """
        Which of the base and its alternatives is awarded.
        """
    @property
    def group(self, /) -> str | None:
        """
        Number of the group (Zuordnungszahl).
        """
    @property
    def number(self, /) -> str | None:
        """
        Number within the group: 0 for the base, else the alternative.
        """

@final
class Article:
    """
    An article of a product.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, brand: str | None = None, number: str | None = None, quantity: str | None = None, unit: str | None = None, outline: Text | None = None, additional_texts: SupportsGetItem[int, AdditionalText] = ...) -> Article: ...
    def __replace__(self, /, **changes) -> Article:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts.
        """
    @property
    def brand(self, /) -> str | None:
        """
        Brand or series.
        """
    @property
    def number(self, /) -> str | None:
        """
        Article number.
        """
    @property
    def outline(self, /) -> Text | None:
        """
        Short description.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit.
        """

@final
class AwardInfo:
    """
    Information about the award.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, bill_id: str | None = None, procedure: str | None = None, special: str | None = None, currency: Currency | None = None, bid_date: str | None = None, opening_date: str | None = None, opening_time: str | None = None, award_period_end: str | None = None, submission_place: str | None = None, construction_start: str | None = None, construction_end: str | None = None, contract_number: str | None = None, contract_date: str | None = None, acceptance_kind: str | None = None, acceptance_date: str | None = None, warranty_duration: str | None = None, warranty_unit: str | None = None, warranty_end: str | None = None, performance_bond: str | None = None, warranty_bond: str | None = None, change_orders: SupportsGetItem[int, ChangeOrder] = ..., maintenance: Maintenance | None = None, master_agreement: MasterAgreement | None = None, cash_discounts: SupportsGetItem[int, CashDiscount] = ..., catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> AwardInfo: ...
    def __replace__(self, /, **changes) -> AwardInfo:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def acceptance_date(self, /) -> str | None:
        """
        Date of the acceptance of the work.
        """
    @property
    def acceptance_kind(self, /) -> str | None:
        """
        Kind of the acceptance of the work (Abnahme).
        """
    @property
    def award_period_end(self, /) -> str | None:
        """
        End of the period for the award (Zuschlagsfrist).
        """
    @property
    def bid_date(self, /) -> str | None:
        """
        Date of the bid.
        """
    @property
    def bill_id(self, /) -> str | None:
        """
        Identifier of the bill of quantities, a GUID.
        """
    @property
    def cash_discounts(self, /) -> tuple[CashDiscount, ...]:
        """
        Cash discounts (Skonto).
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_orders(self, /) -> tuple[ChangeOrder, ...]:
        """
        Change orders (Nachträge).
        """
    @property
    def construction_end(self, /) -> str | None:
        """
        Expected end of the construction.
        """
    @property
    def construction_start(self, /) -> str | None:
        """
        Expected start of the construction.
        """
    @property
    def contract_date(self, /) -> str | None:
        """
        Date of the contract.
        """
    @property
    def contract_number(self, /) -> str | None:
        """
        Number of the contract.
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
        """
    @property
    def maintenance(self, /) -> Maintenance | None:
        """
        Maintenance, only for maintenance awards.
        """
    @property
    def master_agreement(self, /) -> MasterAgreement | None:
        """
        Master agreement, only for master agreements (Rahmenvertrag).
        """
    @property
    def opening_date(self, /) -> str | None:
        """
        Date of the opening of the bids.
        """
    @property
    def opening_time(self, /) -> str | None:
        """
        Time of the opening of the bids.
        """
    @property
    def performance_bond(self, /) -> str | None:
        """
        Performance bond, in percent of the contract sum with change orders.
        """
    @property
    def procedure(self, /) -> str | None:
        """
        Kind of the procedure (Vergabeart).
        """
    @property
    def special(self, /) -> str | None:
        """
        Special kind of the award.
        """
    @property
    def submission_place(self, /) -> str | None:
        """
        Place to hand in the bids.
        """
    @property
    def warranty_bond(self, /) -> str | None:
        """
        Warranty bond, in percent of the final sum.
        """
    @property
    def warranty_duration(self, /) -> str | None:
        """
        Duration of the warranty.
        """
    @property
    def warranty_end(self, /) -> str | None:
        """
        End of the warranty.
        """
    @property
    def warranty_unit(self, /) -> str | None:
        """
        Unit of the duration of the warranty.
        """

@final
class Bank:
    """
    A bank account.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, bank_code: str | None = None, account_number: str | None = None, bic: str | None = None, iban: str | None = None) -> Bank: ...
    def __replace__(self, /, **changes) -> Bank:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def account_number(self, /) -> str | None:
        """
        National account number.
        """
    @property
    def bank_code(self, /) -> str | None:
        """
        National bank code (Bankleitzahl).
        """
    @property
    def bic(self, /) -> str | None:
        """
        BIC.
        """
    @property
    def iban(self, /) -> str | None:
        """
        IBAN.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name of the bank.
        """

@final
class BillOfQuantities:
    """
    A bill of quantities (Leistungsverzeichnis).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, name: str | None = None, title: str | None = None, cpv_codes: SupportsGetItem[int, CpvCode] = ..., change_order: ChangeOrderMark | None = None, date: str | None = None, outline_completeness: str | None = None, breakdown: SupportsGetItem[int, Breakdown] = ..., unit_price_components: str | None = None, component_labels: SupportsGetItem[int, ComponentLabel | None] = ..., time_unit: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., totals: Totals | None = None, catalogues: SupportsGetItem[int, Catalogue] = ..., sustainability_indicators: SupportsGetItem[int, SustainabilityIndicatorInfo] = ..., cost_types: SupportsGetItem[int, CostType] = ..., quantity_determination: QuantityDeterminationInfo | None = None, content: Content, lot_groups: SupportsGetItem[int, LotGroup] = ...) -> BillOfQuantities: ...
    def __replace__(self, /, **changes) -> BillOfQuantities:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def breakdown(self, /) -> tuple[Breakdown, ...]:
        """
        Structure of the reference numbers, from the top level to the item.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def catalogues(self, /) -> tuple[Catalogue, ...]:
        """
        Catalogues the assignments refer to.
        """
    @property
    def change_order(self, /) -> ChangeOrderMark | None:
        """
        Change order (Nachtrag).
        """
    @property
    def component_labels(self, /) -> tuple[ComponentLabel | None, ...]:
        """
        Names of the unit price components.
        """
    @property
    def content(self, /) -> Content:
        """
        Top level content.
        """
    @property
    def cost_types(self, /) -> tuple[CostType, ...]:
        """
        Cost types of the cost approaches of the items.
        """
    @property
    def cpv_codes(self, /) -> tuple[CpvCode, ...]:
        """
        Codes of the Common Procurement Vocabulary.
        """
    @property
    def date(self, /) -> str | None:
        """
        Date.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def lot_groups(self, /) -> tuple[LotGroup, ...]:
        """
        Lot groups (Losgruppen).
        """
    @property
    def name(self, /) -> str | None:
        """
        Short name.
        """
    @property
    def outline_completeness(self, /) -> str | None:
        """
        Which texts the bill contains.
        """
    @property
    def quantity_determination(self, /) -> QuantityDeterminationInfo | None:
        """
        Information about the quantity determination.
        """
    @property
    def sustainability_indicators(self, /) -> tuple[SustainabilityIndicatorInfo, ...]:
        """
        Sustainability indicators used by the items.
        """
    @property
    def time_unit(self, /) -> str | None:
        """
        Name of the time unit of the time quantities of the items.
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """
    @property
    def totals(self, /) -> Totals | None:
        """
        Totals.
        """
    @property
    def unit_price_components(self, /) -> str | None:
        """
        Number of unit price components: 0 or 2 to 6.
        """

@final
class Breakdown:
    """
    One level of the reference number.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, label: str | None = None, length: str | None = None, numeric: str | None = None, alignment: str | None = None) -> Breakdown: ...
    def __replace__(self, /, **changes) -> Breakdown:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alignment(self, /) -> str | None:
        """
        Alignment of alphanumeric parts.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the level.
        """
    @property
    def label(self, /) -> str | None:
        """
        Name of the level.
        """
    @property
    def length(self, /) -> str | None:
        """
        Number of characters.
        """
    @property
    def numeric(self, /) -> str | None:
        """
        Numeric only.
        """

@final
class CashDiscount:
    """
    A cash discount (Skonto).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, days: PaymentDays | None = None, date: str | None = None, percent: str | None = None) -> CashDiscount: ...
    def __replace__(self, /, **changes) -> CashDiscount:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def date(self, /) -> str | None:
        """
        Date of payment.
        """
    @property
    def days(self, /) -> PaymentDays | None:
        """
        Period of payment in days.
        """
    @property
    def percent(self, /) -> str | None:
        """
        Discount in percent.
        """

@final
class Catalogue:
    """
    A catalogue that catalogue assignments refer to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, kind: str | None = None, name: str | None = None, assignment: str | None = None) -> Catalogue: ...
    def __replace__(self, /, **changes) -> Catalogue:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def assignment(self, /) -> str | None:
        """
        How entries are assigned.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier, used by the assignments.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the catalogue.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name.
        """

@final
class CatalogueAssignment:
    """
    Assignment to an entry of a catalogue.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, catalogue_id: str | None = None, code: str | None = None, quantity: str | None = None, quantity_kind: str | None = None) -> CatalogueAssignment: ...
    def __replace__(self, /, **changes) -> CatalogueAssignment:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_id(self, /) -> str | None:
        """
        Identifier of the catalogue.
        """
    @property
    def code(self, /) -> str | None:
        """
        Key of the entry.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity assigned to the entry.
        """
    @property
    def quantity_kind(self, /) -> str | None:
        """
        Whether the quantity is absolute or a percentage.
        """

@final
class Category:
    """
    A category, e.g. a lot, section or title.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, label: Text | None = None, cpv_codes: SupportsGetItem[int, CpvCode] = ..., change_order: ChangeOrderMark | None = None, alternative: Alternative | None = None, not_applicable: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., content: Content | None = None, totals: Totals | None = None, alternative_bid_status: str | None = None) -> Category: ...
    def __replace__(self, /, **changes) -> Category:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative(self, /) -> Alternative | None:
        """
        Position among a base and its alternatives.
        """
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_order(self, /) -> ChangeOrderMark | None:
        """
        Change order (Nachtrag).
        """
    @property
    def content(self, /) -> Content | None:
        """
        Sub-categories or items.
        """
    @property
    def cpv_codes(self, /) -> tuple[CpvCode, ...]:
        """
        Codes of the Common Procurement Vocabulary.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def label(self, /) -> Text | None:
        """
        Title.
        """
    @property
    def not_applicable(self, /) -> str | None:
        """
        The category is dropped.
        """
    @property
    def number(self, /) -> str | None:
        """
        This level's part of the reference number.
        """
    @property
    def totals(self, /) -> Totals | None:
        """
        Totals.
        """

@final
class ChangeOrder:
    """
    A change order (Nachtrag).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, phase: str | None = None, status: str | None = None, initiator: str | None = None, reasons: Text | None = None, contract_bill: str | None = None, date: str | None = None) -> ChangeOrder: ...
    def __replace__(self, /, **changes) -> ChangeOrder:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def contract_bill(self, /) -> str | None:
        """
        Name of the bill of quantities of the contract.
        """
    @property
    def date(self, /) -> str | None:
        """
        Date of the award of the change order.
        """
    @property
    def initiator(self, /) -> str | None:
        """
        Who initiated the change order.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number.
        """
    @property
    def phase(self, /) -> str | None:
        """
        Exchange phase of the change order.
        """
    @property
    def reasons(self, /) -> Text | None:
        """
        Reasons.
        """
    @property
    def status(self, /) -> str | None:
        """
        Status.
        """

@final
class ChangeOrderMark:
    """
    The change order (Nachtrag) a part of a bill belongs to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, status: str | None = None) -> ChangeOrderMark: ...
    def __replace__(self, /, **changes) -> ChangeOrderMark:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def number(self, /) -> str | None:
        """
        Number of the change order.
        """
    @property
    def status(self, /) -> str | None:
        """
        Status of the change order.
        """

@final
class Communication:
    """
    A question of one party and the answer of the other.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, question: str | None = None, response: str | None = None) -> Communication: ...
    def __replace__(self, /, **changes) -> Communication:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def question(self, /) -> str | None:
        """
        The question.
        """
    @property
    def response(self, /) -> str | None:
        """
        The answer.
        """

@disjoint_base
class ComplementValue:
    """
    The value of a text complement as a number; empty if not completed yet.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @final
    class Decimal(ComplementValue):
        """
        A decimal number.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> ComplementValue.Decimal: ...
    @final
    class Integer(ComplementValue):
        """
        An integer.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> ComplementValue.Integer: ...

@final
class ComponentLabel:
    """
    Name and kind of a unit price component.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str, kind: str | None = None) -> ComponentLabel: ...
    def __replace__(self, /, **changes) -> ComponentLabel:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def kind(self, /) -> str | None:
        """
        What the component holds.
        """
    @property
    def name(self, /) -> str:
        """
        The name.
        """

@final
class ComponentTotals:
    """
    Net totals of the unit price components.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, components: SupportsGetItem[int, str | None] = ...) -> ComponentTotals: ...
    def __replace__(self, /, **changes) -> ComponentTotals:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def components(self, /) -> tuple[str | None, ...]:
        """
        The totals, one per component.
        """

@disjoint_base
class Content:
    """
    The content of a bill or category: a list of categories, or of items;
    both with remarks and performance descriptions in between.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @final
    class Categories(Content):
        """
        Categories.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> tuple[Entry, ...]: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: SupportsGetItem[int, Entry]) -> Content.Categories: ...
    @final
    class Items(Content):
        """
        Items.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> tuple[Entry, ...]: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: SupportsGetItem[int, Entry]) -> Content.Items: ...

@final
class ContractParty:
    """
    A party of the contract: the client (Auftraggeber), or the bidder or
    contractor (Bieter, Auftragnehmer).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, address: Address | None = None, data_processing_number: str | None = None, award_number: str | None = None, account_number: str | None = None, bidder_number: str | None = None, country_kind: str | None = None, country: str | None = None, sector: str | None = None, preference: str | None = None, subcontracting: str | None = None, insurance: Insurance | None = None, additional_texts: SupportsGetItem[int, AdditionalText] = ...) -> ContractParty: ...
    def __replace__(self, /, **changes) -> ContractParty:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def account_number(self, /) -> str | None:
        """
        Number of the account of the party at the other: accounts receivable
        of the client (Debitorennummer), accounts payable of the contractor
        (Kreditorennummer).
        """
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts.
        """
    @property
    def address(self, /) -> Address | None:
        """
        Address.
        """
    @property
    def award_number(self, /) -> str | None:
        """
        Number of the award (Vergabenummer).
        """
    @property
    def bidder_number(self, /) -> str | None:
        """
        Number of the bidder.
        """
    @property
    def country(self, /) -> str | None:
        """
        Country, as international vehicle registration code.
        """
    @property
    def country_kind(self, /) -> str | None:
        """
        Kind of the country.
        """
    @property
    def data_processing_number(self, /) -> str | None:
        """
        Number for data processing (DV-Nummer).
        """
    @property
    def insurance(self, /) -> Insurance | None:
        """
        Membership of the bidder in the employers' liability insurance
        association (Berufsgenossenschaft).
        """
    @property
    def preference(self, /) -> str | None:
        """
        Why the bidder is preferred.
        """
    @property
    def sector(self, /) -> str | None:
        """
        Sector of the bidder.
        """
    @property
    def subcontracting(self, /) -> str | None:
        """
        Whether the work is done by the bidder or by subcontractors.
        """

@final
class CostApproach:
    """
    A cost approach (Kostenansatz) of a catalogue item.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, cost_type: str | None = None, quantity: str | None = None, unit: str | None = None, performance: str | None = None, value: str | None = None) -> CostApproach: ...
    def __replace__(self, /, **changes) -> CostApproach:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def cost_type(self, /) -> str | None:
        """
        Key of the cost type.
        """
    @property
    def performance(self, /) -> str | None:
        """
        Performance, a divisor of the value.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, if not the one of the cost type.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value in the currency of the bill.
        """

@final
class CostType:
    """
    A cost type of the cost approaches (Kostenart), only in catalogues.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, description: Text | None = None, unit: str | None = None, markup: str | None = None) -> CostType: ...
    def __replace__(self, /, **changes) -> CostType:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def description(self, /) -> Text | None:
        """
        Description.
        """
    @property
    def key(self, /) -> str | None:
        """
        Key, used by the cost approaches.
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup in percent.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit.
        """

@final
class CpvCode:
    """
    A code of the Common Procurement Vocabulary.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, code: str | None = None, text: str | None = None) -> CpvCode: ...
    def __replace__(self, /, **changes) -> CpvCode:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def code(self, /) -> str | None:
        """
        The code.
        """
    @property
    def text(self, /) -> str | None:
        """
        Its text.
        """

@final
class Creation:
    """
    When and with which software a document was created.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, date: str | None = None, time: str | None = None, software: str | None = None, converter: str | None = None, certificate: str | None = None) -> Creation: ...
    def __replace__(self, /, **changes) -> Creation:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def certificate(self, /) -> str | None:
        """
        `Available` if there is a certificate for the used GAEB version.
        """
    @property
    def converter(self, /) -> str | None:
        """
        Umsetzprogramm.
        """
    @property
    def date(self, /) -> str | None:
        """
        Date, e.g. `2009-01-05`.
        """
    @property
    def software(self, /) -> str | None:
        """
        Programmsystem.
        """
    @property
    def time(self, /) -> str | None:
        """
        Time, e.g. `14:00:00`.
        """

@final
class Currency:
    """
    A currency.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, code: str | None = None, label: str | None = None) -> Currency: ...
    def __replace__(self, /, **changes) -> Currency:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def code(self, /) -> str | None:
        """
        ISO 4217 code.
        """
    @property
    def label(self, /) -> str | None:
        """
        Name.
        """

@final
class Description:
    """
    The short and long text of an item, markup item, remark, performance
    description or sub-description.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, stlb_bau: StlbBau | None = None, standard_number: str | None = None, standard_library: str | None = None, catalogue_number: str | None = None, standard_text_a: str | None = None, standard_text_b: str | None = None, detail: Text | None = None, outline_standard_text_a: str | None = None, outline: Text | None = None, submission_comment: Text | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> Description: ...
    def __replace__(self, /, **changes) -> Description:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues, only of performance descriptions.
        """
    @property
    def catalogue_number(self, /) -> str | None:
        """
        Number in the catalogue the text comes from.
        """
    @property
    def detail(self, /) -> Text | None:
        """
        Long text.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier; kept from phase 83 to 84.
        """
    @property
    def outline(self, /) -> Text | None:
        """
        Short text.
        """
    @property
    def outline_standard_text_a(self, /) -> str | None:
        """
        The short text is of the standard text library A.
        """
    @property
    def standard_library(self, /) -> str | None:
        """
        The library of the standard text.
        """
    @property
    def standard_number(self, /) -> str | None:
        """
        Number of the standard text (Standardleistungsnummer).
        """
    @property
    def standard_text_a(self, /) -> str | None:
        """
        The long text is of the standard text library A.
        """
    @property
    def standard_text_b(self, /) -> str | None:
        """
        The long text is of the standard text library B.
        """
    @property
    def stlb_bau(self, /) -> StlbBau | None:
        """
        Key of the standard text library STLB-Bau.
        """
    @property
    def submission_comment(self, /) -> Text | None:
        """
        Comment for the submission.
        """

@final
class Document:
    """
    A GAEB DA XML document of an exchange phase of a bill of quantities.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, version: Version, creation: Creation, project: Project | None = None, phase: str, award: AwardInfo | None = None, individual_order: IndividualOrder | None = None, owner: ContractParty | None = None, requesters: SupportsGetItem[int, NamedAddress] = ..., contractor: ContractParty | None = None, sites: SupportsGetItem[int, Site] = ..., award_texts: SupportsGetItem[int, AdditionalText] = ..., bill_of_quantities: BillOfQuantities | None = None, wage_change: WageChange | None = None, additional_texts: SupportsGetItem[int, AdditionalText] = ..., white_space: str | None = None) -> Document: ...
    def __replace__(self, /, **changes) -> Document:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts of the document.
        """
    @property
    def award(self, /) -> AwardInfo | None:
        """
        Information about the award.
        """
    @property
    def award_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts of the award.
        """
    @property
    def bill_of_quantities(self, /) -> BillOfQuantities | None:
        """
        The bill of quantities.
        """
    @property
    def contractor(self, /) -> ContractParty | None:
        """
        The bidder or contractor (Bieter, Auftragnehmer).
        """
    @property
    def creation(self, /) -> Creation:
        """
        Creation date, time and software.
        """
    @property
    def individual_order(self, /) -> IndividualOrder | None:
        """
        Information about an individual order of a master agreement.
        """
    @property
    def owner(self, /) -> ContractParty | None:
        """
        The client (Auftraggeber).
        """
    @property
    def phase(self, /) -> str:
        """
        Exchange phase.
        """
    @property
    def project(self, /) -> Project | None:
        """
        The project.
        """
    @property
    def requesters(self, /) -> tuple[NamedAddress, ...]:
        """
        The parties that need the work (Bedarfsträger).
        """
    @property
    def sites(self, /) -> tuple[Site, ...]:
        """
        Construction sites and the places to notify about them.
        """
    @property
    def version(self, /) -> Version:
        """
        Version of the GAEB DA XML standard.
        """
    @property
    def wage_change(self, /) -> WageChange | None:
        """
        A change of the wages and the prices it applies to.
        """
    @property
    def white_space(self, /) -> str | None:
        """
        Whether white space in the document's texts is kept (`preserve`) or
        not (`default`); without it, it is kept in 3.1.
        """

@disjoint_base
class Entry:
    """
    An entry of the content of a bill or category.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @final
    class Category(Entry):
        """
        A category; not between items.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Category: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Category) -> Entry.Category: ...
    @final
    class Item(Entry):
        """
        An item; only between items.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Item: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Item) -> Entry.Item: ...
    @final
    class MarkupItem(Entry):
        """
        A markup item (Zuschlagsposition); only between items.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> MarkupItem: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: MarkupItem) -> Entry.MarkupItem: ...
    @final
    class PerformanceDescription(Entry):
        """
        A performance description (Ausführungsbeschreibung).
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> PerformanceDescription: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: PerformanceDescription) -> Entry.PerformanceDescription: ...
    @final
    class Remark(Entry):
        """
        A remark (Hinweistext).
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Remark: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Remark) -> Entry.Remark: ...

@final
class Image:
    """
    An embedded image.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, data: str, align: str | None = None, border: str | None = None, horizontal_space: str | None = None, vertical_space: str | None = None, width: str | None = None, kind: str | None = None, name: str | None = None, encoding: str | None = None) -> Image: ...
    def __replace__(self, /, **changes) -> Image:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment.
        """
    @property
    def border(self, /) -> str | None:
        """
        Border width.
        """
    @property
    def data(self, /) -> str:
        """
        The encoded image data, white space kept.
        """
    @property
    def encoding(self, /) -> str | None:
        """
        Encoding of the data.
        """
    @property
    def horizontal_space(self, /) -> str | None:
        """
        Horizontal space.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Media type.
        """
    @property
    def name(self, /) -> str | None:
        """
        File name.
        """
    @property
    def vertical_space(self, /) -> str | None:
        """
        Vertical space.
        """
    @property
    def width(self, /) -> str | None:
        """
        Width.
        """

@final
class IndividualOrder:
    """
    Information about an individual order of a master agreement
    (Einzelauftrag).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, contact: str | None = None, attestor: str | None = None, location: Text | None = None) -> IndividualOrder: ...
    def __replace__(self, /, **changes) -> IndividualOrder:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def attestor(self, /) -> str | None:
        """
        Who signs the time sheets (Stundenlohnzettel).
        """
    @property
    def contact(self, /) -> str | None:
        """
        Who gives information.
        """
    @property
    def location(self, /) -> Text | None:
        """
        Where the work is done.
        """

@final
class Insurance:
    """
    Membership in the employers' liability insurance association.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, since: str | None = None, number: str | None = None) -> Insurance: ...
    def __replace__(self, /, **changes) -> Insurance:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def name(self, /) -> str | None:
        """
        Name of the association.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number of the membership.
        """
    @property
    def since(self, /) -> str | None:
        """
        Member since.
        """

@final
class Item:
    """
    An item (Position).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, index: str | None = None, alternative: Alternative | None = None, flags: ItemFlags, change_order: ChangeOrderMark | None = None, text_source: TextSource | None = None, usage: Usage | None = None, quantity_to_be_determined: str | None = None, quantity: str | None = None, quantity_splits: SupportsGetItem[int, QuantitySplit] = ..., predicted_quantity: str | None = None, billed_quantity: str | None = None, unit: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., price: Price | None = None, price_range: PriceRange | None = None, wage_range: PriceRange | None = None, total: str | None = None, vat: str | None = None, price_info: str | None = None, time_quantity: str | None = None, description: Description | None = None, bidder_comments: SupportsGetItem[int, Text] = ..., leading_description: str | None = None, sub_descriptions: SupportsGetItem[int, SubDescription] = ..., product: Product | None = None, alternative_bid_status: str | None = None, cost_approaches: SupportsGetItem[int, CostApproach] = ..., quantity_determination: QuantityDetermination | None = None, sustainability: SupportsGetItem[int, SustainabilityIndicator] = ...) -> Item: ...
    def __replace__(self, /, **changes) -> Item:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative(self, /) -> Alternative | None:
        """
        Position among a base and its alternatives.
        """
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.
        """
    @property
    def bidder_comments(self, /) -> tuple[Text, ...]:
        """
        Comments of the bidder.
        """
    @property
    def billed_quantity(self, /) -> str | None:
        """
        Billed quantity.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_order(self, /) -> ChangeOrderMark | None:
        """
        Change order (Nachtrag).
        """
    @property
    def cost_approaches(self, /) -> tuple[CostApproach, ...]:
        """
        Cost approaches, only in catalogues.
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def flags(self, /) -> ItemFlags:
        """
        What kind of item it is.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def index(self, /) -> str | None:
        """
        Index of the reference number: one letter, digit or underscore.
        """
    @property
    def leading_description(self, /) -> str | None:
        """
        The text is the leading description of the sub-descriptions
        (Leitbeschreibung).
        """
    @property
    def number(self, /) -> str | None:
        """
        The item's part of the reference number.
        """
    @property
    def predicted_quantity(self, /) -> str | None:
        """
        Predicted quantity.
        """
    @property
    def price(self, /) -> Price | None:
        """
        Unit price.
        """
    @property
    def price_info(self, /) -> str | None:
        """
        How the price is meant, only for maintenance.
        """
    @property
    def price_range(self, /) -> PriceRange | None:
        """
        Range of the unit price in a catalogue.
        """
    @property
    def product(self, /) -> Product | None:
        """
        The offered product.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def quantity_determination(self, /) -> QuantityDetermination | None:
        """
        Quantity determination (Mengenermittlung).
        """
    @property
    def quantity_splits(self, /) -> tuple[QuantitySplit, ...]:
        """
        Parts of the quantity, e.g. per cost group.
        """
    @property
    def quantity_to_be_determined(self, /) -> str | None:
        """
        The quantity is to be determined by the bidder (freie Menge).
        """
    @property
    def sub_descriptions(self, /) -> tuple[SubDescription, ...]:
        """
        Sub-descriptions (Unterbeschreibungen).
        """
    @property
    def sustainability(self, /) -> tuple[SustainabilityIndicator, ...]:
        """
        Sustainability indicators.
        """
    @property
    def text_source(self, /) -> TextSource | None:
        """
        The item or performance description the text refers to.
        """
    @property
    def time_quantity(self, /) -> str | None:
        """
        Time quantity, in the time unit of the bill.
        """
    @property
    def total(self, /) -> str | None:
        """
        Total, after the discount.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `m2`.
        """
    @property
    def usage(self, /) -> Usage | None:
        """
        Provision of plant (Vorhalteleistung).
        """
    @property
    def vat(self, /) -> str | None:
        """
        VAT rate in percent, if not the one above.
        """
    @property
    def wage_range(self, /) -> PriceRange | None:
        """
        Range of the wage part of the unit price in a catalogue.
        """

@final
class ItemFlags:
    """
    What kind of item an item or markup item is.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, provisional: str | None = None, provisional_accepted: str | None = None, lump_sum: str | None = None, not_applicable: str | None = None, not_offered: str | None = None, hourly: str | None = None, key: str | None = None, price_breakdown: str | None = None, markup: str | None = None) -> ItemFlags: ...
    def __replace__(self, /, **changes) -> ItemFlags:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def hourly(self, /) -> str | None:
        """
        Hourly paid work (Stundenlohnarbeiten).
        """
    @property
    def key(self, /) -> str | None:
        """
        Key item (Schwerpunktposition).
        """
    @property
    def lump_sum(self, /) -> str | None:
        """
        Lump sum item (Pauschalposition).
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup items apply to the item.
        """
    @property
    def not_applicable(self, /) -> str | None:
        """
        The item is dropped.
        """
    @property
    def not_offered(self, /) -> str | None:
        """
        The bidder offers no price for the item.
        """
    @property
    def price_breakdown(self, /) -> str | None:
        """
        The bidder is asked for a breakdown of the unit price.
        """
    @property
    def provisional(self, /) -> str | None:
        """
        Provisional item (Bedarfsposition).
        """
    @property
    def provisional_accepted(self, /) -> str | None:
        """
        The provisional item is awarded.
        """

@final
class LifeCycleStage:
    """
    The value of an indicator in one stage of the life cycle.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, value: str | None = None) -> LifeCycleStage: ...
    def __replace__(self, /, **changes) -> LifeCycleStage:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def key(self, /) -> str | None:
        """
        Key of the stage, e.g. `A1-A3`.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value.
        """

@final
class Loss:
    """
    Content that `convert` left out or replaced.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    def __str__(self, /) -> str: ...
    @property
    def path(self, /) -> str:
        """
        Path of the element or attribute in the document before, e.g.
        `GAEB/PrjInfo/CtlgAssign[2]`.
        """
    @property
    def replacement(self, /) -> str | None:
        """
        The value that is there instead; none if there is nothing.
        """

@final
class LotGroup:
    """
    A lot group (Losgruppe): lots that are awarded together.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, lots: SupportsGetItem[int, str] = ..., totals: Totals | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> LotGroup: ...
    def __replace__(self, /, **changes) -> LotGroup:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def lots(self, /) -> tuple[str, ...]:
        """
        The lots.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number.
        """
    @property
    def totals(self, /) -> Totals | None:
        """
        Totals.
        """

@final
class Maintenance:
    """
    Information about a maintenance award.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, process: str | None = None, handover_date: str | None = None, handover_time: str | None = None, law: str | None = None, urgency: str | None = None) -> Maintenance: ...
    def __replace__(self, /, **changes) -> Maintenance:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def handover_date(self, /) -> str | None:
        """
        Date the order is handed over.
        """
    @property
    def handover_time(self, /) -> str | None:
        """
        Time the order is handed over.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the maintenance.
        """
    @property
    def law(self, /) -> str | None:
        """
        Who orders for whom.
        """
    @property
    def process(self, /) -> str | None:
        """
        How the order is processed.
        """
    @property
    def urgency(self, /) -> str | None:
        """
        Urgency.
        """

@final
class MarkedQuantity:
    """
    The quantity of an item that a markup applies to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, item: str | None = None, quantity: str | None = None) -> MarkedQuantity: ...
    def __replace__(self, /, **changes) -> MarkedQuantity:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def item(self, /) -> str | None:
        """
        The item.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Its quantity or part of it.
        """

@final
class MarkupItem:
    """
    A markup item (Zuschlagsposition): a markup in percent on other items.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, index: str | None = None, alternative: Alternative | None = None, flags: ItemFlags, change_order: ChangeOrderMark | None = None, text_source: TextSource | None = None, kind: str | None = None, marked_quantities: SupportsGetItem[int, MarkedQuantity] = ..., marked_total: str | None = None, markup: str | None = None, discount_percent: str | None = None, total: str | None = None, description: Description | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., alternative_bid_status: str | None = None) -> MarkupItem: ...
    def __replace__(self, /, **changes) -> MarkupItem:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative(self, /) -> Alternative | None:
        """
        Position among a base and its alternatives.
        """
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_order(self, /) -> ChangeOrderMark | None:
        """
        Change order (Nachtrag).
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def discount_percent(self, /) -> str | None:
        """
        Discount in percent.
        """
    @property
    def flags(self, /) -> ItemFlags:
        """
        What kind of item it is.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def index(self, /) -> str | None:
        """
        Index of the reference number: one letter, digit or underscore.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Which items the markup applies to.
        """
    @property
    def marked_quantities(self, /) -> tuple[MarkedQuantity, ...]:
        """
        The quantities of the items the markup applies to.
        """
    @property
    def marked_total(self, /) -> str | None:
        """
        Sum of the totals of the items the markup applies to.
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup in percent.
        """
    @property
    def number(self, /) -> str | None:
        """
        The item's part of the reference number.
        """
    @property
    def text_source(self, /) -> TextSource | None:
        """
        The item or performance description the text refers to.
        """
    @property
    def total(self, /) -> str | None:
        """
        Total, after the discount.
        """

@final
class MasterAgreement:
    """
    A master agreement (Rahmenvertrag).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, bidding_up_down: str | None = None, label: Text | None = None, number: str | None = None, description: Text | None = None, start: str | None = None, duration: str | None = None, end: str | None = None, date: str | None = None, version: str | None = None, total_value: str | None = None, minimum_value: str | None = None, minimum_markup: str | None = None, maximum_value: str | None = None, order_share: str | None = None, agreement_count: str | None = None, awarding_agency: Address | None = None, requester: Text | None = None) -> MasterAgreement: ...
    def __replace__(self, /, **changes) -> MasterAgreement:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def agreement_count(self, /) -> str | None:
        """
        Number of master agreements.
        """
    @property
    def awarding_agency(self, /) -> Address | None:
        """
        Address of the awarding agency.
        """
    @property
    def bidding_up_down(self, /) -> str | None:
        """
        Bids above or below the prices are asked for (Auf- und
        Abgebotsverfahren).
        """
    @property
    def date(self, /) -> str | None:
        """
        Date of the agreement.
        """
    @property
    def description(self, /) -> Text | None:
        """
        Description of the work categories and their expected yearly value.
        """
    @property
    def duration(self, /) -> str | None:
        """
        Duration in months.
        """
    @property
    def end(self, /) -> str | None:
        """
        End.
        """
    @property
    def label(self, /) -> Text | None:
        """
        Name of the work.
        """
    @property
    def maximum_value(self, /) -> str | None:
        """
        Greatest value of an order.
        """
    @property
    def minimum_markup(self, /) -> str | None:
        """
        Markup for very small orders, in percent.
        """
    @property
    def minimum_value(self, /) -> str | None:
        """
        Least value of an order, the limit for very small orders.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number of the measure.
        """
    @property
    def order_share(self, /) -> str | None:
        """
        Share of the orders per master agreement, in percent.
        """
    @property
    def requester(self, /) -> Text | None:
        """
        The party that needs the work (Bedarfsträger).
        """
    @property
    def start(self, /) -> str | None:
        """
        Start.
        """
    @property
    def total_value(self, /) -> str | None:
        """
        Total value of the orders.
        """
    @property
    def version(self, /) -> str | None:
        """
        Version of the agreement.
        """

@final
class NamedAddress:
    """
    A named place or party with its address: a construction site
    (Ausführungsort), a place to notify (Benachrichtigungsort) or a party that
    needs the work (Bedarfsträger).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, address: Address | None = None, number: str | None = None, name: str | None = None, additional_texts: SupportsGetItem[int, AdditionalText] = ...) -> NamedAddress: ...
    def __replace__(self, /, **changes) -> NamedAddress:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts.
        """
    @property
    def address(self, /) -> Address | None:
        """
        Address.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name, e.g. from the register of properties.
        """
    @property
    def number(self, /) -> str | None:
        """
        Identifying number.
        """

@final
class PaymentDays:
    """
    A period of payment in days.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, days: str | None = None, kind: str | None = None) -> PaymentDays: ...
    def __replace__(self, /, **changes) -> PaymentDays:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def days(self, /) -> str | None:
        """
        Number of days.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Which days count.
        """

@final
class PerformanceDescription:
    """
    A performance description (Ausführungsbeschreibung) that items refer
    to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, label: str | None = None, descriptions: SupportsGetItem[int, Description] = ..., change_order_number: str | None = None, alternative_bid_status: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> PerformanceDescription: ...
    def __replace__(self, /, **changes) -> PerformanceDescription:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_order_number(self, /) -> str | None:
        """
        Number of the change order (Nachtrag).
        """
    @property
    def descriptions(self, /) -> tuple[Description, ...]:
        """
        Texts.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def label(self, /) -> str | None:
        """
        Title.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number.
        """

@final
class Price:
    """
    The unit price of an item or a sub-description.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, unit: str | None = None, above_110: str | None = None, components: SupportsGetItem[int, str | None] = ..., discount_percent: str | None = None) -> Price: ...
    def __replace__(self, /, **changes) -> Price:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def above_110(self, /) -> str | None:
        """
        Unit price for quantities above 110 %.
        """
    @property
    def components(self, /) -> tuple[str | None, ...]:
        """
        The components of the unit price; the bill has their names.
        """
    @property
    def discount_percent(self, /) -> str | None:
        """
        Discount in percent.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit price.
        """

@final
class PriceRange:
    """
    The range of the unit price or of its wage part in a catalogue.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, from_: str | None = None, average: str | None = None, to: str | None = None) -> PriceRange: ...
    def __replace__(self, /, **changes) -> PriceRange:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def average(self, /) -> str | None:
        """
        Mean price.
        """
    @property
    def from_(self, /) -> str | None:
        """
        Lowest price.
        """
    @property
    def to(self, /) -> str | None:
        """
        Highest price.
        """

@final
class Product:
    """
    An offered product.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, manufacturer: Address | None = None, additional_texts: SupportsGetItem[int, AdditionalText] = ..., articles: SupportsGetItem[int, Article] = ...) -> Product: ...
    def __replace__(self, /, **changes) -> Product:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts.
        """
    @property
    def articles(self, /) -> tuple[Article, ...]:
        """
        The articles.
        """
    @property
    def manufacturer(self, /) -> Address | None:
        """
        Address of the manufacturer.
        """

@final
class Project:
    """
    A project.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, id: str | None = None, title: str | None = None, description: Text | None = None, currency: Currency | None = None, bid_comments_allowed: str | None = None, alternative_bids_allowed: str | None = None, communication: SupportsGetItem[int, Communication] = ..., additional_texts: SupportsGetItem[int, AdditionalText] = ..., unit_price_decimals: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> Project: ...
    def __replace__(self, /, **changes) -> Project:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts.
        """
    @property
    def alternative_bids_allowed(self, /) -> str | None:
        """
        Alternative bids are allowed.
        """
    @property
    def bid_comments_allowed(self, /) -> str | None:
        """
        Bidders may comment.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def communication(self, /) -> tuple[Communication, ...]:
        """
        Questions and answers of the parties.
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
        """
    @property
    def description(self, /) -> Text | None:
        """
        Short description.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier.
        """
    @property
    def name(self, /) -> str | None:
        """
        Short name.
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """
    @property
    def unit_price_decimals(self, /) -> str | None:
        """
        Unit prices are given with 2 or 3 decimals.
        """

@final
class QuantityDetermination:
    """
    The quantity determination of an item.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, quantity: str | None = None, lines: SupportsGetItem[int, QuantityDeterminationLine] = ...) -> QuantityDetermination: ...
    def __replace__(self, /, **changes) -> QuantityDetermination:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def lines(self, /) -> tuple[QuantityDeterminationLine, ...]:
        """
        The lines of the determination.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        The determined quantity.
        """

@final
class QuantityDeterminationInfo:
    """
    Information about the quantity determination (Mengenermittlung).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, method: str | None = None, order: str | None = None, project: str | None = None, start: str | None = None, end: str | None = None, creator: Address | None = None, checker: Address | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> QuantityDeterminationInfo: ...
    def __replace__(self, /, **changes) -> QuantityDeterminationInfo:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def checker(self, /) -> Address | None:
        """
        Address of the checker.
        """
    @property
    def creator(self, /) -> Address | None:
        """
        Address of the creator.
        """
    @property
    def end(self, /) -> str | None:
        """
        End of the work.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier.
        """
    @property
    def method(self, /) -> str | None:
        """
        Method of the quantity determination.
        """
    @property
    def order(self, /) -> str | None:
        """
        Name of the order.
        """
    @property
    def project(self, /) -> str | None:
        """
        Name of the construction project or section.
        """
    @property
    def start(self, /) -> str | None:
        """
        Start of the work.
        """

@final
class QuantityDeterminationLine:
    """
    A line of a quantity determination.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, takeoff: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> QuantityDeterminationLine: ...
    def __replace__(self, /, **changes) -> QuantityDeterminationLine:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def takeoff(self, /) -> str | None:
        """
        Row of the quantity takeoff (Aufmaßzeile) in the fixed format of REB
        23.003: 80 characters, the first eleven blank.
        """

@final
class QuantitySplit:
    """
    A part of the quantity of an item.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, percent: str | None = None, quantity: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> QuantitySplit: ...
    def __replace__(self, /, **changes) -> QuantitySplit:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        What the part is assigned to.
        """
    @property
    def percent(self, /) -> str | None:
        """
        The part in percent.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        The part as quantity.
        """

@final
class Remark:
    """
    A remark (Hinweistext): text without quantity and price.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, description: Description | None = None, change_order_number: str | None = None, alternative_bid_status: str | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> Remark: ...
    def __replace__(self, /, **changes) -> Remark:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def change_order_number(self, /) -> str | None:
        """
        Number of the change order (Nachtrag).
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """

@final
class Site:
    """
    A construction site and the place to notify about it.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, construction: NamedAddress, notification: NamedAddress | None = None) -> Site: ...
    def __replace__(self, /, **changes) -> Site:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def construction(self, /) -> NamedAddress:
        """
        The construction site (Ausführungsort).
        """
    @property
    def notification(self, /) -> NamedAddress | None:
        """
        The place to notify (Benachrichtigungsort).
        """

@final
class Span:
    """
    A piece of text with one style.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, text: str, class_: str | None = None, style: str | None = None) -> Span: ...
    def __replace__(self, /, **changes) -> Span:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def class_(self, /) -> str | None:
        """
        CSS class.
        """
    @property
    def style(self, /) -> str | None:
        """
        CSS style.
        """
    @property
    def text(self, /) -> str:
        """
        The text, white space kept.
        """

@final
class StlbBau:
    """
    Key of a text of the standard text library STLB-Bau.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, catalogue: str | None = None, version: str | None = None, work_category: str | None = None, group: str | None = None, cost_group: str | None = None, characteristics: SupportsGetItem[int, StlbCharacteristic] = ...) -> StlbBau: ...
    def __replace__(self, /, **changes) -> StlbBau:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue(self, /) -> str | None:
        """
        Name of the catalogue.
        """
    @property
    def characteristics(self, /) -> tuple[StlbCharacteristic, ...]:
        """
        The chosen characteristics.
        """
    @property
    def cost_group(self, /) -> str | None:
        """
        Cost group.
        """
    @property
    def group(self, /) -> str | None:
        """
        Identifier of the group.
        """
    @property
    def version(self, /) -> str | None:
        """
        Version of the catalogue, e.g. `2024-04`.
        """
    @property
    def work_category(self, /) -> str | None:
        """
        Work category (Leistungsbereich).
        """

@final
class StlbCharacteristic:
    """
    A characteristic of an STLB-Bau text and its chosen value.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, characteristic: str | None = None, index: str | None = None, value: str | None = None, in_outline: str | None = None) -> StlbCharacteristic: ...
    def __replace__(self, /, **changes) -> StlbCharacteristic:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def characteristic(self, /) -> str | None:
        """
        Identifier of the characteristic.
        """
    @property
    def in_outline(self, /) -> str | None:
        """
        The characteristic is part of the short text.
        """
    @property
    def index(self, /) -> str | None:
        """
        Index of the characteristic; not for text complements.
        """
    @property
    def value(self, /) -> str | None:
        """
        Identifier of the value; not for text complements.
        """

@final
class SubDescription:
    """
    A sub-description (Unterbeschreibung) of a leading description.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, description: Description | None = None, quantity_requested: str | None = None, quantity_to_be_determined: str | None = None, quantity: str | None = None, unit: str | None = None, unit_price_requested: str | None = None, price_breakdown: str | None = None, price: Price | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ...) -> SubDescription: ...
    def __replace__(self, /, **changes) -> SubDescription:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number.
        """
    @property
    def price(self, /) -> Price | None:
        """
        Unit price.
        """
    @property
    def price_breakdown(self, /) -> str | None:
        """
        The bidder is asked for a breakdown of the unit price.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def quantity_requested(self, /) -> str | None:
        """
        The bidder has to give the quantity.
        """
    @property
    def quantity_to_be_determined(self, /) -> str | None:
        """
        The quantity is to be determined by the bidder (freie Menge).
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `m2`.
        """
    @property
    def unit_price_requested(self, /) -> str | None:
        """
        The bidder has to give the unit price.
        """

@final
class SustainabilityIndicator:
    """
    A sustainability indicator of an item.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, value: str | None = None, unit: str | None = None, conversion_factor: str | None = None, source: str | None = None, comment: str | None = None, stages: SupportsGetItem[int, LifeCycleStage] = ...) -> SustainabilityIndicator: ...
    def __replace__(self, /, **changes) -> SustainabilityIndicator:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def comment(self, /) -> str | None:
        """
        Comment.
        """
    @property
    def conversion_factor(self, /) -> str | None:
        """
        Conversion factor.
        """
    @property
    def key(self, /) -> str | None:
        """
        Key of the indicator in the bill.
        """
    @property
    def source(self, /) -> str | None:
        """
        Source, e.g. a URL.
        """
    @property
    def stages(self, /) -> tuple[LifeCycleStage, ...]:
        """
        Values per stage of the life cycle.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit of measure.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value.
        """

@final
class SustainabilityIndicatorInfo:
    """
    A sustainability indicator that items use.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, description: str | None = None) -> SustainabilityIndicatorInfo: ...
    def __replace__(self, /, **changes) -> SustainabilityIndicatorInfo:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def description(self, /) -> str | None:
        """
        Description.
        """
    @property
    def key(self, /) -> str | None:
        """
        Key, used by the indicators of the items.
        """

@final
class Table:
    """
    A table.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, rows: SupportsGetItem[int, Text] = ..., class_: str | None = None, style: str | None = None, align: str | None = None, border: str | None = None, cell_padding: str | None = None, frame: str | None = None, height: str | None = None, width: str | None = None, organization: str | None = None) -> Table: ...
    def __replace__(self, /, **changes) -> Table:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment.
        """
    @property
    def border(self, /) -> str | None:
        """
        Border width.
        """
    @property
    def cell_padding(self, /) -> str | None:
        """
        Cell padding.
        """
    @property
    def class_(self, /) -> str | None:
        """
        CSS class.
        """
    @property
    def frame(self, /) -> str | None:
        """
        Which sides of the frame are drawn.
        """
    @property
    def height(self, /) -> str | None:
        """
        Height.
        """
    @property
    def organization(self, /) -> str | None:
        """
        Organization of the table; `TAB` is based on tabulators.
        """
    @property
    def rows(self, /) -> tuple[Text, ...]:
        """
        Rows.
        """
    @property
    def style(self, /) -> str | None:
        """
        CSS style.
        """
    @property
    def width(self, /) -> str | None:
        """
        Width.
        """

@final
class Text:
    """
    A text or a part of it: a paragraph, division, list, list item, table row
    or table cell.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, style_sheet: str | None = None, style_sheet_type: str | None = None, content: SupportsGetItem[int, TextNode] = ..., class_: str | None = None, style: str | None = None, width: str | None = None, start: str | None = None, align: str | None = None, vertical_align: str | None = None, column_span: str | None = None, row_span: str | None = None) -> Text: ...
    def __replace__(self, /, **changes) -> Text:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment of a row or cell.
        """
    @property
    def class_(self, /) -> str | None:
        """
        CSS class, only of parts.
        """
    @property
    def column_span(self, /) -> str | None:
        """
        Number of columns a cell spans.
        """
    @property
    def content(self, /) -> tuple[TextNode, ...]:
        """
        Paragraphs, lists, tables and so on, in order.
        """
    @property
    def row_span(self, /) -> str | None:
        """
        Number of rows a cell spans.
        """
    @property
    def start(self, /) -> str | None:
        """
        First number of an ordered list.
        """
    @property
    def style(self, /) -> str | None:
        """
        CSS style.
        """
    @property
    def style_sheet(self, /) -> str | None:
        """
        Style sheet of a short or long text.
        """
    @property
    def style_sheet_type(self, /) -> str | None:
        """
        Type of the style sheet.
        """
    @property
    def vertical_align(self, /) -> str | None:
        """
        Vertical alignment of a row or cell.
        """
    @property
    def width(self, /) -> str | None:
        """
        Width of a whole text.
        """

@final
class TextComplement:
    """
    A part of a text to be completed by the client or the bidder.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, caption: Text | None = None, value: ComplementValue | None = None, body: Text | None = None, tail: Text | None = None, catalogue_assignments: SupportsGetItem[int, CatalogueAssignment] = ..., id: str | None = None, mark: str | None = None, completed_by: str | None = None, empty: str | None = None, characteristic: str | None = None) -> TextComplement: ...
    def __replace__(self, /, **changes) -> TextComplement:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def body(self, /) -> Text | None:
        """
        The complement.
        """
    @property
    def caption(self, /) -> Text | None:
        """
        Text before the complement.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def characteristic(self, /) -> str | None:
        """
        Identifier of the STLB-Bau characteristic.
        """
    @property
    def completed_by(self, /) -> str | None:
        """
        Who completes it.
        """
    @property
    def empty(self, /) -> str | None:
        """
        Not completed.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier; kept from phase 83 to 84.
        """
    @property
    def mark(self, /) -> str | None:
        """
        Number of the mark in the text.
        """
    @property
    def tail(self, /) -> Text | None:
        """
        Text after the complement.
        """
    @property
    def value(self, /) -> ComplementValue | None:
        """
        The complement as a number.
        """

@disjoint_base
class TextNode:
    """
    Part of a text; the rules say which part may contain which.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @final
    class Attachment(TextNode):
        """
        Name of a file attached to a long text.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> TextNode.Attachment: ...
    @final
    class Cell(TextNode):
        """
        Data cell of a table row.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.Cell: ...
    @final
    class Complement(TextNode):
        """
        Text complement.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> TextComplement: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: TextComplement) -> TextNode.Complement: ...
    @final
    class Division(TextNode):
        """
        Division.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.Division: ...
    @final
    class HeaderCell(TextNode):
        """
        Header cell of a table row; without text complements.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.HeaderCell: ...
    @final
    class Image(TextNode):
        """
        Image.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Image: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Image) -> TextNode.Image: ...
    @final
    class LineBreak(TextNode):
        """
        Line break.
        """
        __match_args__: Final = ()
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /) -> TextNode.LineBreak: ...
    @final
    class List(TextNode):
        """
        Unordered list; in 3.1 lists are nested directly, since 3.2 in
        list items.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.List: ...
    @final
    class ListItem(TextNode):
        """
        Entry of a list.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.ListItem: ...
    @final
    class OrderedList(TextNode):
        """
        Ordered list.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.OrderedList: ...
    @final
    class PageBreak(TextNode):
        """
        Page break.
        """
        __match_args__: Final = ()
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /) -> TextNode.PageBreak: ...
    @final
    class Paragraph(TextNode):
        """
        Paragraph.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.Paragraph: ...
    @final
    class Span(TextNode):
        """
        Text with one style.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Span: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Span) -> TextNode.Span: ...
    @final
    class Table(TextNode):
        """
        Table.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Table: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Table) -> TextNode.Table: ...
    @final
    class Text(TextNode):
        """
        Text of a description; in a short text only multiline text.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> Text: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: Text) -> TextNode.Text: ...

@final
class TextSource:
    """
    The item or performance description that the text of an item refers to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, item: str | None = None, performance_description: str | None = None) -> TextSource: ...
    def __replace__(self, /, **changes) -> TextSource:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def item(self, /) -> str | None:
        """
        The item (Bezugsposition).
        """
    @property
    def kind(self, /) -> str | None:
        """
        The text refers to or repeats the other text.
        """
    @property
    def performance_description(self, /) -> str | None:
        """
        The performance description.
        """

@final
class Totals:
    """
    Totals of a bill, a category or a lot group, as given; nothing is
    calculated.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, total: str | None = None, discount_percent: str | None = None, discount_amount: str | None = None, total_after_discount: str | None = None, total_lump_sum: str | None = None, vat: str | None = None, total_net: str | None = None, total_net_components: ComponentTotals | None = None, vat_parts: SupportsGetItem[int, VatPart] = ..., vat_amount: str | None = None, total_gross: str | None = None) -> Totals: ...
    def __replace__(self, /, **changes) -> Totals:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def discount_amount(self, /) -> str | None:
        """
        Discount amount.
        """
    @property
    def discount_percent(self, /) -> str | None:
        """
        Discount in percent.
        """
    @property
    def total(self, /) -> str | None:
        """
        Total.
        """
    @property
    def total_after_discount(self, /) -> str | None:
        """
        Total after discount.
        """
    @property
    def total_gross(self, /) -> str | None:
        """
        Gross total.
        """
    @property
    def total_lump_sum(self, /) -> str | None:
        """
        Lump sum.
        """
    @property
    def total_net(self, /) -> str | None:
        """
        Net total.
        """
    @property
    def total_net_components(self, /) -> ComponentTotals | None:
        """
        Net totals of the unit price components.
        """
    @property
    def vat(self, /) -> str | None:
        """
        VAT rate in percent.
        """
    @property
    def vat_amount(self, /) -> str | None:
        """
        VAT amount.
        """
    @property
    def vat_parts(self, /) -> tuple[VatPart, ...]:
        """
        Totals per VAT rate.
        """

@final
class Usage:
    """
    Use of provided plant (Vorhalteleistung).
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, duration: str | None = None, duration_unit: str | None = None, base_items: SupportsGetItem[int, str] = ...) -> Usage: ...
    def __replace__(self, /, **changes) -> Usage:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def base_items(self, /) -> tuple[str, ...]:
        """
        The base items of an extension or dismantling item.
        """
    @property
    def duration(self, /) -> str | None:
        """
        Duration, in time units.
        """
    @property
    def duration_unit(self, /) -> str | None:
        """
        Time unit of the duration.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the provision.
        """

@final
class VatPart:
    """
    Net total and VAT amount of one VAT rate.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, total_net: str | None = None, vat_amount: str | None = None, vat_percent: str | None = None) -> VatPart: ...
    def __replace__(self, /, **changes) -> VatPart:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def total_net(self, /) -> str | None:
        """
        Net total.
        """
    @property
    def vat_amount(self, /) -> str | None:
        """
        VAT amount.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent.
        """

@final
class Version:
    """
    Version and edition of the GAEB DA XML standard.
    """
    V3_1_2007: Final[Version]
    """
    3.1, edition 2007-11 (any `VersDate` other than 2009-12).
    """
    V3_1_2009: Final[Version]
    """
    3.1, edition 2009-12; also read for version 3.0.
    """
    V3_2: Final[Version]
    """
    3.2, edition 2013-10.
    """
    V3_3: Final[Version]
    """
    3.3, edition 2021-05.
    """
    V3_4: Final[Version]
    """
    3.4, edition 2026-09.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __hash__(self, /) -> int: ...
    def __int__(self, /) -> int: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    def edition(self, /) -> str:
        """
        The edition written as `VersDate`.
        """
    def number(self, /) -> str:
        """
        The version number as written, e.g. `3.1`.
        """

@final
class WageChange:
    """
    A change of the wages (Lohnänderung) and the prices it applies to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, reference_wage: str | None = None, price_reduction: str | None = None, groups: SupportsGetItem[int, WageChangeGroup] = ...) -> WageChange: ...
    def __replace__(self, /, **changes) -> WageChange:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def groups(self, /) -> tuple[WageChangeGroup, ...]:
        """
        The parts of the bill and their factors.
        """
    @property
    def price_reduction(self, /) -> str | None:
        """
        Reduction of the prices in percent.
        """
    @property
    def reference_wage(self, /) -> str | None:
        """
        Name of the relevant wage.
        """

@final
class WageChangeGroup:
    """
    Parts of a bill and the factor of the wage change for them.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, parts: SupportsGetItem[int, WageChangePart] = ..., factor: str | None = None) -> WageChangeGroup: ...
    def __replace__(self, /, **changes) -> WageChangeGroup:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def factor(self, /) -> str | None:
        """
        Factor of the wage change.
        """
    @property
    def parts(self, /) -> tuple[WageChangePart, ...]:
        """
        The parts.
        """

@disjoint_base
class WageChangePart:
    """
    A part of a bill a wage change applies to.
    """
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @final
    class BillOfQuantities(WageChangePart):
        """
        A bill of quantities.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> WageChangePart.BillOfQuantities: ...
    @final
    class Item(WageChangePart):
        """
        An item.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> WageChangePart.Item: ...
    @final
    class Lot(WageChangePart):
        """
        A lot.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> WageChangePart.Lot: ...
    @final
    class LotGroup(WageChangePart):
        """
        A lot group.
        """
        __match_args__: Final = ("_0",)
        @property
        def _0(self, /) -> str: ...
        def __getitem__(self, key: SupportsIndex, /) -> Any: ...
        def __len__(self, /) -> int: ...
        def __new__(cls, /, _0: str) -> WageChangePart.LotGroup: ...

def convert(document: Document, *, version: Version | None = None, phase: str | None = None) -> tuple[Document, tuple[Loss, ...]]:
    """
    Takes a document to another version, phase or both.

    Content that the version or phase has no place for is left out, e.g. the
    prices of a cost estimate (82) in a tender (83). This holds too if the
    document is in that phase already: while someone works on it, it may have
    more than is allowed. Without `phase`, only the version counts. What the new version or
    phase requires in addition, such as the bidder of a bid, is left to the
    caller.

    Returns:
        The new document, and what was left out or replaced.

    Raises:
        ValueError: The version does not have the phase.
    """

def edit(document: Document, kind: type, change: Any) -> Document:
    """
    Replaces every value of the class `kind` by what `change` returns for it.
    The function of the package adds the types.
    """

def find(document: Document, kind: type) -> tuple:
    """
    All values of the class `kind`. The function of the package adds the types.
    """

def insert_entry(document: Document, entry: Entry, *, before: str | None = None, into: str | None = None) -> Document:
    """
    Adds an entry to the bill of quantities.

    Args:
        document: The document; it stays as it is.
        entry: The new entry.
        before: The identifier of the entry that comes next.
        into: The identifier of the category at whose end it goes. Without
            `before` and `into`, it goes to the end of the top level.

    Raises:
        TypeError: Both `before` and `into` are given.
        ValueError: The place does not exist, or items and categories would be
            next to each other.
    """

def move_entry(document: Document, id: str, *, before: str | None = None, into: str | None = None) -> Document:
    """
    Moves an entry with everything in it to another place in the bill, or to
    another position in the same category.

    The numbers stay, so two entries may have the same one afterwards;
    `renumber` gives new ones.

    Args:
        document: The document; it stays as it is.
        id: The identifier of the entry.
        before: The identifier of the entry that comes next.
        into: The identifier of the category at whose end it goes. Without
            `before` and `into`, it goes to the end of the top level.

    Raises:
        TypeError: Both `before` and `into` are given.
        ValueError: The entry or the place does not exist, the place is in the
            entry itself, or items and categories would be next to each other.
    """

def read_str(text: str) -> Document:
    """
    Reads a GAEB XML document of any version.

    White space around texts is dropped, except in formatted text, images,
    style sheets and rows of quantity takeoffs.

    Raises:
        ValueError: The text is not well-formed XML or nested too deeply, or
            its version or phase is missing or unknown.
    """

def remove_entry(document: Document, id: str) -> Document:
    """
    Removes the entry with the identifier `id` and everything in it.

    Raises:
        ValueError: The entry does not exist.
    """

def renumber(document: Document, *, step: SupportsIndex = 1) -> Document:
    """
    Numbers categories, items and markup items by their order, with as many
    digits as the breakdown of the bill says. An index is dropped.

    Only for bills that nobody else has yet: GAEB demands that the numbers of a
    tender (83) stay the same in the bid (84), and those of an order (86) up to
    the invoice.

    Args:
        document: The document; it stays as it is.
        step: Items are numbered in steps of this, so that others fit in between
            later; categories always in steps of 1.

    Raises:
        ValueError: The step is 0, or the breakdown has no level for an entry or
            one that is too short for its number.
    """

def take_over_bid(tender: Document, bid: Document) -> Document:
    """
    Puts the answers of a bid (84) into the tender it answers: the bidder,
    prices, text complements and so on. All else stays as in the tender.

    The result keeps the phase of the tender; `convert` makes the order (86).

    Raises:
        ValueError: The bid is of another phase or answers another tender.
    """

def version() -> str:
    """
    Returns the version of the library.
    """

def write_string(document: Document) -> str:
    """
    Writes a document as GAEB XML in its version and phase, following
    Canonical XML 1.0.

    The library does not validate: it writes what is in the document, also if
    something is still missing. So work can be saved at any time, and `read_str`
    reads all of it again. `convert` leaves out what the version and phase have
    no place for.

    Raises:
        ValueError: Content would get lost, because XML has no way to say it,
            e.g. a control character.
    """
