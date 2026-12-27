"""
Native extension module `bimrails_gaeb._core`.
"""

from collections.abc import Sequence
from decimal import Decimal
from typing import Any, Final, Literal, SupportsIndex, final
from typing_extensions import disjoint_base

__all__ = ["AdditionalText", "Address", "Alternative", "Article", "Attachment", "AuditNote", "AwardInfo", "Bank", "BillOfQuantities", "Breakdown", "CallOrder", "CashDiscount", "Catalogue", "CatalogueAssignment", "Category", "ChangeOrder", "ChangeOrderMark", "Communication", "ComparedItem", "ComplementValue", "ComponentLabel", "ConsortiumMember", "Content", "ContractParty", "CostApproach", "CostDetermination", "CostElement", "CostEntry", "CostReference", "CostSection", "CostType", "CpvCode", "Creation", "Currency", "Description", "Dimensions", "Document", "DueDate", "Entry", "Image", "Insurance", "Invoice", "InvoiceShare", "InvoiceTotal", "Item", "ItemFlags", "LifeCycleStage", "LotGroup", "Maintenance", "MarkedQuantity", "MarkupItem", "MasterAgreement", "NamedAddress", "Notice", "Offer", "OfferedPrice", "Order", "OrderItem", "OrderItemReference", "Payment", "PerformanceDescription", "Price", "PriceChange", "PriceComparison", "PriceModification", "PriceRange", "Product", "Project", "ProjectItemReference", "Property", "QuantityDetermination", "QuantityDeterminationInfo", "QuantityDeterminationLine", "QuantitySplit", "RawMaterialPrice", "RawMaterialShare", "Reference", "ReferenceGroup", "Remark", "Site", "Span", "StlbBau", "StlbCharacteristic", "SubDescription", "SustainabilityIndicator", "SustainabilityIndicatorInfo", "Table", "Text", "TextComplement", "TextNode", "TextSource", "Totals", "Usage", "UserValue", "VatPart", "WageChange", "WageChangeGroup", "WageChangePart", "Weight", "WorkPackage", "_edit", "_find_all"]

@final
class AdditionalText:
    """
    An additional text.
    """
    def __copy__(self, /) -> AdditionalText: ...
    def __deepcopy__(self, /, _memo: Any) -> AdditionalText: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, outline: Text | None = None, detail: Text | None = None) -> AdditionalText: ...
    def __replace__(self, /, *, outline: Text | None = ..., detail: Text | None = ...) -> AdditionalText:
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
    def __copy__(self, /) -> Address: ...
    def __deepcopy__(self, /, _memo: Any) -> Address: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, name2: str | None = None, name3: str | None = None, name4: str | None = None, street: str | None = None, postal_code: str | None = None, city: str | None = None, country: str | None = None, location_number: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., contact: str | None = None, phone: str | None = None, fax: str | None = None, email: str | None = None, vat_id: str | None = None, banks: Sequence[Bank] = ...) -> Address: ...
    def __replace__(self, /, *, name: str | None = ..., name2: str | None = ..., name3: str | None = ..., name4: str | None = ..., street: str | None = ..., postal_code: str | None = ..., city: str | None = ..., country: str | None = ..., location_number: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., contact: str | None = ..., phone: str | None = ..., fax: str | None = ..., email: str | None = ..., vat_id: str | None = ..., banks: Sequence[Bank] = ...) -> Address:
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
    def __copy__(self, /) -> Alternative: ...
    def __deepcopy__(self, /, _memo: Any) -> Alternative: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, group: str | None = None, number: str | None = None, awarded: str | None = None) -> Alternative: ...
    def __replace__(self, /, *, group: str | None = ..., number: str | None = ..., awarded: str | None = ...) -> Alternative:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def awarded(self, /) -> str | None:
        """
        Which of the base and its alternatives is awarded.

        Texts in GAEB: `AltAccept`, `BasReject`.
        """
    @property
    def group(self, /) -> str | None:
        """
        Number of the group (Zuordnungszahl).
        """
    @property
    def number(self, /) -> str | None:
        """
        Number within the group: 0 for the base, a higher number for each alternative.
        """

@final
class Article:
    """
    An article of a product.
    """
    def __copy__(self, /) -> Article: ...
    def __deepcopy__(self, /, _memo: Any) -> Article: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, brand: str | None = None, number: str | None = None, quantity: str | None = None, unit: str | None = None, outline: Text | None = None, additional_texts: Sequence[AdditionalText] = ...) -> Article: ...
    def __replace__(self, /, *, brand: str | None = ..., number: str | None = ..., quantity: str | None = ..., unit: str | None = ..., outline: Text | None = ..., additional_texts: Sequence[AdditionalText] = ...) -> Article:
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
class Attachment:
    """
    A file that belongs to a quantity takeoff, e.g. a photo or a drawing.
    """
    def __copy__(self, /) -> Attachment: ...
    def __deepcopy__(self, /, _memo: Any) -> Attachment: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, text: str | None = None, description: str | None = None, format: str | None = None, data: str | None = None) -> Attachment: ...
    def __replace__(self, /, *, name: str | None = ..., text: str | None = ..., description: str | None = ..., format: str | None = ..., data: str | None = ...) -> Attachment:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def data(self, /) -> str | None:
        """
        The content of the file, in Base64.
        """
    @property
    def description(self, /) -> str | None:
        """
        Description.
        """
    @property
    def format(self, /) -> str | None:
        """
        Format of the file.

        Texts in GAEB: `image/jpeg`, `image/gif`, `image/png`, `image/bmp`, `application/pdf`.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name of the file.
        """
    @property
    def text(self, /) -> str | None:
        """
        Text.
        """

@final
class AuditNote:
    """
    The result of an audit (Prüfvermerk) of an invoice or one of its items.
    """
    def __copy__(self, /) -> AuditNote: ...
    def __deepcopy__(self, /, _memo: Any) -> AuditNote: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, status: str | None = None, date: str | None = None, text: str | None = None) -> AuditNote: ...
    def __replace__(self, /, *, status: str | None = ..., date: str | None = ..., text: str | None = ...) -> AuditNote:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def date(self, /) -> str | None:
        """
        Date.
        """
    @property
    def status(self, /) -> str | None:
        """
        Whether it is approved.

        Texts in GAEB: `approved`, `partially approved`, `unapproved`.
        """
    @property
    def text(self, /) -> str | None:
        """
        Text.
        """

@final
class AwardInfo:
    """
    Information about the award.
    """
    def __copy__(self, /) -> AwardInfo: ...
    def __deepcopy__(self, /, _memo: Any) -> AwardInfo: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, bill_id: str | None = None, procedure: str | None = None, special: str | None = None, currency: Currency | None = None, bid_date: str | None = None, opening_date: str | None = None, opening_time: str | None = None, award_period_end: str | None = None, submission_place: str | None = None, construction_start: str | None = None, construction_end: str | None = None, contract_number: str | None = None, contract_date: str | None = None, acceptance_kind: str | None = None, acceptance_date: str | None = None, warranty_duration: str | None = None, warranty_unit: str | None = None, warranty_end: str | None = None, performance_bond: str | None = None, warranty_bond: str | None = None, change_orders: Sequence[ChangeOrder] = ..., maintenance: Maintenance | None = None, master_agreement: MasterAgreement | None = None, cash_discounts: Sequence[CashDiscount] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> AwardInfo: ...
    def __replace__(self, /, *, bill_id: str | None = ..., procedure: str | None = ..., special: str | None = ..., currency: Currency | None = ..., bid_date: str | None = ..., opening_date: str | None = ..., opening_time: str | None = ..., award_period_end: str | None = ..., submission_place: str | None = ..., construction_start: str | None = ..., construction_end: str | None = ..., contract_number: str | None = ..., contract_date: str | None = ..., acceptance_kind: str | None = ..., acceptance_date: str | None = ..., warranty_duration: str | None = ..., warranty_unit: str | None = ..., warranty_end: str | None = ..., performance_bond: str | None = ..., warranty_bond: str | None = ..., change_orders: Sequence[ChangeOrder] = ..., maintenance: Maintenance | None = ..., master_agreement: MasterAgreement | None = ..., cash_discounts: Sequence[CashDiscount] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> AwardInfo:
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

        Texts in GAEB: `OpenProc`, `ClosedProc`, `NegProc`, `NegProcOpen`, `CompetDialog`, `InnovationPartnership`, `OpenCall`, `SelectCall`, `SelectCallPostOpen`, `NegCont`, `IntNATO`.
        """
    @property
    def special(self, /) -> str | None:
        """
        Special kind of the award.

        Texts in GAEB: `Maint`, `MastAgree`, `MastMaintAgree`.
        """
    @property
    def submission_place(self, /) -> str | None:
        """
        Place to submit the bids.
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

        Texts in GAEB: `Months`, `Years`.
        """

@final
class Bank:
    """
    A bank account.
    """
    def __copy__(self, /) -> Bank: ...
    def __deepcopy__(self, /, _memo: Any) -> Bank: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, bank_code: str | None = None, account_number: str | None = None, bic: str | None = None, iban: str | None = None) -> Bank: ...
    def __replace__(self, /, *, name: str | None = ..., bank_code: str | None = ..., account_number: str | None = ..., bic: str | None = ..., iban: str | None = ...) -> Bank:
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
    def __copy__(self, /) -> BillOfQuantities: ...
    def __deepcopy__(self, /, _memo: Any) -> BillOfQuantities: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, name: str | None = None, title: str | None = None, cpv_codes: Sequence[CpvCode] = ..., change_order: ChangeOrderMark | None = None, date: str | None = None, text_completeness: str | None = None, breakdown: Sequence[Breakdown] = ..., component_count: str | None = None, component_labels: Sequence[ComponentLabel | None] = ..., time_unit: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., totals: Totals = ..., catalogues: Sequence[Catalogue] = ..., sustainability_indicators: Sequence[SustainabilityIndicatorInfo] = ..., cost_types: Sequence[CostType] = ..., quantity_determination: QuantityDeterminationInfo | None = None, content: Content = ..., lot_groups: Sequence[LotGroup] = ..., attachments: Sequence[Attachment] = ...) -> BillOfQuantities: ...
    def __replace__(self, /, *, id: str | None = ..., name: str | None = ..., title: str | None = ..., cpv_codes: Sequence[CpvCode] = ..., change_order: ChangeOrderMark | None = ..., date: str | None = ..., text_completeness: str | None = ..., breakdown: Sequence[Breakdown] = ..., component_count: str | None = ..., component_labels: Sequence[ComponentLabel | None] = ..., time_unit: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., totals: Totals = ..., catalogues: Sequence[Catalogue] = ..., sustainability_indicators: Sequence[SustainabilityIndicatorInfo] = ..., cost_types: Sequence[CostType] = ..., quantity_determination: QuantityDeterminationInfo | None = ..., content: Content = ..., lot_groups: Sequence[LotGroup] = ..., attachments: Sequence[Attachment] = ...) -> BillOfQuantities:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def attachments(self, /) -> tuple[Attachment, ...]:
        """
        Files that the quantity takeoffs refer to. A text line of a takeoff
        names one with `#Bild` and its name.
        """
    @property
    def breakdown(self, /) -> tuple[Breakdown, ...]:
        """
        Structure of the ordinal numbers, from the top level to the item.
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
    def component_count(self, /) -> str | None:
        """
        Number of unit price components: 0 or 2 to 6.

        Texts in GAEB: `0`, `2`, `3`, `4`, `5`, `6`.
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
    def text_completeness(self, /) -> str | None:
        """
        Which texts the bill contains.

        Texts in GAEB: `AllTxt`, `OutTxt`, `DetailTxt`.
        """
    @property
    def time_unit(self, /) -> str | None:
        """
        Time unit of the time quantities of the items.
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """
    @property
    def totals(self, /) -> Totals:
        """
        Totals.
        """

@final
class Breakdown:
    """
    One level of the ordinal number (Ordnungszahl), or of the number of a cost
    element.
    """
    def __copy__(self, /) -> Breakdown: ...
    def __deepcopy__(self, /, _memo: Any) -> Breakdown: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, name: str | None = None, length: str | None = None, numeric: str | None = None, alignment: str | None = None) -> Breakdown: ...
    def __replace__(self, /, *, kind: str | None = ..., name: str | None = ..., length: str | None = ..., numeric: str | None = ..., alignment: str | None = ...) -> Breakdown:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alignment(self, /) -> str | None:
        """
        Alignment of alphanumeric parts.

        Texts in GAEB: `left`, `right`.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the level.

        Texts in GAEB: `Lot`, `BoQLevel`, `Item`, `Index`.
        """
    @property
    def length(self, /) -> str | None:
        """
        Number of characters.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name of the level.
        """
    @property
    def numeric(self, /) -> str | None:
        """
        Whether only digits are allowed.

        Texts in GAEB: `Yes`, `No`.
        """

@final
class CallOrder:
    """
    Information about a call order (Einzelauftrag).
    """
    def __copy__(self, /) -> CallOrder: ...
    def __deepcopy__(self, /, _memo: Any) -> CallOrder: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, contact: str | None = None, attestor: str | None = None, location: Text | None = None) -> CallOrder: ...
    def __replace__(self, /, *, contact: str | None = ..., attestor: str | None = ..., location: Text | None = ...) -> CallOrder:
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
        Contact person.
        """
    @property
    def location(self, /) -> Text | None:
        """
        Where the work is done.
        """

@final
class CashDiscount:
    """
    A cash discount (Skonto).
    """
    def __copy__(self, /) -> CashDiscount: ...
    def __deepcopy__(self, /, _memo: Any) -> CashDiscount: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, days: str | None = None, day_kind: str | None = None, date: str | None = None, percent: str | None = None) -> CashDiscount: ...
    def __replace__(self, /, *, days: str | None = ..., day_kind: str | None = ..., date: str | None = ..., percent: str | None = ...) -> CashDiscount:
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
    def day_kind(self, /) -> str | None:
        """
        Which days count.

        Texts in GAEB: `work days`, `week days`, `calendar days`.
        """
    @property
    def days(self, /) -> str | None:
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
    def __copy__(self, /) -> Catalogue: ...
    def __deepcopy__(self, /, _memo: Any) -> Catalogue: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, kind: str | None = None, name: str | None = None, assignment: str | None = None) -> Catalogue: ...
    def __replace__(self, /, *, id: str | None = ..., kind: str | None = ..., name: str | None = ..., assignment: str | None = ...) -> Catalogue:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def assignment(self, /) -> str | None:
        """
        How entries are assigned.

        Texts in GAEB: `Unique`, `Multi`, `Percentaged`, `Absolute`, `PctAbs`.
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

        Texts in GAEB: `cost group DIN 276-81`, `cost group DIN 276-93`, `cost group DIN 276-06`, `cost group DIN 276-1 2008-12`, `cost group DIN 276 2018-12`, `locality`, `work category`, `cost unit`, `BIM`, `miscellaneous`.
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
    def __copy__(self, /) -> CatalogueAssignment: ...
    def __deepcopy__(self, /, _memo: Any) -> CatalogueAssignment: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, catalogue_id: str | None = None, code: str | None = None, quantity: str | None = None, quantity_kind: str | None = None) -> CatalogueAssignment: ...
    def __replace__(self, /, *, catalogue_id: str | None = ..., code: str | None = ..., quantity: str | None = ..., quantity_kind: str | None = ...) -> CatalogueAssignment:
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

        Texts in GAEB: `Absolut`, `Pct`.
        """

@final
class Category:
    """
    A category, e.g. a lot, section or title.
    """
    def __copy__(self, /) -> Category: ...
    def __deepcopy__(self, /, _memo: Any) -> Category: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, title: Text | None = None, cpv_codes: Sequence[CpvCode] = ..., change_order: ChangeOrderMark | None = None, alternative: Alternative | None = None, not_applicable: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., content: Content | None = None, totals: Totals = ..., alternative_bid_status: str | None = None, markup_requested: str | None = None, markup: str | None = None) -> Category: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., title: Text | None = ..., cpv_codes: Sequence[CpvCode] = ..., change_order: ChangeOrderMark | None = ..., alternative: Alternative | None = ..., not_applicable: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., content: Content | None = ..., totals: Totals = ..., alternative_bid_status: str | None = ..., markup_requested: str | None = ..., markup: str | None = ...) -> Category:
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

        Texts in GAEB: `Identical`, `Modified`, `New`, `N/A`.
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
    def full_number(self, /) -> str | None:
        """
        Full ordinal number, such as `01.02`. It joins the numbers of the categories above
        and the own one. `None` without an own number. Not in the XML.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup or markdown (Aufgebot, Abgebot) of the bidder on these prices, in
        percent. A markup further down replaces it, unless that is zero.
        """
    @property
    def markup_requested(self, /) -> str | None:
        """
        Bidders are asked for a markup or markdown on the given prices of the items
        in the category.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def not_applicable(self, /) -> str | None:
        """
        The category is dropped.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def number(self, /) -> str | None:
        """
        The part of the ordinal number for this level.
        """
    @property
    def title(self, /) -> Text | None:
        """
        Title.
        """
    @property
    def totals(self, /) -> Totals:
        """
        Totals.
        """

@final
class ChangeOrder:
    """
    A change order (Nachtrag).
    """
    def __copy__(self, /) -> ChangeOrder: ...
    def __deepcopy__(self, /, _memo: Any) -> ChangeOrder: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, phase: str | None = None, status: str | None = None, initiator: str | None = None, reasons: Text | None = None, contract_bill: str | None = None, date: str | None = None) -> ChangeOrder: ...
    def __replace__(self, /, *, number: str | None = ..., phase: str | None = ..., status: str | None = ..., initiator: str | None = ..., reasons: Text | None = ..., contract_bill: str | None = ..., date: str | None = ...) -> ChangeOrder:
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

        Texts in GAEB: `Owner`, `Contractor`.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number: 1 for the first change order (Nachtrag). 0 stands for the main contract
        (Hauptauftrag) and 999 for all work ordered so far.
        """
    @property
    def phase(self, /) -> str | None:
        """
        Step of the negotiation of the change order.

        Texts in GAEB: `CallChangOrder`, `SupplBid`, `SupplAgree`.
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

        Texts in GAEB: `Filed`, `Offered`, `FormAckn`, `Recog`, `ObjToRecj`, `Approved`, `Rejected`, `Withdrawn`.
        """

@final
class ChangeOrderMark:
    """
    The change order (Nachtrag) a part of a bill belongs to.
    """
    def __copy__(self, /) -> ChangeOrderMark: ...
    def __deepcopy__(self, /, _memo: Any) -> ChangeOrderMark: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, status: str | None = None) -> ChangeOrderMark: ...
    def __replace__(self, /, *, number: str | None = ..., status: str | None = ...) -> ChangeOrderMark:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def number(self, /) -> str | None:
        """
        Number of the change order. For 0 and 999, see `ChangeOrder`.
        """
    @property
    def status(self, /) -> str | None:
        """
        Status of the change order. A remark and a performance description have only the
        number.

        Texts in GAEB: `Filed`, `Offered`, `FormAckn`, `Recog`, `ObjToRecj`, `Approved`, `Rejected`, `Withdrawn`.
        """

@final
class Communication:
    """
    A question of one party and the answer of the other.
    """
    def __copy__(self, /) -> Communication: ...
    def __deepcopy__(self, /, _memo: Any) -> Communication: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, question: str | None = None, response: str | None = None) -> Communication: ...
    def __replace__(self, /, *, question: str | None = ..., response: str | None = ...) -> Communication:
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

@final
class ComparedItem:
    """
    An item in a comparison of prices.
    """
    def __copy__(self, /) -> ComparedItem: ...
    def __deepcopy__(self, /, _memo: Any) -> ComparedItem: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def full_number(self, /) -> str:
        """
        Full ordinal number.
        """
    @property
    def outline(self, /) -> str | None:
        """
        Short text.
        """
    @property
    def prices(self, /) -> tuple[OfferedPrice | None, ...]:
        """
        The price in each of the `offers`, in the same order. `None`
        if the document has none for this item.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit of measure.
        """

@disjoint_base
class ComplementValue:
    """
    The value of a text complement as a number; empty if not completed yet.
    """
    def __copy__(self, /) -> ComplementValue: ...
    def __deepcopy__(self, /, _memo: Any) -> ComplementValue: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Decimal(ComplementValue):
        """
        A decimal number.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> ComplementValue.Decimal: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Integer(ComplementValue):
        """
        An integer.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> ComplementValue.Integer: ...
        @property
        def value(self, /) -> str: ...

@final
class ComponentLabel:
    """
    Name and kind of a unit price component.
    """
    def __copy__(self, /) -> ComponentLabel: ...
    def __deepcopy__(self, /, _memo: Any) -> ComponentLabel: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str, kind: str | None = None) -> ComponentLabel: ...
    def __replace__(self, /, *, name: str = ..., kind: str | None = ...) -> ComponentLabel:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def kind(self, /) -> str | None:
        """
        What the component holds.

        Texts in GAEB: `Wages`, `Materials`, `Plant`, `Miscellaneous`, `Unknown`.
        """
    @property
    def name(self, /) -> str:
        """
        The name.
        """

@final
class ConsortiumMember:
    """
    A member of a consortium (Arbeitsgemeinschaft), or a single company.
    """
    def __copy__(self, /) -> ConsortiumMember: ...
    def __deepcopy__(self, /, _memo: Any) -> ConsortiumMember: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, description: str | None = None, address: Address | None = None) -> ConsortiumMember: ...
    def __replace__(self, /, *, id: str | None = ..., description: str | None = ..., address: Address | None = ...) -> ConsortiumMember:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def address(self, /) -> Address | None:
        """
        Address.
        """
    @property
    def description(self, /) -> str | None:
        """
        Description.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """

@disjoint_base
class Content:
    """
    The content of a bill or category: either categories or items. Remarks and
    performance descriptions can appear in both.
    """
    def __copy__(self, /) -> Content: ...
    def __deepcopy__(self, /, _memo: Any) -> Content: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Categories(Content):
        """
        Categories.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Sequence[Entry]) -> Content.Categories: ...
        @property
        def value(self, /) -> tuple[Entry, ...]: ...
    @final
    class Items(Content):
        """
        Items. If a file has other entries next to the list of items, which the
        schema does not allow, they are read as if they came first in it.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Sequence[Entry]) -> Content.Items: ...
        @property
        def value(self, /) -> tuple[Entry, ...]: ...

@final
class ContractParty:
    """
    A party of the contract: the client (Auftraggeber), or the bidder or
    contractor (Bieter, Auftragnehmer).
    """
    def __copy__(self, /) -> ContractParty: ...
    def __deepcopy__(self, /, _memo: Any) -> ContractParty: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, address: Address | None = None, data_processing_number: str | None = None, award_number: str | None = None, account_number: str | None = None, bidder_number: str | None = None, country_kind: str | None = None, country: str | None = None, sector: str | None = None, preference: str | None = None, subcontracting: str | None = None, insurance: Insurance | None = None, additional_texts: Sequence[AdditionalText] = ...) -> ContractParty: ...
    def __replace__(self, /, *, address: Address | None = ..., data_processing_number: str | None = ..., award_number: str | None = ..., account_number: str | None = ..., bidder_number: str | None = ..., country_kind: str | None = ..., country: str | None = ..., sector: str | None = ..., preference: str | None = ..., subcontracting: str | None = ..., insurance: Insurance | None = ..., additional_texts: Sequence[AdditionalText] = ...) -> ContractParty:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def account_number(self, /) -> str | None:
        """
        Account number of the party in the books of the other one: the debtor
        number of the client (Debitorennummer) or the creditor number of the
        contractor (Kreditorennummer).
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
        Country, as its international vehicle registration code.
        """
    @property
    def country_kind(self, /) -> str | None:
        """
        Kind of the country.

        Texts in GAEB: `EEA`, `Other`.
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

        Texts in GAEB: `WrkShopForDis`, `WrkShopForBli`, `DisplPers`, `Refugee`, `Persecutee`, `Other`.
        """
    @property
    def sector(self, /) -> str | None:
        """
        Sector of the bidder.

        Texts in GAEB: `Industry`, `Crafts`, `Dealer`, `UtilityComp`, `Other`.
        """
    @property
    def subcontracting(self, /) -> str | None:
        """
        Whether the work is done by the bidder or by subcontractors.

        Texts in GAEB: `InHouseWrk`, `LackOfInHouseCap`, `DespInHouseCap`.
        """

@final
class CostApproach:
    """
    A cost approach (Kostenansatz): the costs of one cost type per unit of the item.
    """
    def __copy__(self, /) -> CostApproach: ...
    def __deepcopy__(self, /, _memo: Any) -> CostApproach: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, cost_type: str | None = None, quantity: str | None = None, unit: str | None = None, output: str | None = None, value: str | None = None) -> CostApproach: ...
    def __replace__(self, /, *, cost_type: str | None = ..., quantity: str | None = ..., unit: str | None = ..., output: str | None = ..., value: str | None = ...) -> CostApproach:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def cost_per_unit(self, /) -> str | None:
        """
        Costs per unit of the cost type (Kosten pro Einheit): the value times the
        output, divided by the quantity. Not in the XML.
        """
    @property
    def cost_type(self, /) -> str | None:
        """
        Key of the cost type.
        """
    @property
    def output(self, /) -> str | None:
        """
        Output, e.g. in m² per hour. The value is already divided by it.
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
        Costs in the currency of the bill (Kalkulationswert).
        """

@final
class CostDetermination:
    """
    The costs of a construction project (Kostenermittlung), e.g. by DIN 276, or a
    construction cost catalogue (Baukostenkatalog), which belongs to no project.
    """
    def __copy__(self, /) -> CostDetermination: ...
    def __deepcopy__(self, /, _memo: Any) -> CostDetermination: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, bills_of_quantities: Sequence[BillOfQuantities] = ..., numbers: Literal["part", "full"] | None = None, name: str | None = None, title: str | None = None, kind: str | None = None, method: str | None = None, date: str | None = None, currency: Currency | None = None, basis_date: str | None = None, basis_documents: Sequence[AdditionalText] = ..., price_date: str | None = None, breakdown: Sequence[Breakdown] = ..., catalogues: Sequence[Catalogue] = ..., consortium_members: Sequence[ConsortiumMember] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., totals: Totals = ..., additional_texts: Sequence[AdditionalText] = ..., content: Sequence[CostEntry] = ...) -> CostDetermination: ...
    def __replace__(self, /, *, id: str | None = ..., bills_of_quantities: Sequence[BillOfQuantities] = ..., numbers: Literal["part", "full"] | None = ..., name: str | None = ..., title: str | None = ..., kind: str | None = ..., method: str | None = ..., date: str | None = ..., currency: Currency | None = ..., basis_date: str | None = ..., basis_documents: Sequence[AdditionalText] = ..., price_date: str | None = ..., breakdown: Sequence[Breakdown] = ..., catalogues: Sequence[Catalogue] = ..., consortium_members: Sequence[ConsortiumMember] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., totals: Totals = ..., additional_texts: Sequence[AdditionalText] = ..., content: Sequence[CostEntry] = ...) -> CostDetermination:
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
    def basis_date(self, /) -> str | None:
        """
        Date of the latest information that the costs are based on.
        """
    @property
    def basis_documents(self, /) -> tuple[AdditionalText, ...]:
        """
        List of the documents that the costs are based on, e.g. plans and minutes.
        """
    @property
    def bills_of_quantities(self, /) -> tuple[BillOfQuantities, ...]:
        """
        The bills of quantities that the cost elements refer to.
        """
    @property
    def breakdown(self, /) -> tuple[Breakdown, ...]:
        """
        Structure of the numbers, from the top level to the element.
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
    def consortium_members(self, /) -> tuple[ConsortiumMember, ...]:
        """
        Members of a consortium (Arbeitsgemeinschaft), or single companies.
        """
    @property
    def content(self, /) -> tuple[CostEntry, ...]:
        """
        Top level content.
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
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
    def kind(self, /) -> str | None:
        """
        Kind of the cost determination.

        Texts in GAEB: `cost estimate`, `cost estimation`, `cost determination`, `cost planning`, `other`.
        """
    @property
    def method(self, /) -> str | None:
        """
        Method of the cost determination.

        Texts in GAEB: `cost by area method`, `cost by object comparison`, `cost by elements`, `other`.
        """
    @property
    def name(self, /) -> str | None:
        """
        Short name.
        """
    @property
    def numbers(self, /) -> Literal["part", "full"] | None:
        """
        Which number the sections and elements have. Without it, `part` applies.
        """
    @property
    def price_date(self, /) -> str | None:
        """
        Date of the prices (Preisstand).
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """
    @property
    def totals(self, /) -> Totals:
        """
        Totals.
        """

@final
class CostElement:
    """
    A building element, e.g. an outer wall.
    """
    def __copy__(self, /) -> CostElement: ...
    def __deepcopy__(self, /, _memo: Any) -> CostElement: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, full_number: str | None = None, title: Text | None = None, catalogue_id: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., description: Description | None = None, remark: Text | None = None, properties: Sequence[Property] = ..., bill_element: str | None = None, quantity: str | None = None, unit: str | None = None, price: Price | None = None, markup: str | None = None, total: str | None = None, price_range: PriceRange | None = None, reference_groups: Sequence[ReferenceGroup] = ..., elements: Sequence[CostElement] = ...) -> CostElement: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., full_number: str | None = ..., title: Text | None = ..., catalogue_id: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., description: Description | None = ..., remark: Text | None = ..., properties: Sequence[Property] = ..., bill_element: str | None = ..., quantity: str | None = ..., unit: str | None = ..., price: Price | None = ..., markup: str | None = ..., total: str | None = ..., price_range: PriceRange | None = ..., reference_groups: Sequence[ReferenceGroup] = ..., elements: Sequence[CostElement] = ...) -> CostElement:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def bill_element(self, /) -> str | None:
        """
        The element refers to nothing else.

        Texts in GAEB: `Yes`.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def catalogue_id(self, /) -> str | None:
        """
        Identifier in a catalogue.
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def elements(self, /) -> tuple[CostElement, ...]:
        """
        The elements that this one consists of.
        """
    @property
    def full_number(self, /) -> str | None:
        """
        The full number.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup in percent.
        """
    @property
    def number(self, /) -> str | None:
        """
        The part of the number for this level.
        """
    @property
    def price(self, /) -> Price | None:
        """
        Unit price.
        """
    @property
    def price_range(self, /) -> PriceRange | None:
        """
        Range of the unit price in a catalogue.
        """
    @property
    def properties(self, /) -> tuple[Property, ...]:
        """
        Properties.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def reference_groups(self, /) -> tuple[ReferenceGroup, ...]:
        """
        What the element consists of.
        """
    @property
    def remark(self, /) -> Text | None:
        """
        Remark.
        """
    @property
    def title(self, /) -> Text | None:
        """
        Title.
        """
    @property
    def total(self, /) -> str | None:
        """
        Total with the markup, calculated from the quantity and the unit price, or
        else from the elements in this one. A value set here is kept only if
        there is nothing to calculate it from.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `m2`.
        """

@disjoint_base
class CostEntry:
    """
    An entry of a cost determination or of one of its sections.
    """
    def __copy__(self, /) -> CostEntry: ...
    def __deepcopy__(self, /, _memo: Any) -> CostEntry: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Category(CostEntry):
        """
        An element without quantity and costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostElement) -> CostEntry.Category: ...
        @property
        def value(self, /) -> CostElement: ...
    @final
    class Dimension(CostEntry):
        """
        An element with a quantity but without costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostElement) -> CostEntry.Dimension: ...
        @property
        def value(self, /) -> CostElement: ...
    @final
    class Element(CostEntry):
        """
        An element with costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostElement) -> CostEntry.Element: ...
        @property
        def value(self, /) -> CostElement: ...
    @final
    class Section(CostEntry):
        """
        A section, e.g. a cost group (Kostengruppe).
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostSection) -> CostEntry.Section: ...
        @property
        def value(self, /) -> CostSection: ...

@final
class CostReference:
    """
    A reference of a cost element to a part of the same file.
    """
    def __copy__(self, /) -> CostReference: ...
    def __deepcopy__(self, /, _memo: Any) -> CostReference: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, kind: str | None = None, portion: str | None = None, item: Item | None = None) -> CostReference: ...
    def __replace__(self, /, *, id: str | None = ..., kind: str | None = ..., portion: str | None = ..., item: Item | None = ...) -> CostReference:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def id(self, /) -> str | None:
        """
        Identifier of the part.
        """
    @property
    def item(self, /) -> Item | None:
        """
        Values that replace those of the item.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the reference.

        Texts in GAEB: `base`, `alternative`, `optional`.
        """
    @property
    def portion(self, /) -> str | None:
        """
        Share in percent.
        """

@final
class CostSection:
    """
    A section of a cost determination, e.g. a cost group (Kostengruppe).
    """
    def __copy__(self, /) -> CostSection: ...
    def __deepcopy__(self, /, _memo: Any) -> CostSection: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, full_number: str | None = None, title: Text | None = None, content: Sequence[CostEntry] = ..., properties: Sequence[Property] = ..., portion: str | None = None, totals: Totals = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> CostSection: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., full_number: str | None = ..., title: Text | None = ..., content: Sequence[CostEntry] = ..., properties: Sequence[Property] = ..., portion: str | None = ..., totals: Totals = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> CostSection:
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
    def content(self, /) -> tuple[CostEntry, ...]:
        """
        Sections and elements.
        """
    @property
    def full_number(self, /) -> str | None:
        """
        The full number.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def number(self, /) -> str | None:
        """
        The part of the number for this level.
        """
    @property
    def portion(self, /) -> str | None:
        """
        Share in percent. The totals do not depend on it.
        """
    @property
    def properties(self, /) -> tuple[Property, ...]:
        """
        Properties.
        """
    @property
    def title(self, /) -> Text | None:
        """
        Title.
        """
    @property
    def totals(self, /) -> Totals:
        """
        Totals.
        """

@final
class CostType:
    """
    A cost type of the cost approaches (Kostenart), e.g. wages. Exists only in
    documents about costs, calculations and catalogues.
    """
    def __copy__(self, /) -> CostType: ...
    def __deepcopy__(self, /, _memo: Any) -> CostType: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, description: Text | None = None, unit: str | None = None, markup: str | None = None) -> CostType: ...
    def __replace__(self, /, *, key: str | None = ..., description: Text | None = ..., unit: str | None = ..., markup: str | None = ...) -> CostType:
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
    def total(self, /) -> Decimal | None:
        """
        The costs of all items for this cost type, without the markup. Not in the
        XML.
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
    def __copy__(self, /) -> CpvCode: ...
    def __deepcopy__(self, /, _memo: Any) -> CpvCode: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, code: str | None = None, text: str | None = None) -> CpvCode: ...
    def __replace__(self, /, *, code: str | None = ..., text: str | None = ...) -> CpvCode:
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
    def __copy__(self, /) -> Creation: ...
    def __deepcopy__(self, /, _memo: Any) -> Creation: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, date: str | None = None, time: str | None = None, software: str | None = None, converter: str | None = None, certificate: str | None = None) -> Creation: ...
    def __replace__(self, /, *, date: str | None = ..., time: str | None = ..., software: str | None = ..., converter: str | None = ..., certificate: str | None = ...) -> Creation:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def certificate(self, /) -> str | None:
        """
        `Available` if the program has a certificate for this GAEB version.

        Texts in GAEB: `Available`.
        """
    @property
    def converter(self, /) -> str | None:
        """
        The program that converted it to GAEB (Umsetzprogramm).
        """
    @property
    def date(self, /) -> str | None:
        """
        Date, e.g. `2009-01-05`.
        """
    @property
    def software(self, /) -> str | None:
        """
        The program that created the document (Programmsystem).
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
    def __copy__(self, /) -> Currency: ...
    def __deepcopy__(self, /, _memo: Any) -> Currency: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, code: str | None = None, name: str | None = None) -> Currency: ...
    def __replace__(self, /, *, code: str | None = ..., name: str | None = ...) -> Currency:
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
    def name(self, /) -> str | None:
        """
        Name.
        """

@final
class Description:
    """
    The short and long text of an item, markup item, remark, performance
    description or sub-description.
    """
    def __copy__(self, /) -> Description: ...
    def __deepcopy__(self, /, _memo: Any) -> Description: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, stlb_bau: StlbBau | None = None, standard_number: str | None = None, standard_library: str | None = None, catalogue_number: str | None = None, client_complements: str | None = None, bidder_complements: str | None = None, detail: Text | None = None, outline_client_complements: str | None = None, outline: Text | None = None, submission_comment: Text | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Description: ...
    def __replace__(self, /, *, id: str | None = ..., stlb_bau: StlbBau | None = ..., standard_number: str | None = ..., standard_library: str | None = ..., catalogue_number: str | None = ..., client_complements: str | None = ..., bidder_complements: str | None = ..., detail: Text | None = ..., outline_client_complements: str | None = ..., outline: Text | None = ..., submission_comment: Text | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Description:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def bidder_complements(self, /) -> str | None:
        """
        The long text has text complements of the bidder.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues, only of performance descriptions.
        """
    @property
    def catalogue_number(self, /) -> str | None:
        """
        Number in the catalogue the text comes from. In a call order,
        it is the ordinal number in the bill of the time contract.
        """
    @property
    def client_complements(self, /) -> str | None:
        """
        The long text has text complements of the client.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def detail(self, /) -> Text | None:
        """
        Long text.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier. It is the same in tender and bid.
        """
    @property
    def outline(self, /) -> Text | None:
        """
        Short text.
        """
    @property
    def outline_client_complements(self, /) -> str | None:
        """
        The short text has text complements of the client.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def standard_library(self, /) -> str | None:
        """
        The library of the standard text.

        Texts in GAEB: `StLB`, `StLK`, `STLB-BauZ`.
        """
    @property
    def standard_number(self, /) -> str | None:
        """
        Number of the standard text (Standardleistungsnummer).
        """
    @property
    def stlb_bau(self, /) -> StlbBau | None:
        """
        Key of the standard text library STLB-Bau.
        """
    @property
    def submission_comment(self, /) -> Text | None:
        """
        Comment on a bid in a price comparison (84P). The schemas also allow it in a
        catalogue, a specification and a cost estimate, but GAEB does not intend it there.
        """

@final
class Dimensions:
    """
    The dimensions of an article.
    """
    def __copy__(self, /) -> Dimensions: ...
    def __deepcopy__(self, /, _memo: Any) -> Dimensions: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, unit: str | None = None, height: str | None = None, width: str | None = None, length: str | None = None) -> Dimensions: ...
    def __replace__(self, /, *, unit: str | None = ..., height: str | None = ..., width: str | None = ..., length: str | None = ...) -> Dimensions:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def height(self, /) -> str | None:
        """
        Height.
        """
    @property
    def length(self, /) -> str | None:
        """
        Length.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit of measure.
        """
    @property
    def width(self, /) -> str | None:
        """
        Width.
        """

@final
class Document:
    """
    A GAEB DA XML document.

    Its `kind` decides what it contains: most kinds a bill of quantities,
    others the costs of a construction project, or an order between a trade business and a
    wholesaler.
    """
    def __copy__(self, /) -> Document: ...
    def __deepcopy__(self, /, _memo: Any) -> Document: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"], creation: Creation = ..., project: Project | None = None, kind: Literal["quantity determination", "cost catalogue", "cost determination", "calculation", "catalogue", "specification", "cost estimate", "tender", "bid", "alternative bid", "order", "time contract tender", "time contract bid", "time contract", "call order", "order confirmation", "invoice", "invoice supplement", "price inquiry", "quotation", "purchase order", "purchase order confirmation"], award: AwardInfo | None = None, call_order: CallOrder | None = None, client: ContractParty | None = None, requesters: Sequence[NamedAddress] = ..., contractor: ContractParty | None = None, sites: Sequence[Site] = ..., award_texts: Sequence[AdditionalText] = ..., bill_of_quantities: BillOfQuantities | None = None, invoice: Invoice | None = None, cost_determination: CostDetermination | None = None, order: Order | None = None, wage_change: WageChange | None = None, additional_texts: Sequence[AdditionalText] = ..., white_space: str | None = None) -> Document: ...
    def __replace__(self, /, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] = ..., creation: Creation = ..., project: Project | None = ..., kind: Literal["quantity determination", "cost catalogue", "cost determination", "calculation", "catalogue", "specification", "cost estimate", "tender", "bid", "alternative bid", "order", "time contract tender", "time contract bid", "time contract", "call order", "order confirmation", "invoice", "invoice supplement", "price inquiry", "quotation", "purchase order", "purchase order confirmation"] = ..., award: AwardInfo | None = ..., call_order: CallOrder | None = ..., client: ContractParty | None = ..., requesters: Sequence[NamedAddress] = ..., contractor: ContractParty | None = ..., sites: Sequence[Site] = ..., award_texts: Sequence[AdditionalText] = ..., bill_of_quantities: BillOfQuantities | None = ..., invoice: Invoice | None = ..., cost_determination: CostDetermination | None = ..., order: Order | None = ..., wage_change: WageChange | None = ..., additional_texts: Sequence[AdditionalText] = ..., white_space: str | None = ...) -> Document:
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
        Additional texts of the award or invoice.
        """
    @property
    def bill_of_quantities(self, /) -> BillOfQuantities | None:
        """
        The bill of quantities. A cost determination has its own list of bills.
        """
    @property
    def call_order(self, /) -> CallOrder | None:
        """
        Information about a call order.
        """
    @property
    def client(self, /) -> ContractParty | None:
        """
        The client (Auftraggeber).
        """
    @property
    def contractor(self, /) -> ContractParty | None:
        """
        The bidder or contractor (Bieter, Auftragnehmer).
        """
    def convert(self, /, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"]) -> tuple[Document, tuple[Notice, ...]]:
        """
        Converts the document to another version. A `WorkPackage` makes a document of
        another kind.

        Content that the version does not allow is left out. A bid keeps it, because its
        amounts depend on it. It is reported here, and `to_xml` leaves it out.

        Version 3.1 hardly says what belongs to which kind of document, so what 3.2 does not
        allow is left out too, e.g. prices in a tender.

        Nothing is made up. If the version requires more, the caller has to add it.

        If the version changes, `creation` loses the names and the certificate of the programs
        that wrote the old file. The caller sets the new ones.

        Args:
            version: The version. The number behind the hyphen is the year of the edition.

        Returns:
            The new document, and what was left out or replaced. Content that the version only
            writes in another way is not listed, for example nested lists.

        Raises:
            Error: The version does not have this kind of document.
        """
    @property
    def cost_determination(self, /) -> CostDetermination | None:
        """
        The cost determination or the construction cost catalogue.
        """
    @property
    def creation(self, /) -> Creation:
        """
        Creation date, time and software.
        """
    @staticmethod
    def from_xml(data: bytes | bytearray) -> Document:
        """
        Reads a GAEB XML document of any version.

        Totals, VAT, the quantities of takeoffs and all other values that can be
        calculated are not taken from the file. They are calculated here and after
        every change of the document. `notices` says where the file states something else.

        If an item has a total and a unit price but no quantity, as in most bids, its
        quantity is calculated from them. An item of a bid without a total does not count.

        Errors in the XML are accepted if the content is still clear, e.g. control
        characters, which are dropped, or a `&` that is not escaped. White space around
        texts is dropped too, except in formatted text, images, style sheets and rows of
        quantity takeoffs.

        Elements and attributes that are not part of GAEB DA XML, such as those of a
        vendor, are ignored. They are missing when the document is written again.

        Args:
            data: The bytes of the file, which say themselves which encoding they have.

        Raises:
            Error: The file is truncated, is not XML or is nested too deeply, its
                encoding is unknown or wrong, or its version or kind is missing or unknown.
        """
    def insert_entry(self, /, entry: Entry, *, before: str | None = None, into: str | None = None) -> Document:
        """
        Adds an entry to the bill of quantities, e.g. a new one, a copy of one that is
        already there, or one of another bill.

        The entry and those in it get a new identifier if they have none, or one that is
        already used in the document. References from one of them to another follow. All
        other references stay as they are: a copy of a markup item applies to the same items
        as the original. In an entry of another bill, they can lead to nothing or to
        something else here, e.g. to another catalogue. The numbers stay too; `renumber`
        assigns new ones.

        Args:
            entry: The new entry.
            before: The identifier of the entry to insert it in front of.
            into: The identifier of the category to append it to. Without `before`
                and `into`, the entry goes to the end of the top level.

        Raises:
            TypeError: Both `before` and `into` are given.
            Error: The place does not exist, or items and categories would be
                next to each other.
        """
    @property
    def invoice(self, /) -> Invoice | None:
        """
        The invoice for the work.
        """
    @property
    def kind(self, /) -> Literal["quantity determination", "cost catalogue", "cost determination", "calculation", "catalogue", "specification", "cost estimate", "tender", "bid", "alternative bid", "order", "time contract tender", "time contract bid", "time contract", "call order", "order confirmation", "invoice", "invoice supplement", "price inquiry", "quotation", "purchase order", "purchase order confirmation"]:
        """
        What kind of document it is, e.g. `bid`. GAEB calls it the exchange phase.
        """
    def move_entry(self, /, id: str, *, before: str | None = None, into: str | None = None) -> Document:
        """
        Moves an entry and everything in it to another place in the bill.

        The numbers do not change, so two entries may have the same number
        afterwards. Use `renumber` to assign new ones.

        Args:
            id: The identifier of the entry.
            before: The identifier of the entry to move it in front of.
            into: The identifier of the category to append it to. Without `before`
                and `into`, the entry goes to the end of the top level.

        Raises:
            TypeError: Both `before` and `into` are given.
            Error: The entry or the place does not exist, the place is inside
                the entry, or items and categories would be next to each other.
        """
    def notices(self, /) -> tuple[Notice, ...]:
        """
        Returns what is missing or wrong in the document for its version and kind, in the
        order of the document.

        If there are none, or only those of the kinds `unanswered` and `deviating`, the file
        from `to_xml` is valid by the GAEB schema. A document with notices can still be
        edited, converted and written, for example as a draft.

        They are found anew with each call. Content without a place in the file of a bid
        is no notice, because `to_xml` leaves it out.
        """
    @property
    def order(self, /) -> Order | None:
        """
        The order between a trade business and a wholesaler.
        """
    @property
    def project(self, /) -> Project | None:
        """
        The project.
        """
    def remove_entry(self, /, id: str) -> Document:
        """
        Removes the entry with the identifier `id` and everything in it.

        It also disappears from the lists that name it: the lots of a lot group, the items
        of a markup item, the base items of an extended use, and the parts of a wage change.
        A lot group or a wage change with nothing left to apply to is removed too. A
        `TextSource` that names the entry stays, because it shows that the text of its item is
        incomplete.

        Raises:
            Error: The entry does not exist.
        """
    def renumber(self, /, *, step: SupportsIndex = 1) -> Document:
        """
        Renumbers categories and all kinds of items in their current order, with as
        many digits as the breakdown of the bill defines. Indices are removed. Remarks
        and performance descriptions keep their numbers.

        Use it only before the bill is sent to anyone. GAEB requires the numbers of a
        tender to stay the same in the bid, and those of an order up
        to the invoice.

        Args:
            step: The distance between the numbers of two items, e.g. 10 to leave
                room for later additions. Categories are always numbered in steps
                of 1.

        Raises:
            Error: The step is 0, the breakdown has no level for an entry, or a
                number does not fit into its level.
        """
    @property
    def requesters(self, /) -> tuple[NamedAddress, ...]:
        """
        The parties for whom the work is done (Bedarfsträger).
        """
    @property
    def sites(self, /) -> tuple[Site, ...]:
        """
        Construction sites and the places to notify about them.
        """
    def to_xml(self, /) -> bytes:
        """
        Writes the document as GAEB XML in its version and kind, following
        Canonical XML 1.0, which is always in UTF-8.

        A document can be saved while it is still incomplete, and `from_xml` reads all of it
        again. `notices` says what is missing or wrong. Use `convert` to leave out what the
        version and kind do not allow. For a bid this happens here, because its amounts depend
        on such content.

        Raises:
            Error: XML cannot represent the content, e.g. a control character.
        """
    @property
    def version(self, /) -> Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"]:
        """
        Version of the GAEB DA XML standard: `3.1-2007`, `3.1-2009`, `3.2`, `3.3-2021`,
        `3.3-2023` or `3.4`.
        """
    @property
    def wage_change(self, /) -> WageChange | None:
        """
        A change of the wages and the prices it applies to.
        """
    @property
    def white_space(self, /) -> str | None:
        """
        Whether white space in the texts is kept (`preserve`) or not
        (`default`). Exists only in 3.1, where white space is kept if this is
        missing.

        Texts in GAEB: `default`, `preserve`.
        """

@final
class DueDate:
    """
    A date by which something is due, given as a day or a calendar week.
    """
    def __copy__(self, /) -> DueDate: ...
    def __deepcopy__(self, /, _memo: Any) -> DueDate: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, date: str | None = None, time: str | None = None, week: str | None = None) -> DueDate: ...
    def __replace__(self, /, *, date: str | None = ..., time: str | None = ..., week: str | None = ...) -> DueDate:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def date(self, /) -> str | None:
        """
        Date.
        """
    @property
    def time(self, /) -> str | None:
        """
        Time; only of a delivery.
        """
    @property
    def week(self, /) -> str | None:
        """
        Number of the calendar week.
        """

@disjoint_base
class Entry:
    """
    An entry of the content of a bill or category.
    """
    def __copy__(self, /) -> Entry: ...
    def __deepcopy__(self, /, _memo: Any) -> Entry: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Category(Entry):
        """
        A category. It cannot be next to items.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Category) -> Entry.Category: ...
        @property
        def value(self, /) -> Category: ...
    @final
    class ClientMarkup(Entry):
        """
        A markup that the client sets in a master agreement.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: MarkupItem) -> Entry.ClientMarkup: ...
        @property
        def value(self, /) -> MarkupItem: ...
    @final
    class ContractorMarkup(Entry):
        """
        A markup that the contractor offers in a master agreement.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: MarkupItem) -> Entry.ContractorMarkup: ...
        @property
        def value(self, /) -> MarkupItem: ...
    @final
    class Hourly(Entry):
        """
        Hourly paid work (Stundenlohnarbeiten) in a master agreement. It cannot be next
        to categories, and neither can the other items for master agreements.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Item) -> Entry.Hourly: ...
        @property
        def value(self, /) -> Item: ...
    @final
    class Item(Entry):
        """
        An item. It cannot be next to categories.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Item) -> Entry.Item: ...
        @property
        def value(self, /) -> Item: ...
    @final
    class MarkupItem(Entry):
        """
        A markup item (Zuschlagsposition). It cannot be next to categories.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: MarkupItem) -> Entry.MarkupItem: ...
        @property
        def value(self, /) -> MarkupItem: ...
    @final
    class Material(Entry):
        """
        Material in a master agreement.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Item) -> Entry.Material: ...
        @property
        def value(self, /) -> Item: ...
    @final
    class PerformanceDescription(Entry):
        """
        A performance description (Ausführungsbeschreibung).
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: PerformanceDescription) -> Entry.PerformanceDescription: ...
        @property
        def value(self, /) -> PerformanceDescription: ...
    @final
    class Remark(Entry):
        """
        A remark (Hinweistext).
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Remark) -> Entry.Remark: ...
        @property
        def value(self, /) -> Remark: ...

@final
class Image:
    """
    An embedded image.
    """
    def __copy__(self, /) -> Image: ...
    def __deepcopy__(self, /, _memo: Any) -> Image: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, data: str, align: str | None = None, border: str | None = None, horizontal_space: str | None = None, vertical_space: str | None = None, width: str | None = None, format: str | None = None, name: str | None = None, encoding: str | None = None) -> Image: ...
    def __replace__(self, /, *, data: str = ..., align: str | None = ..., border: str | None = ..., horizontal_space: str | None = ..., vertical_space: str | None = ..., width: str | None = ..., format: str | None = ..., name: str | None = ..., encoding: str | None = ...) -> Image:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment.

        Texts in GAEB: `left`, `center`, `right`, `justify`.
        """
    @property
    def border(self, /) -> str | None:
        """
        Border width.
        """
    @property
    def data(self, /) -> str:
        """
        The encoded image data, including white space.
        """
    @property
    def encoding(self, /) -> str | None:
        """
        Encoding of the data.

        Texts in GAEB: `base64`.
        """
    @property
    def format(self, /) -> str | None:
        """
        Format of the image.

        Texts in GAEB: `image/jpeg`, `image/gif`, `image/png`, `image/bmp`, `application/pdf`.
        """
    @property
    def horizontal_space(self, /) -> str | None:
        """
        Horizontal space.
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
class Insurance:
    """
    Membership in the employers' liability insurance association.
    """
    def __copy__(self, /) -> Insurance: ...
    def __deepcopy__(self, /, _memo: Any) -> Insurance: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, since: str | None = None, number: str | None = None) -> Insurance: ...
    def __replace__(self, /, *, name: str | None = ..., since: str | None = ..., number: str | None = ...) -> Insurance:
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
class Invoice:
    """
    An invoice (Rechnung) for construction work, or of a supplier in an
    `Order`.

    Its amounts are not calculated, because the client defines how they follow from
    the bill of quantities.
    """
    def __copy__(self, /) -> Invoice: ...
    def __deepcopy__(self, /, _memo: Any) -> Invoice: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, date: str | None = None, kind: str | None = None, credit_note: str | None = None, settlement: str | None = None, sequence_number: str | None = None, service_start: str | None = None, service_end: str | None = None, issuer: NamedAddress | None = None, recipient: NamedAddress | None = None, audit_notes: Sequence[AuditNote] = ..., budget_item: str | None = None, booking_number: str | None = None, quantity_determination_note: str | None = None, shares: Sequence[InvoiceShare] = ..., currency: Currency | None = None, legal_text: str | None = None, value_date: str | None = None, additional_texts: Sequence[AdditionalText] = ..., totals: Sequence[InvoiceTotal] = ..., cash_discounts: Sequence[CashDiscount] = ..., payments: Sequence[Payment] = ..., previous_invoices: Sequence[Invoice] = ..., vat_amount: str | None = None, total_net: str | None = None, total_gross: str | None = None) -> Invoice: ...
    def __replace__(self, /, *, number: str | None = ..., date: str | None = ..., kind: str | None = ..., credit_note: str | None = ..., settlement: str | None = ..., sequence_number: str | None = ..., service_start: str | None = ..., service_end: str | None = ..., issuer: NamedAddress | None = ..., recipient: NamedAddress | None = ..., audit_notes: Sequence[AuditNote] = ..., budget_item: str | None = ..., booking_number: str | None = ..., quantity_determination_note: str | None = ..., shares: Sequence[InvoiceShare] = ..., currency: Currency | None = ..., legal_text: str | None = ..., value_date: str | None = ..., additional_texts: Sequence[AdditionalText] = ..., totals: Sequence[InvoiceTotal] = ..., cash_discounts: Sequence[CashDiscount] = ..., payments: Sequence[Payment] = ..., previous_invoices: Sequence[Invoice] = ..., vat_amount: str | None = ..., total_net: str | None = ..., total_gross: str | None = ...) -> Invoice:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def additional_texts(self, /) -> tuple[AdditionalText, ...]:
        """
        Additional texts. Those of other invoices are in the field `award_texts` of the
        document.
        """
    @property
    def audit_notes(self, /) -> tuple[AuditNote, ...]:
        """
        Results of the audit.
        """
    @property
    def booking_number(self, /) -> str | None:
        """
        Booking number.
        """
    @property
    def budget_item(self, /) -> str | None:
        """
        Budget item of the client (Haushaltsstelle).
        """
    @property
    def cash_discounts(self, /) -> tuple[CashDiscount, ...]:
        """
        Cash discounts (Skonto) and periods of payment.
        """
    @property
    def credit_note(self, /) -> str | None:
        """
        Whether it is a credit note (Gutschrift).

        Texts in GAEB: `Yes`.
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
        """
    @property
    def date(self, /) -> str | None:
        """
        Date.
        """
    @property
    def issuer(self, /) -> NamedAddress | None:
        """
        Who issues the invoice.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind.

        Texts in GAEB: `deduction`, `final account`, `part final account`, `advance payment`, `single invoice`, `pro forma invoice`, `reviewed invoice`.
        """
    @property
    def legal_text(self, /) -> str | None:
        """
        Texts required by law.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number. In a supplement, it is that of the electronic invoice that the file belongs to.
        """
    @property
    def payments(self, /) -> tuple[Payment, ...]:
        """
        Payments received so far.
        """
    @property
    def previous_invoices(self, /) -> tuple[Invoice, ...]:
        """
        Invoices issued before this one.
        """
    @property
    def quantity_determination_note(self, /) -> str | None:
        """
        Note about an enclosed quantity determination.
        """
    @property
    def recipient(self, /) -> NamedAddress | None:
        """
        Who receives the invoice.
        """
    @property
    def sequence_number(self, /) -> str | None:
        """
        Position in the series, e.g. 3 for the third interim invoice.
        """
    @property
    def service_end(self, /) -> str | None:
        """
        Last day of the work.
        """
    @property
    def service_start(self, /) -> str | None:
        """
        First day of the work.
        """
    @property
    def settlement(self, /) -> str | None:
        """
        Which work the invoices of a series contain.

        Texts in GAEB: `accumulated`, `periodic`.
        """
    @property
    def shares(self, /) -> tuple[InvoiceShare, ...]:
        """
        The amounts that lead to the total, in the order of their calculation.
        """
    @property
    def total_gross(self, /) -> str | None:
        """
        Gross total.
        """
    @property
    def total_net(self, /) -> str | None:
        """
        Net total of a previous invoice.
        """
    @property
    def totals(self, /) -> tuple[InvoiceTotal, ...]:
        """
        Sum of the items for each VAT rate.
        """
    @property
    def value_date(self, /) -> str | None:
        """
        Date from which on the periods of payment count (Valuta).
        """
    @property
    def vat_amount(self, /) -> str | None:
        """
        VAT of a previous invoice.
        """

@final
class InvoiceShare:
    """
    An amount that leads to the total of an invoice (Rechnungsanteil), such as the
    price of the work, a retention or a subtotal.
    """
    def __copy__(self, /) -> InvoiceShare: ...
    def __deepcopy__(self, /, _memo: Any) -> InvoiceShare: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, name: str | None = None, amount: str | None = None, percent: str | None = None, counterclaim: str | None = None) -> InvoiceShare: ...
    def __replace__(self, /, *, kind: str | None = ..., name: str | None = ..., amount: str | None = ..., percent: str | None = ..., counterclaim: str | None = ...) -> InvoiceShare:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def amount(self, /) -> str | None:
        """
        The amount.
        """
    @property
    def counterclaim(self, /) -> str | None:
        """
        Whether it is a counterclaim (Gegenforderung), which is deducted.

        Texts in GAEB: `Yes`.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind.

        Texts in GAEB: `basic amount`, `security deposit for fulfillment of a contract`, `security deposit for requirements off defects`, `security deposit`, `contract penalty`, `construction sign building-blackboard`, `power consumed on site`, `water`, `preparation`, `insurance against builder's risk`, `construction withholding tax`, `other type of discount`, `amount payments received`, `amount invoices`, `outstanding amount`, `subtotal`, `small contract extra amount`, `percentage extra or deduction amount`, `discount`, `VAT`.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name.
        """
    @property
    def percent(self, /) -> str | None:
        """
        The amount in percent.
        """

@final
class InvoiceTotal:
    """
    The sum of the items with one VAT rate, as stated by the supplier.
    """
    def __copy__(self, /) -> InvoiceTotal: ...
    def __deepcopy__(self, /, _memo: Any) -> InvoiceTotal: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, vat_percent: str | None = None, total: str | None = None) -> InvoiceTotal: ...
    def __replace__(self, /, *, vat_percent: str | None = ..., total: str | None = ...) -> InvoiceTotal:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def total(self, /) -> str | None:
        """
        Sum of the items.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent.
        """

@final
class Item:
    """
    An item (Position).
    """
    def __copy__(self, /) -> Item: ...
    def __deepcopy__(self, /, _memo: Any) -> Item: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, index: str | None = None, alternative: Alternative | None = None, flags: ItemFlags = ..., change_order: ChangeOrderMark | None = None, text_source: TextSource | None = None, usage: Usage | None = None, quantity_to_be_determined: str | None = None, quantity: str | None = None, quantity_splits: Sequence[QuantitySplit] = ..., predicted_quantity: str | None = None, predicted_total: str | None = None, billed_quantity: str | None = None, unit: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., price: Price | None = None, price_range: PriceRange | None = None, wage_range: PriceRange | None = None, vat_percent: str | None = None, price_info: str | None = None, time_quantity: str | None = None, description: Description | None = None, bidder_comments: Sequence[Text] = ..., leading_description: str | None = None, sub_descriptions: Sequence[SubDescription] = ..., product: Product | None = None, audit_notes: Sequence[AuditNote] = ..., alternative_bid_status: str | None = None, cost_approaches: Sequence[CostApproach] = ..., quantity_determination: QuantityDetermination | None = None, sustainability: Sequence[SustainabilityIndicator] = ..., markup_requested: str | None = None, markup: str | None = None) -> Item: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., index: str | None = ..., alternative: Alternative | None = ..., flags: ItemFlags = ..., change_order: ChangeOrderMark | None = ..., text_source: TextSource | None = ..., usage: Usage | None = ..., quantity_to_be_determined: str | None = ..., quantity: str | None = ..., quantity_splits: Sequence[QuantitySplit] = ..., predicted_quantity: str | None = ..., predicted_total: str | None = ..., billed_quantity: str | None = ..., unit: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., price: Price | None = ..., price_range: PriceRange | None = ..., wage_range: PriceRange | None = ..., vat_percent: str | None = ..., price_info: str | None = ..., time_quantity: str | None = ..., description: Description | None = ..., bidder_comments: Sequence[Text] = ..., leading_description: str | None = ..., sub_descriptions: Sequence[SubDescription] = ..., product: Product | None = ..., audit_notes: Sequence[AuditNote] = ..., alternative_bid_status: str | None = ..., cost_approaches: Sequence[CostApproach] = ..., quantity_determination: QuantityDetermination | None = ..., sustainability: Sequence[SustainabilityIndicator] = ..., markup_requested: str | None = ..., markup: str | None = ...) -> Item:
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

        Texts in GAEB: `Identical`, `Modified`, `New`, `N/A`.
        """
    @property
    def audit_notes(self, /) -> tuple[AuditNote, ...]:
        """
        Results of the audit of an invoice.
        """
    @property
    def bidder_comments(self, /) -> tuple[Text, ...]:
        """
        Comments of the bidder.
        """
    @property
    def billed_quantity(self, /) -> str | None:
        """
        Quantity in an invoice (Rechnungsmenge).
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
        Cost approaches, only in documents about costs, calculations and catalogues.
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
    def full_number(self, /) -> str | None:
        """
        Full ordinal number, such as `01.02.0010` or, with an index, `01.02.0010.A`. It
        joins the numbers of the categories above and the own one. `None` without an own
        number. Not in the XML.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def index(self, /) -> str | None:
        """
        Index of the ordinal number: one letter, digit or underscore.
        """
    @property
    def leading_description(self, /) -> str | None:
        """
        The text is the leading description of the sub-descriptions
        (Leitbeschreibung).

        Texts in GAEB: `Yes`.
        """
    @property
    def markup(self, /) -> str | None:
        """
        Markup or markdown (Aufgebot, Abgebot) of the bidder on the unit price or on the
        cost of material, in percent. If it is missing or zero, that of the category
        applies to the unit price.
        """
    @property
    def markup_requested(self, /) -> str | None:
        """
        Bidders are asked for a markup or markdown on the given unit price.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def number(self, /) -> str | None:
        """
        The part of the ordinal number for this item.
        """
    @property
    def predicted_quantity(self, /) -> str | None:
        """
        Predicted quantity.
        """
    @property
    def predicted_total(self, /) -> str | None:
        """
        The total that the client expects for material, which is paid by its cost.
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

        Texts in GAEB: `approx`, `lump`, `scope`, `to`.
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

        Texts in GAEB: `Yes`.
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
    def total(self, /) -> Decimal | None:
        """
        Total after the discount and the markup of a time contract; `None` if the item
        does not count, if its price is missing, if its quantity is missing except for
        a lump sum, or if one of them is not a number.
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
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent, if it differs from that of the category or bill.
        """
    @property
    def wage_range(self, /) -> PriceRange | None:
        """
        Range of the wage part of the unit price in a catalogue.
        """

@final
class ItemFlags:
    """
    Flags that say what kind of item it is. Several can apply.
    """
    def __copy__(self, /) -> ItemFlags: ...
    def __deepcopy__(self, /, _memo: Any) -> ItemFlags: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, provisional: str | None = None, provisional_awarded: str | None = None, lump_sum: str | None = None, not_applicable: str | None = None, not_offered: str | None = None, hourly: str | None = None, key_item: str | None = None, price_breakdown_requested: str | None = None, marked: str | None = None) -> ItemFlags: ...
    def __replace__(self, /, *, provisional: str | None = ..., provisional_awarded: str | None = ..., lump_sum: str | None = ..., not_applicable: str | None = ..., not_offered: str | None = ..., hourly: str | None = ..., key_item: str | None = ..., price_breakdown_requested: str | None = ..., marked: str | None = ...) -> ItemFlags:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def hourly(self, /) -> str | None:
        """
        Hourly paid work (Stundenlohnarbeiten).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def key_item(self, /) -> str | None:
        """
        Key item (Schwerpunktposition).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def lump_sum(self, /) -> str | None:
        """
        Lump sum item (Pauschalposition). Without a quantity, its total is the unit price,
        except in an invoice.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def marked(self, /) -> str | None:
        """
        Markup items apply to the item.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def not_applicable(self, /) -> str | None:
        """
        The item is dropped.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def not_offered(self, /) -> str | None:
        """
        The bidder offers no price for the item.

        Texts in GAEB: `Yes`.
        """
    @property
    def price_breakdown_requested(self, /) -> str | None:
        """
        The bidder is asked for a breakdown of the unit price.

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def provisional(self, /) -> str | None:
        """
        Provisional item (Bedarfsposition).

        Texts in GAEB: `WithTotal`, `WithoutTotal`.
        """
    @property
    def provisional_awarded(self, /) -> str | None:
        """
        The provisional item is awarded.

        Texts in GAEB: `Yes`, `No`.
        """

@final
class LifeCycleStage:
    """
    The value of an indicator in one stage of the life cycle.
    """
    def __copy__(self, /) -> LifeCycleStage: ...
    def __deepcopy__(self, /, _memo: Any) -> LifeCycleStage: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, value: str | None = None) -> LifeCycleStage: ...
    def __replace__(self, /, *, key: str | None = ..., value: str | None = ...) -> LifeCycleStage:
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
class LotGroup:
    """
    A lot group (Losgruppe): lots that are awarded together.
    """
    def __copy__(self, /) -> LotGroup: ...
    def __deepcopy__(self, /, _memo: Any) -> LotGroup: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, lots: Sequence[str] = ..., totals: Totals = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> LotGroup: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., lots: Sequence[str] = ..., totals: Totals = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> LotGroup:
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
        Identifiers of the lots.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number.
        """
    @property
    def totals(self, /) -> Totals:
        """
        Totals.
        """

@final
class Maintenance:
    """
    Information about a maintenance award.
    """
    def __copy__(self, /) -> Maintenance: ...
    def __deepcopy__(self, /, _memo: Any) -> Maintenance: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, process: str | None = None, handover_date: str | None = None, handover_time: str | None = None, law: str | None = None, urgency: str | None = None) -> Maintenance: ...
    def __replace__(self, /, *, kind: str | None = ..., process: str | None = ..., handover_date: str | None = ..., handover_time: str | None = ..., law: str | None = ..., urgency: str | None = ...) -> Maintenance:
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

        Texts in GAEB: `Maint`, `Repair`, `Modern`, `Warr`, `Cancelorder`.
        """
    @property
    def law(self, /) -> str | None:
        """
        Who orders for whom.

        Texts in GAEB: `OwnForOwn`, `OwnForThi`, `ThiForThi`.
        """
    @property
    def process(self, /) -> str | None:
        """
        How the order is processed.

        Texts in GAEB: `StandCon`, `InsurClaim`, `FinApartInsp`, `InvoicToTen`, `ThirdPartyBill`.
        """
    @property
    def urgency(self, /) -> str | None:
        """
        Urgency.

        Texts in GAEB: `Imm`, `Rush`, `AsArr`.
        """

@final
class MarkedQuantity:
    """
    The quantity of an item that a markup applies to.
    """
    def __copy__(self, /) -> MarkedQuantity: ...
    def __deepcopy__(self, /, _memo: Any) -> MarkedQuantity: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, item: str | None = None, quantity: str | None = None) -> MarkedQuantity: ...
    def __replace__(self, /, *, item: str | None = ..., quantity: str | None = ...) -> MarkedQuantity:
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
        The part of its quantity. Without it, the markup applies to the whole quantity.
        """

@final
class MarkupItem:
    """
    A markup item (Zuschlagsposition): a markup in percent on other items.
    """
    def __copy__(self, /) -> MarkupItem: ...
    def __deepcopy__(self, /, _memo: Any) -> MarkupItem: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, index: str | None = None, alternative: Alternative | None = None, flags: ItemFlags = ..., change_order: ChangeOrderMark | None = None, text_source: TextSource | None = None, kind: str | None = None, marked_quantities: Sequence[MarkedQuantity] = ..., markup: str | None = None, discount_percent: str | None = None, description: Description | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., audit_notes: Sequence[AuditNote] = ..., alternative_bid_status: str | None = None) -> MarkupItem: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., index: str | None = ..., alternative: Alternative | None = ..., flags: ItemFlags = ..., change_order: ChangeOrderMark | None = ..., text_source: TextSource | None = ..., kind: str | None = ..., marked_quantities: Sequence[MarkedQuantity] = ..., markup: str | None = ..., discount_percent: str | None = ..., description: Description | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., audit_notes: Sequence[AuditNote] = ..., alternative_bid_status: str | None = ...) -> MarkupItem:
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

        Texts in GAEB: `Identical`, `Modified`, `New`, `N/A`.
        """
    @property
    def audit_notes(self, /) -> tuple[AuditNote, ...]:
        """
        Results of the audit of an invoice.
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
    def full_number(self, /) -> str | None:
        """
        Full ordinal number, such as `01.02.0010` or, with an index, `01.02.0010.A`. It
        joins the numbers of the categories above and the own one. `None` without an own
        number. Not in the XML.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def index(self, /) -> str | None:
        """
        Index of the ordinal number: one letter, digit or underscore.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Which items the markup applies to.

        Texts in GAEB: `AllInCat`, `IdentAsMark`, `ListInSubQty`.
        """
    @property
    def marked_quantities(self, /) -> tuple[MarkedQuantity, ...]:
        """
        The items the markup applies to.
        """
    @property
    def marked_total(self, /) -> Decimal | None:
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
        The part of the ordinal number for this item.
        """
    @property
    def text_source(self, /) -> TextSource | None:
        """
        The item or performance description the text refers to.
        """
    @property
    def total(self, /) -> Decimal | None:
        """
        Total after the discount.
        """

@final
class MasterAgreement:
    """
    A master agreement (Rahmenvertrag).
    """
    def __copy__(self, /) -> MasterAgreement: ...
    def __deepcopy__(self, /, _memo: Any) -> MasterAgreement: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, bidding_up_down: str | None = None, name: Text | None = None, number: str | None = None, description: Text | None = None, start: str | None = None, duration: str | None = None, end: str | None = None, date: str | None = None, version: str | None = None, total_value: str | None = None, minimum_value: str | None = None, minimum_markup: str | None = None, maximum_value: str | None = None, order_share: str | None = None, agreement_count: str | None = None, awarding_agency: Address | None = None, requester: Text | None = None) -> MasterAgreement: ...
    def __replace__(self, /, *, bidding_up_down: str | None = ..., name: Text | None = ..., number: str | None = ..., description: Text | None = ..., start: str | None = ..., duration: str | None = ..., end: str | None = ..., date: str | None = ..., version: str | None = ..., total_value: str | None = ..., minimum_value: str | None = ..., minimum_markup: str | None = ..., maximum_value: str | None = ..., order_share: str | None = ..., agreement_count: str | None = ..., awarding_agency: Address | None = ..., requester: Text | None = ...) -> MasterAgreement:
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
        Bidders offer a markup or markdown on given prices (Auf- und
        Abgebotsverfahren).

        Texts in GAEB: `Yes`, `No`.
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
    def maximum_value(self, /) -> str | None:
        """
        Maximum value of an order.
        """
    @property
    def minimum_markup(self, /) -> str | None:
        """
        Surcharge for very small orders (Kleinstauftragszuschlag), as an amount.
        """
    @property
    def minimum_value(self, /) -> str | None:
        """
        Minimum value of an order. Smaller orders are charged `minimum_markup`.
        """
    @property
    def name(self, /) -> Text | None:
        """
        Name of the work.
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
        The party for whom the work is done (Bedarfsträger).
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
    A place or party with its address, e.g. a construction site (Ausführungsort),
    a party for whom the work is done (Bedarfsträger) or a supplier.
    """
    def __copy__(self, /) -> NamedAddress: ...
    def __deepcopy__(self, /, _memo: Any) -> NamedAddress: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, address: Address | None = None, number: str | None = None, name: str | None = None, additional_texts: Sequence[AdditionalText] = ..., tax_number: str | None = None, registration_number: str | None = None) -> NamedAddress: ...
    def __replace__(self, /, *, address: Address | None = ..., number: str | None = ..., name: str | None = ..., additional_texts: Sequence[AdditionalText] = ..., tax_number: str | None = ..., registration_number: str | None = ...) -> NamedAddress:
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
    @property
    def registration_number(self, /) -> str | None:
        """
        Registration number of a supplier, e.g. for electrical waste (WEEE).
        """
    @property
    def tax_number(self, /) -> str | None:
        """
        Tax number (Steuernummer) of a supplier, or of a party of an invoice.
        """

@final
class Notice:
    """
    Something in a document that a person should look at.

    `Document.convert` and the methods of `WorkPackage` say with it what they changed, and
    `Document.notices` what is still to be done.
    """
    def __copy__(self, /) -> Notice: ...
    def __deepcopy__(self, /, _memo: Any) -> Notice: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    def __str__(self, /) -> str: ...
    @property
    def id(self, /) -> str | None:
        """
        The identifier of the item, category or other part that contains the field, if
        there is one around it.
        """
    @property
    def kind(self, /) -> Literal["left out", "replaced", "missing", "unanswered", "too long", "malformed", "not allowed", "deviating"]:
        """
        What it is about.

        - `left out`: the target does not allow the value
        - `replaced`: another value was put in its place
        - `missing`: the version and kind require the field
        - `unanswered`: the bidder has not answered yet: a price, a percentage, a
          requested quantity or a text complement. The file is valid without it.
        - `too long`: the text or number is longer than the version and kind allow
        - `malformed`: the value is not written as it has to be, e.g. a number with a comma,
          or a number is out of range
        - `not allowed`: the version and kind do not allow the value here, or it has to be
          unique
        - `deviating`: the file states something else than what the library has calculated,
          e.g. as the total of an item. Only the calculated value is written.
        """
    @property
    def path(self, /) -> str:
        """
        The path of the field, e.g. `project.catalogue_assignments[1]`. Indices start at
        0. For a change it is the path in the old document.
        """
    @property
    def replacement(self, /) -> str | None:
        """
        The value that a conversion put in place of the old one. A discount that became a
        percentage ends with ` %`.
        """
    @property
    def text(self, /) -> str:
        """
        The notice for a person, e.g. `longer than 20 characters`.
        """

@final
class Offer:
    """
    A document in a comparison of prices.
    """
    def __copy__(self, /) -> Offer: ...
    def __deepcopy__(self, /, _memo: Any) -> Offer: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def bidder(self, /) -> str | None:
        """
        Name of the bidder.
        """
    @property
    def kind(self, /) -> Literal["quantity determination", "cost catalogue", "cost determination", "calculation", "catalogue", "specification", "cost estimate", "tender", "bid", "alternative bid", "order", "time contract tender", "time contract bid", "time contract", "call order", "order confirmation", "invoice", "invoice supplement", "price inquiry", "quotation", "purchase order", "purchase order confirmation"]:
        """
        Its kind: a bid, an alternative bid or the cost estimate.
        """
    @property
    def total_gross(self, /) -> Decimal | None:
        """
        Gross total.
        """
    @property
    def total_net(self, /) -> Decimal | None:
        """
        Net total. Items without a price are missing in it.
        """

@final
class OfferedPrice:
    """
    The price of an item in one document.
    """
    def __copy__(self, /) -> OfferedPrice: ...
    def __deepcopy__(self, /, _memo: Any) -> OfferedPrice: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def markup(self, /) -> str | None:
        """
        Markup in percent: of a markup item, or in a time contract on the price of the client.
        """
    @property
    def total(self, /) -> Decimal | None:
        """
        Total price, after a discount. `None` if the item does not count, such as an
        alternative.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit price, before a discount.
        """

@final
class Order:
    """
    A transaction between a trade business and a wholesaler: a price inquiry, a
    quotation, a purchase order or its confirmation. The kind of the document says which one.
    """
    def __copy__(self, /) -> Order: ...
    def __deepcopy__(self, /, _memo: Any) -> Order: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, inquiry_kind: str | None = None, call_off: str | None = None, repeated_order_number: str | None = None, inquiry_number: str | None = None, quotation_number: str | None = None, order_number: str | None = None, confirmation_number: str | None = None, opening_date: str | None = None, delivery_kind: str | None = None, delivery: DueDate | None = None, fixed_price_date: str | None = None, shipment: str | None = None, currency: Currency | None = None, additional_text: AdditionalText | None = None, quotation_due: DueDate | None = None, customer_breakdown: Sequence[Breakdown] = ..., supplier_breakdown: Sequence[Breakdown] = ..., price_modifications: Sequence[PriceModification] = ..., vat_percent: str | None = None, cash_discounts: Sequence[CashDiscount] = ..., raw_material_prices: Sequence[RawMaterialPrice] = ..., special_payment_period: str | None = None, catalogues: Sequence[Catalogue] = ..., customer_reference: str | None = None, supplier_reference: str | None = None, delivery_note_number: str | None = None, delivery_note_date: str | None = None, total_weight: Weight | None = None, actual_delivery_date: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., supplier: NamedAddress | None = None, customer: NamedAddress | None = None, delivery_place: NamedAddress | None = None, planner: NamedAddress | None = None, invoice_recipient: NamedAddress | None = None, invoice: Invoice | None = None, items: Sequence[OrderItem] = ...) -> Order: ...
    def __replace__(self, /, *, inquiry_kind: str | None = ..., call_off: str | None = ..., repeated_order_number: str | None = ..., inquiry_number: str | None = ..., quotation_number: str | None = ..., order_number: str | None = ..., confirmation_number: str | None = ..., opening_date: str | None = ..., delivery_kind: str | None = ..., delivery: DueDate | None = ..., fixed_price_date: str | None = ..., shipment: str | None = ..., currency: Currency | None = ..., additional_text: AdditionalText | None = ..., quotation_due: DueDate | None = ..., customer_breakdown: Sequence[Breakdown] = ..., supplier_breakdown: Sequence[Breakdown] = ..., price_modifications: Sequence[PriceModification] = ..., vat_percent: str | None = ..., cash_discounts: Sequence[CashDiscount] = ..., raw_material_prices: Sequence[RawMaterialPrice] = ..., special_payment_period: str | None = ..., catalogues: Sequence[Catalogue] = ..., customer_reference: str | None = ..., supplier_reference: str | None = ..., delivery_note_number: str | None = ..., delivery_note_date: str | None = ..., total_weight: Weight | None = ..., actual_delivery_date: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., supplier: NamedAddress | None = ..., customer: NamedAddress | None = ..., delivery_place: NamedAddress | None = ..., planner: NamedAddress | None = ..., invoice_recipient: NamedAddress | None = ..., invoice: Invoice | None = ..., items: Sequence[OrderItem] = ...) -> Order:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def actual_delivery_date(self, /) -> str | None:
        """
        Actual date of the delivery.
        """
    @property
    def additional_text(self, /) -> AdditionalText | None:
        """
        Additional text.
        """
    @property
    def call_off(self, /) -> str | None:
        """
        Whether goods can be called off, or how this order does it.

        Texts in GAEB: `V`, `CO`, `COfromCO`, `COfromOffer`, `CreateCOfromOffer`.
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
    def catalogues(self, /) -> tuple[Catalogue, ...]:
        """
        Catalogues the assignments refer to.
        """
    @property
    def confirmation_number(self, /) -> str | None:
        """
        Number of the order confirmation (Auftragsbestätigungsnummer).
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
        """
    @property
    def customer(self, /) -> NamedAddress | None:
        """
        The customer (Kunde), a trade business.
        """
    @property
    def customer_breakdown(self, /) -> tuple[Breakdown, ...]:
        """
        Structure of the customer's ordinal numbers.
        """
    @property
    def customer_reference(self, /) -> str | None:
        """
        Number of the project or commission of the customer.
        """
    @property
    def delivery(self, /) -> DueDate | None:
        """
        When to deliver.
        """
    @property
    def delivery_kind(self, /) -> str | None:
        """
        Kind of the delivery.

        Texts in GAEB: `fixed`, `delivery`, `collection`, `way`.
        """
    @property
    def delivery_note_date(self, /) -> str | None:
        """
        Date of the delivery note.
        """
    @property
    def delivery_note_number(self, /) -> str | None:
        """
        Number of the delivery note (Lieferschein).
        """
    @property
    def delivery_place(self, /) -> NamedAddress | None:
        """
        The place of delivery (Lieferort).
        """
    @property
    def fixed_price_date(self, /) -> str | None:
        """
        Until when the prices of the quotation are fixed (Preisbindungsdatum).
        """
    @property
    def inquiry_kind(self, /) -> str | None:
        """
        Why the customer inquires.

        Texts in GAEB: `project-inquires`, `immediate needs`, `exhibition`.
        """
    @property
    def inquiry_number(self, /) -> str | None:
        """
        Number of the price inquiry (Anfragenummer).
        """
    @property
    def invoice(self, /) -> Invoice | None:
        """
        The invoice of the supplier.
        """
    @property
    def invoice_recipient(self, /) -> NamedAddress | None:
        """
        Who receives the invoice.
        """
    @property
    def items(self, /) -> tuple[OrderItem, ...]:
        """
        The articles.
        """
    @property
    def opening_date(self, /) -> str | None:
        """
        Date when the bids of the tender are opened (Submissionstermin).
        """
    @property
    def order_number(self, /) -> str | None:
        """
        Number of the purchase order (Bestellnummer).
        """
    @property
    def planner(self, /) -> NamedAddress | None:
        """
        The planner (Planer).
        """
    @property
    def price_modifications(self, /) -> tuple[PriceModification, ...]:
        """
        Discounts and surcharges on the whole order.
        """
    @property
    def quotation_due(self, /) -> DueDate | None:
        """
        When to answer a price inquiry, or until when the prices of a quotation
        are fixed.
        """
    @property
    def quotation_number(self, /) -> str | None:
        """
        Number of the quotation (Angebotsnummer).
        """
    @property
    def raw_material_prices(self, /) -> tuple[RawMaterialPrice, ...]:
        """
        Prices of raw materials (DEL-Notierungen).
        """
    @property
    def repeated_order_number(self, /) -> str | None:
        """
        Number of the order that this one repeats (Nachbestellung).
        """
    @property
    def shipment(self, /) -> str | None:
        """
        Mode of shipment (Versandart): delivery, collection or drop shipment.
        """
    @property
    def special_payment_period(self, /) -> str | None:
        """
        Special period of payment (Sonderzahlungsziel).
        """
    @property
    def supplier(self, /) -> NamedAddress | None:
        """
        The supplier (Lieferant), a wholesaler or manufacturer.
        """
    @property
    def supplier_breakdown(self, /) -> tuple[Breakdown, ...]:
        """
        Structure of the supplier's ordinal numbers.
        """
    @property
    def supplier_reference(self, /) -> str | None:
        """
        Number of the transaction at the supplier (Vorgangsnummer).
        """
    @property
    def total_weight(self, /) -> Weight | None:
        """
        Weight of all items.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent.
        """

@final
class OrderItem:
    """
    An article of an order.
    """
    def __copy__(self, /) -> OrderItem: ...
    def __deepcopy__(self, /, _memo: Any) -> OrderItem: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, kind: str | None = None, role: str | None = None, repeated_item: str | None = None, references: Sequence[OrderItemReference] = ..., delivery_status: str | None = None, service: str | None = None, gtin: str | None = None, article_number_issuer: str | None = None, article_number: str | None = None, other_article_number_issuer: str | None = None, other_article_number: str | None = None, customer_article_number: str | None = None, catalogue_article_number: str | None = None, catalogue_number: str | None = None, quantity: str | None = None, unit: str | None = None, unit_code: str | None = None, in_stock: str | None = None, description: Description | None = None, bidder_comments: Sequence[Text] = ..., list_price: str | None = None, net_price: str | None = None, price_basis: str | None = None, price_unit: str | None = None, delivery_addresses: Sequence[Address] = ..., shipment: str | None = None, delivery_kind: str | None = None, delivery: DueDate | None = None, price_modifications: Sequence[PriceModification] = ..., price_source: str | None = None, vat_percent: str | None = None, actual_delivery_date: str | None = None, user_values: Sequence[UserValue] = ..., dimensions: Dimensions | None = None, weight: Weight | None = None, needs_clarification: str | None = None, order_item_number: str | None = None, country_of_origin: str | None = None, cash_discount_allowed: str | None = None, raw_materials: Sequence[RawMaterialShare] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> OrderItem: ...
    def __replace__(self, /, *, id: str | None = ..., kind: str | None = ..., role: str | None = ..., repeated_item: str | None = ..., references: Sequence[OrderItemReference] = ..., delivery_status: str | None = ..., service: str | None = ..., gtin: str | None = ..., article_number_issuer: str | None = ..., article_number: str | None = ..., other_article_number_issuer: str | None = ..., other_article_number: str | None = ..., customer_article_number: str | None = ..., catalogue_article_number: str | None = ..., catalogue_number: str | None = ..., quantity: str | None = ..., unit: str | None = ..., unit_code: str | None = ..., in_stock: str | None = ..., description: Description | None = ..., bidder_comments: Sequence[Text] = ..., list_price: str | None = ..., net_price: str | None = ..., price_basis: str | None = ..., price_unit: str | None = ..., delivery_addresses: Sequence[Address] = ..., shipment: str | None = ..., delivery_kind: str | None = ..., delivery: DueDate | None = ..., price_modifications: Sequence[PriceModification] = ..., price_source: str | None = ..., vat_percent: str | None = ..., actual_delivery_date: str | None = ..., user_values: Sequence[UserValue] = ..., dimensions: Dimensions | None = ..., weight: Weight | None = ..., needs_clarification: str | None = ..., order_item_number: str | None = ..., country_of_origin: str | None = ..., cash_discount_allowed: str | None = ..., raw_materials: Sequence[RawMaterialShare] = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> OrderItem:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def actual_delivery_date(self, /) -> str | None:
        """
        Actual date of the delivery.
        """
    @property
    def article_number(self, /) -> str | None:
        """
        Article number of the supplier.
        """
    @property
    def article_number_issuer(self, /) -> str | None:
        """
        Who assigned the article number, e.g. as ILN, if not the supplier.
        """
    @property
    def bidder_comments(self, /) -> tuple[Text, ...]:
        """
        Comments of the bidder.
        """
    @property
    def cash_discount_allowed(self, /) -> str | None:
        """
        Cash discounts apply to the item (skontofähig).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def catalogue_article_number(self, /) -> str | None:
        """
        Article number in a catalogue.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def catalogue_number(self, /) -> str | None:
        """
        Number of the catalogue.
        """
    @property
    def country_of_origin(self, /) -> str | None:
        """
        Country of origin.
        """
    @property
    def customer_article_number(self, /) -> str | None:
        """
        Article number of the customer.
        """
    @property
    def delivery(self, /) -> DueDate | None:
        """
        When to deliver.
        """
    @property
    def delivery_addresses(self, /) -> tuple[Address, ...]:
        """
        Places of delivery, if they differ from that of the order.
        """
    @property
    def delivery_kind(self, /) -> str | None:
        """
        `fixed` if the date of the delivery is fixed (Fixtermin).

        Texts in GAEB: `fixed`.
        """
    @property
    def delivery_status(self, /) -> str | None:
        """
        Whether and how the item is delivered; not in a price inquiry.

        Texts in GAEB: `no supply`, `addition`, `change`, `alternate`, `delivered partly, more follows`, `delivered partly, more not applicable`.
        """
    @property
    def description(self, /) -> Description | None:
        """
        Texts.
        """
    @property
    def dimensions(self, /) -> Dimensions | None:
        """
        Dimensions.
        """
    @property
    def gtin(self, /) -> str | None:
        """
        Global trade item number (EAN, GTIN).
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file. It is usually the same in the price inquiry
        and the documents that follow from it.
        """
    @property
    def in_stock(self, /) -> str | None:
        """
        The supplier has the article in stock (Lagerware).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Whether the item is an alternative or provisional.

        Texts in GAEB: `normal`, `alternate`, `provis`.
        """
    @property
    def list_price(self, /) -> str | None:
        """
        List price (Bruttopreis).
        """
    @property
    def needs_clarification(self, /) -> str | None:
        """
        Technical questions are still open (vorbehaltlich der technischen Klärung).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def net_price(self, /) -> str | None:
        """
        Net price, which the customer pays (Einkaufspreis).
        """
    @property
    def order_item_number(self, /) -> str | None:
        """
        Number of the item in the purchase order.
        """
    @property
    def other_article_number(self, /) -> str | None:
        """
        Another article number, e.g. of the manufacturer (Werksnummer).
        """
    @property
    def other_article_number_issuer(self, /) -> str | None:
        """
        Who assigned the other article number, e.g. as ILN.
        """
    @property
    def price_basis(self, /) -> str | None:
        """
        The number of units that the prices are for (Preisbasis), e.g. 100.
        """
    @property
    def price_modifications(self, /) -> tuple[PriceModification, ...]:
        """
        Discounts and surcharges.
        """
    @property
    def price_source(self, /) -> str | None:
        """
        How the net price was found, e.g. `1` for the list price less the discounts.

        Texts in GAEB: `1`, `2`, `3`.
        """
    @property
    def price_unit(self, /) -> str | None:
        """
        Unit of the price basis, if it is not that of the quantity.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity.
        """
    @property
    def raw_materials(self, /) -> tuple[RawMaterialShare, ...]:
        """
        The raw materials in the article.
        """
    @property
    def references(self, /) -> tuple[OrderItemReference, ...]:
        """
        The items in the bills of quantities of customer and supplier.
        """
    @property
    def repeated_item(self, /) -> str | None:
        """
        Identifier of the item that this one repeats (Nachbestellung).
        """
    @property
    def role(self, /) -> str | None:
        """
        The item is part of a set, or a lump sum.

        Texts in GAEB: `jumbo-main`, `jumbo-sub`, `articel-main`, `lump`.
        """
    @property
    def service(self, /) -> str | None:
        """
        The item is a service (Dienstleistung).

        Texts in GAEB: `Yes`, `No`.
        """
    @property
    def shipment(self, /) -> str | None:
        """
        Mode of shipment (Versandart): delivery, collection or drop shipment.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `m`.
        """
    @property
    def unit_code(self, /) -> str | None:
        """
        ISO code of the unit.
        """
    @property
    def user_values(self, /) -> tuple[UserValue, ...]:
        """
        Further values.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent.
        """
    @property
    def weight(self, /) -> Weight | None:
        """
        Weight.
        """

@final
class OrderItemReference:
    """
    The ordinal numbers of an article in the bills of quantities of customer and
    supplier. The other side must not change them.
    """
    def __copy__(self, /) -> OrderItemReference: ...
    def __deepcopy__(self, /, _memo: Any) -> OrderItemReference: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, customer_number: str | None = None, customer_sub_number: str | None = None, customer_assignments: Sequence[CatalogueAssignment] = ..., supplier_number: str | None = None, supplier_sub_number: str | None = None, supplier_assignments: Sequence[CatalogueAssignment] = ...) -> OrderItemReference: ...
    def __replace__(self, /, *, customer_number: str | None = ..., customer_sub_number: str | None = ..., customer_assignments: Sequence[CatalogueAssignment] = ..., supplier_number: str | None = ..., supplier_sub_number: str | None = ..., supplier_assignments: Sequence[CatalogueAssignment] = ...) -> OrderItemReference:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def customer_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to the customer's catalogues.
        """
    @property
    def customer_number(self, /) -> str | None:
        """
        Ordinal number of the customer.
        """
    @property
    def customer_sub_number(self, /) -> str | None:
        """
        Number of the customer's sub-item.
        """
    @property
    def supplier_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to the supplier's catalogues.
        """
    @property
    def supplier_number(self, /) -> str | None:
        """
        Ordinal number of the supplier.
        """
    @property
    def supplier_sub_number(self, /) -> str | None:
        """
        Number of the supplier's sub-item.
        """

@final
class Payment:
    """
    A payment that was made (geleistete Zahlung).
    """
    def __copy__(self, /) -> Payment: ...
    def __deepcopy__(self, /, _memo: Any) -> Payment: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, vat_amount: str | None = None, cash_discount: str | None = None, cash_discount_vat: str | None = None, total_net: str | None = None, date: str | None = None, invoice_kind: str | None = None, invoice_number: str | None = None, number: str | None = None, note: str | None = None) -> Payment: ...
    def __replace__(self, /, *, vat_amount: str | None = ..., cash_discount: str | None = ..., cash_discount_vat: str | None = ..., total_net: str | None = ..., date: str | None = ..., invoice_kind: str | None = ..., invoice_number: str | None = ..., number: str | None = ..., note: str | None = ...) -> Payment:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def cash_discount(self, /) -> str | None:
        """
        Deducted cash discount (Skonto).
        """
    @property
    def cash_discount_vat(self, /) -> str | None:
        """
        VAT of the cash discount.
        """
    @property
    def date(self, /) -> str | None:
        """
        Date.
        """
    @property
    def invoice_kind(self, /) -> str | None:
        """
        Kind of the paid invoice.

        Texts in GAEB: `deduction`, `final account`, `part final account`, `advance payment`, `single invoice`, `pro forma invoice`, `reviewed invoice`.
        """
    @property
    def invoice_number(self, /) -> str | None:
        """
        Number of the paid invoice.
        """
    @property
    def note(self, /) -> str | None:
        """
        Note.
        """
    @property
    def number(self, /) -> str | None:
        """
        Number of the payment.
        """
    @property
    def total_net(self, /) -> str | None:
        """
        Net total.
        """
    @property
    def vat_amount(self, /) -> str | None:
        """
        VAT.
        """

@final
class PerformanceDescription:
    """
    A performance description (Ausführungsbeschreibung) that items refer
    to.
    """
    def __copy__(self, /) -> PerformanceDescription: ...
    def __deepcopy__(self, /, _memo: Any) -> PerformanceDescription: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, number: str | None = None, title: str | None = None, descriptions: Sequence[Description] = ..., change_order: ChangeOrderMark | None = None, alternative_bid_status: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> PerformanceDescription: ...
    def __replace__(self, /, *, id: str | None = ..., number: str | None = ..., title: str | None = ..., descriptions: Sequence[Description] = ..., change_order: ChangeOrderMark | None = ..., alternative_bid_status: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> PerformanceDescription:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.

        Texts in GAEB: `Identical`, `Modified`, `New`, `N/A`.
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
    def number(self, /) -> str | None:
        """
        Number.
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """

@final
class Price:
    """
    The unit price of an item, a sub-description or a cost element.
    """
    def __copy__(self, /) -> Price: ...
    def __deepcopy__(self, /, _memo: Any) -> Price: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, unit: str | None = None, above_110: str | None = None, components: Sequence[str | None] = ..., discount_percent: str | None = None) -> Price: ...
    def __replace__(self, /, *, unit: str | None = ..., above_110: str | None = ..., components: Sequence[str | None] = ..., discount_percent: str | None = ...) -> Price:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def above_110(self, /) -> str | None:
        """
        Unit price for quantities above 110 % of the tendered quantity.
        """
    @property
    def components(self, /) -> tuple[str | None, ...]:
        """
        Components of the unit price. Their names are in the bill.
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

@disjoint_base
class PriceChange:
    """
    How a price changes.
    """
    def __copy__(self, /) -> PriceChange: ...
    def __deepcopy__(self, /, _memo: Any) -> PriceChange: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class DiscountAmount(PriceChange):
        """
        Discount as an amount.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> PriceChange.DiscountAmount: ...
        @property
        def value(self, /) -> str: ...
    @final
    class DiscountPercent(PriceChange):
        """
        Discount in percent.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> PriceChange.DiscountPercent: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Factor(PriceChange):
        """
        Factor (Multiplikator).
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> PriceChange.Factor: ...
        @property
        def value(self, /) -> str: ...
    @final
    class MarkupAmount(PriceChange):
        """
        Surcharge as an amount.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> PriceChange.MarkupAmount: ...
        @property
        def value(self, /) -> str: ...
    @final
    class MarkupPercent(PriceChange):
        """
        Surcharge in percent.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> PriceChange.MarkupPercent: ...
        @property
        def value(self, /) -> str: ...

@final
class PriceComparison:
    """
    The prices of several documents for the same work, side by side (Preisspiegel).
    """
    def __copy__(self, /) -> PriceComparison: ...
    def __deepcopy__(self, /, _memo: Any) -> PriceComparison: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def items(self, /) -> tuple[ComparedItem, ...]:
        """
        The items and markup items of all documents. Those of the tender come first.
        """
    @property
    def offers(self, /) -> tuple[Offer, ...]:
        """
        The compared documents: the cost estimate, if there is one, and then the bids.
        """

@final
class PriceModification:
    """
    A discount (Nachlass) or surcharge (Zuschlag) on an item or a whole order.
    """
    def __copy__(self, /) -> PriceModification: ...
    def __deepcopy__(self, /, _memo: Any) -> PriceModification: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, quantity: str | None = None, threshold: str | None = None, name: str | None = None, raw_material_price: str | None = None, change: PriceChange | None = None) -> PriceModification: ...
    def __replace__(self, /, *, kind: str | None = ..., quantity: str | None = ..., threshold: str | None = ..., name: str | None = ..., raw_material_price: str | None = ..., change: PriceChange | None = ...) -> PriceModification:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def change(self, /) -> PriceChange | None:
        """
        The change of the price.
        """
    @property
    def kind(self, /) -> str | None:
        """
        `info` if it is only for information.

        Texts in GAEB: `info`.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        The part of the quantity it applies to.
        """
    @property
    def raw_material_price(self, /) -> str | None:
        """
        Identifier of the raw material price it depends on; not in 3.1.
        """
    @property
    def threshold(self, /) -> str | None:
        """
        The quantity from which on it applies.
        """

@final
class PriceRange:
    """
    The range of the unit price or of its wage part in a catalogue.
    """
    def __copy__(self, /) -> PriceRange: ...
    def __deepcopy__(self, /, _memo: Any) -> PriceRange: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, lowest: str | None = None, average: str | None = None, highest: str | None = None) -> PriceRange: ...
    def __replace__(self, /, *, lowest: str | None = ..., average: str | None = ..., highest: str | None = ...) -> PriceRange:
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
    def highest(self, /) -> str | None:
        """
        Highest price.
        """
    @property
    def lowest(self, /) -> str | None:
        """
        Lowest price.
        """

@final
class Product:
    """
    An offered product.
    """
    def __copy__(self, /) -> Product: ...
    def __deepcopy__(self, /, _memo: Any) -> Product: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, manufacturer: Address | None = None, additional_texts: Sequence[AdditionalText] = ..., articles: Sequence[Article] = ...) -> Product: ...
    def __replace__(self, /, *, manufacturer: Address | None = ..., additional_texts: Sequence[AdditionalText] = ..., articles: Sequence[Article] = ...) -> Product:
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
    def __copy__(self, /) -> Project: ...
    def __deepcopy__(self, /, _memo: Any) -> Project: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, id: str | None = None, title: str | None = None, description: Text | None = None, currency: Currency | None = None, bid_comments_allowed: str | None = None, alternative_bids_allowed: str | None = None, communication: Sequence[Communication] = ..., additional_texts: Sequence[AdditionalText] = ..., unit_price_decimals: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Project: ...
    def __replace__(self, /, *, name: str | None = ..., id: str | None = ..., title: str | None = ..., description: Text | None = ..., currency: Currency | None = ..., bid_comments_allowed: str | None = ..., alternative_bids_allowed: str | None = ..., communication: Sequence[Communication] = ..., additional_texts: Sequence[AdditionalText] = ..., unit_price_decimals: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Project:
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

        Texts in GAEB: `Yes`.
        """
    @property
    def bid_comments_allowed(self, /) -> str | None:
        """
        Bidders may comment.

        Texts in GAEB: `Yes`, `No`.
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
        Number of decimals of the unit prices, 2 or 3.
        """

@final
class ProjectItemReference:
    """
    A reference to an item of a bill of quantities in another file.
    """
    def __copy__(self, /) -> ProjectItemReference: ...
    def __deepcopy__(self, /, _memo: Any) -> ProjectItemReference: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, bill: str | None = None, number: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> ProjectItemReference: ...
    def __replace__(self, /, *, bill: str | None = ..., number: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> ProjectItemReference:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def bill(self, /) -> str | None:
        """
        Name of the bill of quantities.
        """
    @property
    def catalogue_assignments(self, /) -> tuple[CatalogueAssignment, ...]:
        """
        Assignments to catalogues.
        """
    @property
    def number(self, /) -> str | None:
        """
        The ordinal number of the item.
        """

@final
class Property:
    """
    A property of a section or an element, e.g. an area.
    """
    def __copy__(self, /) -> Property: ...
    def __deepcopy__(self, /, _memo: Any) -> Property: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, name: str | None = None, title: Text | None = None, formula: str | None = None, value: str | None = None, unit: str | None = None, source: str | None = None, cad_id: str | None = None) -> Property: ...
    def __replace__(self, /, *, id: str | None = ..., name: str | None = ..., title: Text | None = ..., formula: str | None = ..., value: str | None = ..., unit: str | None = ..., source: str | None = ..., cad_id: str | None = ...) -> Property:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def cad_id(self, /) -> str | None:
        """
        Identifier of the object in a CAD model, a GUID.
        """
    @property
    def formula(self, /) -> str | None:
        """
        How the value is calculated (Mengenansatz), e.g. `2.5*(3+4)`.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """
    @property
    def name(self, /) -> str | None:
        """
        Name.
        """
    @property
    def source(self, /) -> str | None:
        """
        Where the value comes from.

        Texts in GAEB: `manual value`, `cad value`.
        """
    @property
    def title(self, /) -> Text | None:
        """
        Title.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `m2`.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value, calculated from the formula. A value set here is kept only if there
        is no formula that can be calculated.
        """

@final
class QuantityDetermination:
    """
    The quantity determination of an item.
    """
    def __copy__(self, /) -> QuantityDetermination: ...
    def __deepcopy__(self, /, _memo: Any) -> QuantityDetermination: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, quantity: str | None = None, lines: Sequence[QuantityDeterminationLine] = ...) -> QuantityDetermination: ...
    def __replace__(self, /, *, quantity: str | None = ..., lines: Sequence[QuantityDeterminationLine] = ...) -> QuantityDetermination:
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
        Quantity with three decimals, calculated from the lines. It is `None` if
        they do not follow the rules. A value set here is kept only if no line
        contains a calculation.
        """

@final
class QuantityDeterminationInfo:
    """
    Information about the quantity determination (Mengenermittlung).
    """
    def __copy__(self, /) -> QuantityDeterminationInfo: ...
    def __deepcopy__(self, /, _memo: Any) -> QuantityDeterminationInfo: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, method: str | None = None, order: str | None = None, project: str | None = None, service_start: str | None = None, service_end: str | None = None, creator: Address | None = None, checker: Address | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantityDeterminationInfo: ...
    def __replace__(self, /, *, id: str | None = ..., method: str | None = ..., order: str | None = ..., project: str | None = ..., service_start: str | None = ..., service_end: str | None = ..., creator: Address | None = ..., checker: Address | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantityDeterminationInfo:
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
    def id(self, /) -> str | None:
        """
        Identifier.
        """
    @property
    def method(self, /) -> str | None:
        """
        Method of the quantity determination.

        Texts in GAEB: `REB23003-1979`, `REB23003-2009`.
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
    def service_end(self, /) -> str | None:
        """
        Last day of the work.
        """
    @property
    def service_start(self, /) -> str | None:
        """
        First day of the work.
        """

@final
class QuantityDeterminationLine:
    """
    A line of a quantity determination.
    """
    def __copy__(self, /) -> QuantityDeterminationLine: ...
    def __deepcopy__(self, /, _memo: Any) -> QuantityDeterminationLine: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, takeoff: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantityDeterminationLine: ...
    def __replace__(self, /, *, takeoff: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantityDeterminationLine:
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
    def __copy__(self, /) -> QuantitySplit: ...
    def __deepcopy__(self, /, _memo: Any) -> QuantitySplit: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, percent: str | None = None, quantity: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantitySplit: ...
    def __replace__(self, /, *, percent: str | None = ..., quantity: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> QuantitySplit:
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
class RawMaterialPrice:
    """
    The daily price of a raw material (DEL-Notierung), e.g. of copper.
    """
    def __copy__(self, /) -> RawMaterialPrice: ...
    def __deepcopy__(self, /, _memo: Any) -> RawMaterialPrice: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, lowest: str | None = None, highest: str | None = None, currency: Currency | None = None, conversion_factor: str | None = None, weight: Weight | None = None, shares: Sequence[RawMaterialShare] = ...) -> RawMaterialPrice: ...
    def __replace__(self, /, *, id: str | None = ..., lowest: str | None = ..., highest: str | None = ..., currency: Currency | None = ..., conversion_factor: str | None = ..., weight: Weight | None = ..., shares: Sequence[RawMaterialShare] = ...) -> RawMaterialPrice:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def conversion_factor(self, /) -> str | None:
        """
        Conversion factor.
        """
    @property
    def currency(self, /) -> Currency | None:
        """
        Currency.
        """
    @property
    def highest(self, /) -> str | None:
        """
        Highest price of a range.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier within the file, which also names the material, e.g. `CU150`.
        """
    @property
    def lowest(self, /) -> str | None:
        """
        Price, or the lowest one of a range.
        """
    @property
    def shares(self, /) -> tuple[RawMaterialShare, ...]:
        """
        Weights of the material (Gewichtsanteile).
        """
    @property
    def weight(self, /) -> Weight | None:
        """
        The weight that the price is for.
        """

@final
class RawMaterialShare:
    """
    The weight of a raw material in a quantity of an article (Rohstoffanteil), e.g.
    144 kg of copper in 1000 m of cable.
    """
    def __copy__(self, /) -> RawMaterialShare: ...
    def __deepcopy__(self, /, _memo: Any) -> RawMaterialShare: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, material: str | None = None, weight: Weight | None = None, quantity: str | None = None, unit: str | None = None, base_price: str | None = None, current_price: str | None = None) -> RawMaterialShare: ...
    def __replace__(self, /, *, material: str | None = ..., weight: Weight | None = ..., quantity: str | None = ..., unit: str | None = ..., base_price: str | None = ..., current_price: str | None = ...) -> RawMaterialShare:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def base_price(self, /) -> str | None:
        """
        Base price of the material (Basis-DEL-Notierung).
        """
    @property
    def current_price(self, /) -> str | None:
        """
        Current price of the material (aktuelle DEL-Notierung).
        """
    @property
    def material(self, /) -> str | None:
        """
        The metal, e.g. `CU` for copper.

        Texts in GAEB: `AL`, `PB`, `CR`, `AU`, `CD`, `CU`, `MG`, `NI`, `PL`, `AG`, `W`, `ZN`, `SN`, `CUZN`.
        """
    @property
    def quantity(self, /) -> str | None:
        """
        Quantity of the article.
        """
    @property
    def unit(self, /) -> str | None:
        """
        Unit of the quantity.
        """
    @property
    def weight(self, /) -> Weight | None:
        """
        The weight.
        """

@disjoint_base
class Reference:
    """
    What a reference of a cost element refers to.
    """
    def __copy__(self, /) -> Reference: ...
    def __deepcopy__(self, /, _memo: Any) -> Reference: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Category(Reference):
        """
        An element without quantity and costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostReference) -> Reference.Category: ...
        @property
        def value(self, /) -> CostReference: ...
    @final
    class ConsortiumMember(Reference):
        """
        A member of the consortium: its identifier.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> Reference.ConsortiumMember: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Dimension(Reference):
        """
        An element with a quantity but without costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostReference) -> Reference.Dimension: ...
        @property
        def value(self, /) -> CostReference: ...
    @final
    class Element(Reference):
        """
        An element with costs.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostReference) -> Reference.Element: ...
        @property
        def value(self, /) -> CostReference: ...
    @final
    class Item(Reference):
        """
        An item of a bill of quantities.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostReference) -> Reference.Item: ...
        @property
        def value(self, /) -> CostReference: ...
    @final
    class ItemCategory(Reference):
        """
        A category of a bill of quantities, e.g. a trade for budgeting.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: CostReference) -> Reference.ItemCategory: ...
        @property
        def value(self, /) -> CostReference: ...
    @final
    class ProjectItem(Reference):
        """
        An item of a bill of quantities in another file.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: ProjectItemReference) -> Reference.ProjectItem: ...
        @property
        def value(self, /) -> ProjectItemReference: ...

@final
class ReferenceGroup:
    """
    References that belong together.
    """
    def __copy__(self, /) -> ReferenceGroup: ...
    def __deepcopy__(self, /, _memo: Any) -> ReferenceGroup: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, title: str | None = None, references: Sequence[Reference] = ...) -> ReferenceGroup: ...
    def __replace__(self, /, *, title: str | None = ..., references: Sequence[Reference] = ...) -> ReferenceGroup:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def references(self, /) -> tuple[Reference, ...]:
        """
        The references.
        """
    @property
    def title(self, /) -> str | None:
        """
        Title.
        """

@final
class Remark:
    """
    A remark (Hinweistext): text without quantity and price.
    """
    def __copy__(self, /) -> Remark: ...
    def __deepcopy__(self, /, _memo: Any) -> Remark: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, id: str | None = None, description: Description | None = None, change_order: ChangeOrderMark | None = None, alternative_bid_status: str | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Remark: ...
    def __replace__(self, /, *, id: str | None = ..., description: Description | None = ..., change_order: ChangeOrderMark | None = ..., alternative_bid_status: str | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> Remark:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def alternative_bid_status(self, /) -> str | None:
        """
        Status in an alternative bid.

        Texts in GAEB: `Identical`, `Modified`, `New`, `N/A`.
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
    def id(self, /) -> str | None:
        """
        Identifier within the file.
        """

@final
class Site:
    """
    A construction site and the place to notify about it.
    """
    def __copy__(self, /) -> Site: ...
    def __deepcopy__(self, /, _memo: Any) -> Site: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, construction: NamedAddress = ..., notification: NamedAddress | None = None) -> Site: ...
    def __replace__(self, /, *, construction: NamedAddress = ..., notification: NamedAddress | None = ...) -> Site:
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
    def __copy__(self, /) -> Span: ...
    def __deepcopy__(self, /, _memo: Any) -> Span: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, text: str, class_: str | None = None, style: str | None = None) -> Span: ...
    def __replace__(self, /, *, text: str = ..., class_: str | None = ..., style: str | None = ...) -> Span:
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
        The text, including its white space.
        """

@final
class StlbBau:
    """
    Key of a text of the standard text library STLB-Bau.
    """
    def __copy__(self, /) -> StlbBau: ...
    def __deepcopy__(self, /, _memo: Any) -> StlbBau: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, catalogue: str | None = None, version: str | None = None, work_category: str | None = None, group: str | None = None, cost_group: str | None = None, characteristics: Sequence[StlbCharacteristic] = ...) -> StlbBau: ...
    def __replace__(self, /, *, catalogue: str | None = ..., version: str | None = ..., work_category: str | None = ..., group: str | None = ..., cost_group: str | None = ..., characteristics: Sequence[StlbCharacteristic] = ...) -> StlbBau:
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
    def __copy__(self, /) -> StlbCharacteristic: ...
    def __deepcopy__(self, /, _memo: Any) -> StlbCharacteristic: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, characteristic: str | None = None, index: str | None = None, value: str | None = None, in_outline: str | None = None) -> StlbCharacteristic: ...
    def __replace__(self, /, *, characteristic: str | None = ..., index: str | None = ..., value: str | None = ..., in_outline: str | None = ...) -> StlbCharacteristic:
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

        Texts in GAEB: `Yes`.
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
    def __copy__(self, /) -> SubDescription: ...
    def __deepcopy__(self, /, _memo: Any) -> SubDescription: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, number: str | None = None, description: Description | None = None, quantity_requested: str | None = None, quantity_to_be_determined: str | None = None, quantity: str | None = None, unit: str | None = None, unit_price_requested: str | None = None, price_breakdown_requested: str | None = None, price: Price | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> SubDescription: ...
    def __replace__(self, /, *, number: str | None = ..., description: Description | None = ..., quantity_requested: str | None = ..., quantity_to_be_determined: str | None = ..., quantity: str | None = ..., unit: str | None = ..., unit_price_requested: str | None = ..., price_breakdown_requested: str | None = ..., price: Price | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ...) -> SubDescription:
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
    def price_breakdown_requested(self, /) -> str | None:
        """
        The bidder is asked for a breakdown of the unit price.

        Texts in GAEB: `Yes`, `No`.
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

        Texts in GAEB: `Yes`.
        """
    @property
    def quantity_to_be_determined(self, /) -> str | None:
        """
        The quantity is to be determined by the bidder (freie Menge).

        Texts in GAEB: `Yes`.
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

        Texts in GAEB: `Yes`, `No`.
        """

@final
class SustainabilityIndicator:
    """
    A sustainability indicator of an item.
    """
    def __copy__(self, /) -> SustainabilityIndicator: ...
    def __deepcopy__(self, /, _memo: Any) -> SustainabilityIndicator: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, value: str | None = None, unit: str | None = None, conversion_factor: str | None = None, source: str | None = None, comment: str | None = None, stages: Sequence[LifeCycleStage] = ...) -> SustainabilityIndicator: ...
    def __replace__(self, /, *, key: str | None = ..., value: str | None = ..., unit: str | None = ..., conversion_factor: str | None = ..., source: str | None = ..., comment: str | None = ..., stages: Sequence[LifeCycleStage] = ...) -> SustainabilityIndicator:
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
    def __copy__(self, /) -> SustainabilityIndicatorInfo: ...
    def __deepcopy__(self, /, _memo: Any) -> SustainabilityIndicatorInfo: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, key: str | None = None, description: str | None = None) -> SustainabilityIndicatorInfo: ...
    def __replace__(self, /, *, key: str | None = ..., description: str | None = ...) -> SustainabilityIndicatorInfo:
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
    def __copy__(self, /) -> Table: ...
    def __deepcopy__(self, /, _memo: Any) -> Table: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, rows: Sequence[Text] = ..., class_: str | None = None, style: str | None = None, align: str | None = None, border: str | None = None, cell_padding: str | None = None, frame: str | None = None, height: str | None = None, width: str | None = None, organization: str | None = None) -> Table: ...
    def __replace__(self, /, *, rows: Sequence[Text] = ..., class_: str | None = ..., style: str | None = ..., align: str | None = ..., border: str | None = ..., cell_padding: str | None = ..., frame: str | None = ..., height: str | None = ..., width: str | None = ..., organization: str | None = ...) -> Table:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment.

        Texts in GAEB: `left`, `center`, `right`.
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

        Texts in GAEB: `box`, `hsides`, `void`, `vsides`.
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

        Texts in GAEB: `TAB`.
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

    The string has one line for each paragraph, division, list item and table row. List
    items start with `- ` or their number, and a tab separates the cells of a row. A text
    complement consists of its caption, answer and tail and does not start a new line.
    Styles, images and attachments are left out, and so are empty lines at the start and
    end.
    """
    def __copy__(self, /) -> Text: ...
    def __deepcopy__(self, /, _memo: Any) -> Text: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, style_sheet: str | None = None, style_sheet_type: str | None = None, content: Sequence[TextNode] = ..., class_: str | None = None, style: str | None = None, width: str | None = None, start: str | None = None, align: str | None = None, vertical_align: str | None = None, column_span: str | None = None, row_span: str | None = None) -> Text: ...
    def __replace__(self, /, *, style_sheet: str | None = ..., style_sheet_type: str | None = ..., content: Sequence[TextNode] = ..., class_: str | None = ..., style: str | None = ..., width: str | None = ..., start: str | None = ..., align: str | None = ..., vertical_align: str | None = ..., column_span: str | None = ..., row_span: str | None = ...) -> Text:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    def __str__(self, /) -> str: ...
    @property
    def align(self, /) -> str | None:
        """
        Horizontal alignment of a row or cell.

        Texts in GAEB: `left`, `center`, `right`, `justify`.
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
    @staticmethod
    def from_str(text: str) -> Text:
        """
        Makes a text without formatting, with a line break between two lines.

        In `Description.outline` and `Description.detail`, it goes into a
        `TextNode.Text`::

            Text(content=[TextNode.Text(Text.from_str("Brickwork"))])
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

        Texts in GAEB: `text/css`.
        """
    @property
    def vertical_align(self, /) -> str | None:
        """
        Vertical alignment of a row or cell.

        Texts in GAEB: `bottom`, `middle`, `top`.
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
    def __copy__(self, /) -> TextComplement: ...
    def __deepcopy__(self, /, _memo: Any) -> TextComplement: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, caption: Text | None = None, value: ComplementValue | None = None, body: Text | None = None, tail: Text | None = None, catalogue_assignments: Sequence[CatalogueAssignment] = ..., id: str | None = None, mark: str | None = None, completed_by: str | None = None, empty: str | None = None, characteristic: str | None = None) -> TextComplement: ...
    def __replace__(self, /, *, caption: Text | None = ..., value: ComplementValue | None = ..., body: Text | None = ..., tail: Text | None = ..., catalogue_assignments: Sequence[CatalogueAssignment] = ..., id: str | None = ..., mark: str | None = ..., completed_by: str | None = ..., empty: str | None = ..., characteristic: str | None = ...) -> TextComplement:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def body(self, /) -> Text | None:
        """
        The complement. It is an empty text as long as nobody has completed it.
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

        Texts in GAEB: `Bidder`, `Owner`.
        """
    @property
    def empty(self, /) -> str | None:
        """
        Marks a complement that has not been filled in. Clear it together with setting
        `body`.

        Texts in GAEB: `Yes`.
        """
    @property
    def id(self, /) -> str | None:
        """
        Identifier. It is the same in tender and bid.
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
        The complement as a number, which `body` repeats as a text.
        """

@disjoint_base
class TextNode:
    """
    A part of a text. Which parts are allowed depends on the text around them.
    """
    def __copy__(self, /) -> TextNode: ...
    def __deepcopy__(self, /, _memo: Any) -> TextNode: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class Attachment(TextNode):
        """
        Name of a file attached to a long text.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> TextNode.Attachment: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Cell(TextNode):
        """
        Data cell of a table row.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.Cell: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class Complement(TextNode):
        """
        Text complement.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: TextComplement) -> TextNode.Complement: ...
        @property
        def value(self, /) -> TextComplement: ...
    @final
    class Division(TextNode):
        """
        Division.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.Division: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class HeaderCell(TextNode):
        """
        Header cell of a table row; cannot contain text complements.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.HeaderCell: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class Image(TextNode):
        """
        Image.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Image) -> TextNode.Image: ...
        @property
        def value(self, /) -> Image: ...
    @final
    class LineBreak(TextNode):
        """
        Line break.
        """
        __match_args__: Final = ()
        def __new__(cls, /) -> TextNode.LineBreak: ...
    @final
    class List(TextNode):
        """
        Unordered list. A nested list is a child of the outer list in 3.1, and
        of a list item since 3.2.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.List: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class ListItem(TextNode):
        """
        Entry of a list.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.ListItem: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class OrderedList(TextNode):
        """
        Ordered list.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.OrderedList: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class PageBreak(TextNode):
        """
        Page break.
        """
        __match_args__: Final = ()
        def __new__(cls, /) -> TextNode.PageBreak: ...
    @final
    class Paragraph(TextNode):
        """
        Paragraph.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.Paragraph: ...
        @property
        def value(self, /) -> Text: ...
    @final
    class Span(TextNode):
        """
        Text with one style.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Span) -> TextNode.Span: ...
        @property
        def value(self, /) -> Span: ...
    @final
    class Table(TextNode):
        """
        Table.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Table) -> TextNode.Table: ...
        @property
        def value(self, /) -> Table: ...
    @final
    class Text(TextNode):
        """
        Text of a description. In a short text, only paragraphs, divisions and
        line breaks are allowed in it.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: Text) -> TextNode.Text: ...
        @property
        def value(self, /) -> Text: ...

@final
class TextSource:
    """
    The item or performance description that the text of an item refers to.
    """
    def __copy__(self, /) -> TextSource: ...
    def __deepcopy__(self, /, _memo: Any) -> TextSource: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, item: str | None = None, performance_description: str | None = None) -> TextSource: ...
    def __replace__(self, /, *, kind: str | None = ..., item: str | None = ..., performance_description: str | None = ...) -> TextSource:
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
        Whether others refer to the text, or it refers to another one.

        Texts in GAEB: `Ref`, `Rep`.
        """
    @property
    def performance_description(self, /) -> str | None:
        """
        The performance description.
        """

@final
class Totals:
    """
    The totals of a bill, a category, a lot group or a cost determination, and the
    agreed discounts.
    """
    def __copy__(self, /) -> Totals: ...
    def __deepcopy__(self, /, _memo: Any) -> Totals: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, discount_percent: str | None = None, discount_amount: str | None = None, lump_sum: str | None = None, vat_percent: str | None = None) -> Totals: ...
    def __replace__(self, /, *, discount_percent: str | None = ..., discount_amount: str | None = ..., lump_sum: str | None = ..., vat_percent: str | None = ...) -> Totals:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def discount_amount(self, /) -> str | None:
        """
        Discount as an amount.
        """
    @property
    def discount_percent(self, /) -> str | None:
        """
        Discount in percent.
        """
    @property
    def lump_sum(self, /) -> str | None:
        """
        Lump sum, which replaces the total.
        """
    @property
    def total(self, /) -> Decimal | None:
        """
        Sum of the content, before any discount.
        """
    @property
    def total_after_discount(self, /) -> Decimal | None:
        """
        Total after the discount, if there is one.
        """
    @property
    def total_gross(self, /) -> Decimal | None:
        """
        Net total plus VAT.
        """
    @property
    def total_net(self, /) -> Decimal | None:
        """
        Net total: the total after the discount, or the lump sum.
        """
    @property
    def total_net_components(self, /) -> tuple[Decimal | None, ...]:
        """
        Share of each unit price component in the net total.
        """
    @property
    def vat_amount(self, /) -> Decimal | None:
        """
        VAT of all rates.
        """
    @property
    def vat_parts(self, /) -> tuple[VatPart, ...]:
        """
        Net total and VAT for each VAT rate. Empty if the rate of any part is
        unknown.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent, for entries that have no rate of their own.
        """

@final
class Usage:
    """
    Use of provided plant (Vorhalteleistung).
    """
    def __copy__(self, /) -> Usage: ...
    def __deepcopy__(self, /, _memo: Any) -> Usage: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, kind: str | None = None, duration: str | None = None, duration_unit: str | None = None, base_items: Sequence[str] = ...) -> Usage: ...
    def __replace__(self, /, *, kind: str | None = ..., duration: str | None = ..., duration_unit: str | None = ..., base_items: Sequence[str] = ...) -> Usage:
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

        Texts in GAEB: `minute`, `hour`, `day`, `week`, `month`.
        """
    @property
    def kind(self, /) -> str | None:
        """
        Kind of the provision.

        Texts in GAEB: `BaseUseItem`, `ExtUseItem`, `RentUseItem`, `DismantleUseItem`.
        """

@final
class UserValue:
    """
    A value for which GAEB has no field.
    """
    def __copy__(self, /) -> UserValue: ...
    def __deepcopy__(self, /, _memo: Any) -> UserValue: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, name: str | None = None, value: str | None = None) -> UserValue: ...
    def __replace__(self, /, *, name: str | None = ..., value: str | None = ...) -> UserValue:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def name(self, /) -> str | None:
        """
        Name.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value.
        """

@final
class VatPart:
    """
    Net total and VAT of one VAT rate.
    """
    def __copy__(self, /) -> VatPart: ...
    def __deepcopy__(self, /, _memo: Any) -> VatPart: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def total_net(self, /) -> Decimal | None:
        """
        Net total.
        """
    @property
    def vat_amount(self, /) -> Decimal | None:
        """
        VAT, rounded once for the net total of the rate and not per item.
        """
    @property
    def vat_percent(self, /) -> str | None:
        """
        VAT rate in percent.
        """

@final
class WageChange:
    """
    A change of the wages (Lohnänderung) and the prices it applies to.
    """
    def __copy__(self, /) -> WageChange: ...
    def __deepcopy__(self, /, _memo: Any) -> WageChange: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, reference_wage: str | None = None, price_reduction: str | None = None, groups: Sequence[WageChangeGroup] = ...) -> WageChange: ...
    def __replace__(self, /, *, reference_wage: str | None = ..., price_reduction: str | None = ..., groups: Sequence[WageChangeGroup] = ...) -> WageChange:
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
    def __copy__(self, /) -> WageChangeGroup: ...
    def __deepcopy__(self, /, _memo: Any) -> WageChangeGroup: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, parts: Sequence[WageChangePart] = ..., factor: str | None = None) -> WageChangeGroup: ...
    def __replace__(self, /, *, parts: Sequence[WageChangePart] = ..., factor: str | None = ...) -> WageChangeGroup:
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
    def __copy__(self, /) -> WageChangePart: ...
    def __deepcopy__(self, /, _memo: Any) -> WageChangePart: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self, /) -> str: ...
    @property
    def value(self, /) -> Any:
        """
        What the variant contains. Variants without content do not have it.
        """
    @final
    class BillOfQuantities(WageChangePart):
        """
        A bill of quantities.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> WageChangePart.BillOfQuantities: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Item(WageChangePart):
        """
        An item.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> WageChangePart.Item: ...
        @property
        def value(self, /) -> str: ...
    @final
    class Lot(WageChangePart):
        """
        A lot.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> WageChangePart.Lot: ...
        @property
        def value(self, /) -> str: ...
    @final
    class LotGroup(WageChangePart):
        """
        A lot group.
        """
        __match_args__: Final = ("value",)
        def __new__(cls, /, value: str) -> WageChangePart.LotGroup: ...
        @property
        def value(self, /) -> str: ...

@final
class Weight:
    """
    A weight.
    """
    def __copy__(self, /) -> Weight: ...
    def __deepcopy__(self, /, _memo: Any) -> Weight: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __getnewargs_ex__(self, /) -> tuple[tuple[()], dict]: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __new__(cls, /, *, value: str | None = None, unit: str | None = None) -> Weight: ...
    def __replace__(self, /, *, value: str | None = ..., unit: str | None = ...) -> Weight:
        """
        Returns a copy with changed fields, as `copy.replace` does.
        """
    def __repr__(self, /) -> str: ...
    @property
    def unit(self, /) -> str | None:
        """
        Unit, e.g. `KGM`.
        """
    @property
    def value(self, /) -> str | None:
        """
        Value.
        """

@final
class WorkPackage:
    """
    A work package (Vergabeeinheit): all documents about one bill of quantities, from the
    first description to the invoice.

    Each document stays what it is, and a new one is made from it: `create_order` takes the
    bid that the client accepts. The package looks up what else is needed, here the tender,
    because a bid has prices but no texts. Entries belong together if they have the same
    ordinal number::

        package = WorkPackage([tender, bid, other_bid])
        order, changes = package.create_order(bid)
        package.add(order.__replace__(creation=creation))

    The methods `create_…` only read the package. They return a draft, and what was left out
    or replaced:

    - The new document has the given version, or else that of the document it is made from. An
      order made from a bid has the version of the tender.
    - Nothing is made up. If something is missing, such as the tender, or the client of an
      order, it is missing in the new document too, and `Document.notices` lists it.
    - Content that the new kind does not allow is left out, e.g. the prices of a cost
      estimate in a tender. Entries that are marked as dropped are left out if the kind does
      not allow the mark.
    - `Document.creation` keeps the date and the time but loses the names of the programs if the
      version or kind changes. The caller sets all of it.

    Each document can be made from any other one that contains the information.

    The package trusts the caller that its documents belong together. If several documents of
    a kind are possible, the one added last counts. A call order under a time contract has
    invoices of its own, so it needs a package of its own, together with the time contract.

    The orders that were added after an order are for changes (Nachträge). A quantity
    determination, a call order and an invoice for the first one also contain their entries.
    An entry with the same number replaces the old one. The first order has to be in the
    package as it is: a changed copy is another document, without later orders.

    - Entries of a change order whose status is not `Approved` are left out. Without a status
      of its own, an entry has that of its category or bill.
    - Each order has its own VAT rate, discounts and lump sums. The items therefore get the
      rate, and the discounts and lump sums of bills and categories in percent.

    Several threads can use a package at the same time.
    """
    def __getnewargs__(self, /) -> tuple[tuple[Document, ...]]: ...
    def __new__(cls, /, documents: Sequence[Document] = ...) -> WorkPackage: ...
    def __repr__(self, /) -> str: ...
    def add(self, /, document: Document) -> None:
        """
        Adds a document.
        """
    def compare_bids(self, /) -> PriceComparison:
        """
        Compares the prices of all bids in the package, and those of the last cost estimate,
        item by item.

        The tender in the package says which items count, because a bid does not. Bids for
        something else, such as a change order, belong in another package for this.
        """
    def create_alternative_bid(self, /, tender: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates an alternative bid from a tender. The caller marks what is modified, new or
        dropped with the field `alternative_bid_status` of the entries.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_bid(self, /, tender: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a bid from a tender, or from a calculation, which already contains the prices.
        From a tender for a time contract, it is a bid on the time contract.

        The bid keeps what its file cannot contain, for example the texts and which items are
        alternatives, because its amounts depend on it. It is listed as left out, and
        `Document.to_xml` leaves it out.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_calculation(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a calculation of the prices, e.g. from a tender.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_call_order(self, /, contract: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a call order under a time contract, or under an order. Its items refer to
        those of the contract and have no prices. Changes of the contract are part of it, as
        described at `WorkPackage`.

        The caller sets the ordered quantities and removes what is not ordered. If this
        happens before, in a copy of the contract, it can mark the other entries as dropped.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_catalogue(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a catalogue of items from any bill.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_cost_catalogue(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a cost catalogue, e.g. from a cost determination.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_cost_determination(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a cost determination, e.g. from a cost catalogue, or from a cost estimate,
        whose bill it then contains.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_cost_estimate(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a cost estimate, e.g. from a specification, or from a cost determination with
        a single bill.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_invoice(self, /, order: Document, quantity_determinations: Sequence[Document] = ..., *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates an invoice for an order, or for a call order.

        - The billed quantity of an item follows from the rows of all given quantity
          determinations, oldest first, because a row can refer to one of an earlier file.
          Quantities that are given without rows are added. It is 0 if there is neither. Without
          a quantity determination, the caller sets the billed quantities.
        - The orders for changes are part of it, as described at `WorkPackage`.
        - The cash discounts (Skonto) of the order apply to the whole invoice, including the
          changes. Those of an order for a change are not used.
        - A call order has no prices and texts. They come from the last time contract in the
          package, or else from the first order, with the VAT rate, markups, discounts, cash
          discounts and parties. The discounts become part of those of the items.
        - The invoices in the package become the
          `previous_invoices`.
        - A discount that is an amount becomes a percentage of the total, with six decimals, so
          that a partial invoice contains only a part of it. The quantities to which a markup
          item applies are reduced to the billed part. An agreed lump sum stays.

        Raises:
            Error: A quantity determination contains an item that is not in the order, or the version
                does not have this kind of document.
        """
    def create_invoice_supplement(self, /, order: Document, quantity_determinations: Sequence[Document] = ..., *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates the supplement to an electronic invoice of another format, such as
        `XRechnung`. Its bill is that of `create_invoice`.

        Raises:
            Error: The same as for an invoice.
        """
    def create_order(self, /, bid: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates the order for a bid, for an alternative bid or for a bid on a time contract. The
        last is a time contract.

        The work comes from the tender in the package, and from the bid only the answers of
        the bidder: prices, markups, products, text complements and so on. In an alternative
        bid, entries can also be modified or new, and those that are dropped or missing are not in
        the order. If there are several tenders, such as one for each change order, it is the last
        one with all entries that the bid answers.

        The document can also be another one with prices, such as a cost estimate.

        To award an alternative or a provisional item, mark it in the order. An item of a
        change order counts only with the status `Approved`.

        Raises:
            Error: The bid contains an item, a text complement or a wage change that no tender in the
                package contains, or the version does not have this kind of document.
        """
    def create_order_confirmation(self, /, order: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates the confirmation of an order.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_price_inquiry(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a price inquiry of a trade business from another document of the trade.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_purchase_order(self, /, quotation: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a purchase order from a quotation.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_purchase_order_confirmation(self, /, purchase_order: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates the confirmation of a purchase order.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_quantity_determination(self, /, order: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a quantity determination from an order and the later ones for changes, for the
        rows of the measurements.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_quotation(self, /, inquiry: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates the quotation for a price inquiry. The caller sets the prices.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_specification(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a specification of the works, e.g. from a catalogue.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_tender(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a tender without prices, e.g. from a cost estimate.

        Raises:
            Error: The version does not have this kind of document.
        """
    def create_time_contract_tender(self, /, source: Document, *, version: Literal["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"] | None = None) -> tuple[Document, tuple[Notice, ...]]:
        """
        Creates a tender for a time contract, which contains the prices of the client, e.g.
        from a cost estimate.

        Raises:
            Error: The version does not have this kind of document.
        """
    @property
    def documents(self, /) -> tuple[Document, ...]:
        """
        The documents in the order in which they were added.
        """

def _edit(within: Any, kind: type, change: Any) -> Any:
    """
    Replaces every value of the class `kind` by the result of `change`. The
    Python package wraps this function to add the types.
    """

def _find_all(within: Any, kind: type) -> tuple:
    """
    Returns all values of the class `kind`. The Python package wraps this function
    to add the types.
    """
