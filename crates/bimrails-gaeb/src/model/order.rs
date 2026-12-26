//! Orders between a trade business (customer) and a wholesaler (supplier), from
//! the price inquiry to the order confirmation: articles instead of a bill of
//! quantities.
//!
//! The prices are kept as they are, and nothing is calculated from them. GAEB does
//! not define whether a net price is for one unit, for the price basis or for the
//! whole item, and programs differ.

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, Address, Breakdown, CashDiscount, Catalogue, CatalogueAssignment, Currency,
    Description, Invoice, NamedAddress, Text, YesNo,
};

/// A transaction between a trade business and a wholesaler: a price inquiry, a
/// quotation, a purchase order or its confirmation. The kind of the document says which one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Order {
    /// Why the customer inquires.
    // In version 3.1, `OrderInfo` can be missing, but not without this element.
    #[gaeb(
        path = "OrderInfo/Inquiry",
        required = "3.1 +call_off | 3.1 +repeated_order_number | 3.1 +inquiry_number | \
            3.1 +quotation_number | 3.1 +order_number | 3.1 +confirmation_number | \
            3.1 +opening_date | 3.1 +delivery_kind | 3.1 +delivery | \
            3.1 +fixed_price_date | 3.1 +shipment | 3.1 +currency | \
            3.1 +additional_text | 3.1 +quotation_due | 3.1 +customer_breakdown | \
            3.1 +supplier_breakdown | 3.1 +price_modifications | 3.1 +vat_percent | \
            3.1 +cash_discounts | 3.1 +raw_material_prices | \
            3.1 +special_payment_period | 3.1 +catalogues"
    )]
    pub inquiry_kind: Option<InquiryKind>,
    /// Whether goods can be called off, or how this order does it.
    #[gaeb(path = "OrderInfo/CallOrder")]
    pub call_off: Option<CallOff>,
    /// Number of the order that this one repeats (Nachbestellung).
    #[gaeb(path = "OrderInfo/RepOrder", format = "text 15")]
    pub repeated_order_number: Option<String>,
    /// Number of the price inquiry (Anfragenummer).
    #[gaeb(path = "OrderInfo/InquiryNo", format = "text 15")]
    pub inquiry_number: Option<String>,
    /// Number of the quotation (Angebotsnummer).
    #[gaeb(path = "OrderInfo/OfferNo", format = "text 15")]
    pub quotation_number: Option<String>,
    /// Number of the purchase order (Bestellnummer).
    #[gaeb(path = "OrderInfo/PartNo", format = "text 15")]
    pub order_number: Option<String>,
    /// Number of the order confirmation (Auftragsbestätigungsnummer).
    #[gaeb(path = "OrderInfo/OrderConfNo", format = "text 15")]
    pub confirmation_number: Option<String>,
    /// Date when the bids of the tender are opened (Submissionstermin).
    #[gaeb(path = "OrderInfo/TenderDate", format = "date")]
    pub opening_date: Option<String>,
    /// Kind of the delivery.
    #[gaeb(path = "OrderInfo/DeliveryType")]
    pub delivery_kind: Option<DeliveryKind>,
    /// When to deliver.
    #[gaeb(path = "OrderInfo/.")]
    pub delivery: Option<DueDate>,
    /// Until when the prices of the quotation are fixed (Preisbindungsdatum).
    #[gaeb(path = "OrderInfo/FixedPriceDate", format = "date")]
    pub fixed_price_date: Option<String>,
    /// Mode of shipment (Versandart): delivery, collection or drop shipment.
    #[gaeb(path = "OrderInfo/ModeOfShipment", format = "text 30")]
    pub shipment: Option<String>,
    /// Currency.
    #[gaeb(path = "OrderInfo/.", role = "iso")]
    pub currency: Option<Currency>,
    /// Additional text.
    #[gaeb(path = "OrderInfo/AddText")]
    pub additional_text: Option<AdditionalText>,
    /// When to answer a price inquiry, or until when the prices of a quotation
    /// are fixed.
    #[gaeb(path = "OrderInfo/.", role = "offer")]
    pub quotation_due: Option<DueDate>,
    /// Structure of the customer's ordinal numbers.
    #[gaeb(path = "OrderInfo/CustomerBoQBkdn", most = "7")]
    pub customer_breakdown: Vec<Breakdown>,
    /// Structure of the supplier's ordinal numbers.
    #[gaeb(path = "OrderInfo/SupplierBoQBkdn", most = "7")]
    pub supplier_breakdown: Vec<Breakdown>,
    /// Discounts and surcharges on the whole order.
    #[gaeb(path = "OrderInfo/PriceModification")]
    pub price_modifications: Vec<PriceModification>,
    /// VAT rate in percent.
    #[gaeb(path = "OrderInfo/VAT", format = "decimal 5 2")]
    pub vat_percent: Option<String>,
    /// Cash discounts (Skonto).
    #[gaeb(path = "OrderInfo/CashDiscount", most = "3")]
    pub cash_discounts: Vec<CashDiscount>,
    /// Prices of raw materials (DEL-Notierungen).
    #[gaeb(path = "OrderInfo/Quotation")]
    pub raw_material_prices: Vec<RawMaterialPrice>,
    /// Special period of payment (Sonderzahlungsziel).
    #[gaeb(path = "OrderInfo/SpecialPayTime")]
    pub special_payment_period: Option<String>,
    /// Catalogues the assignments refer to.
    #[gaeb(path = "OrderInfo/Ctlg")]
    pub catalogues: Vec<Catalogue>,
    /// Number of the project or commission of the customer.
    #[gaeb(path = "OrderInfo/CustomerReferenceNo", since = "3.2")]
    pub customer_reference: Option<String>,
    /// Number of the transaction at the supplier (Vorgangsnummer).
    #[gaeb(path = "OrderInfo/SupplierReferenceNo", since = "3.2")]
    pub supplier_reference: Option<String>,
    /// Number of the delivery note (Lieferschein).
    #[gaeb(path = "OrderInfo/DeliveryNo", since = "3.2")]
    pub delivery_note_number: Option<String>,
    /// Date of the delivery note.
    #[gaeb(path = "OrderInfo/DeliveryNoteVoucherDate", since = "3.2")]
    pub delivery_note_date: Option<String>,
    /// Weight of all items.
    #[gaeb(path = "OrderInfo/.", role = "total", since = "3.2")]
    pub total_weight: Option<Weight>,
    /// Actual date of the delivery.
    #[gaeb(path = "OrderInfo/ProvisionDate", since = "3.2", format = "date")]
    pub actual_delivery_date: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "OrderInfo/CtlgAssign", since = "3.3")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// The supplier (Lieferant), a wholesaler or manufacturer.
    #[gaeb(path = "SupplierInfo", role = "trade")]
    pub supplier: Option<NamedAddress>,
    /// The customer (Kunde), a trade business.
    #[gaeb(path = "3.1: CostumerInfo | CustomerInfo", role = "trade")]
    pub customer: Option<NamedAddress>,
    /// The place of delivery (Lieferort).
    #[gaeb(path = "DeliveryPlaceInfo", role = "trade")]
    pub delivery_place: Option<NamedAddress>,
    /// The planner (Planer).
    #[gaeb(path = "PlannerInfo", role = "trade")]
    pub planner: Option<NamedAddress>,
    /// Who receives the invoice.
    // The other versions use the element for the invoice itself.
    #[gaeb(
        path = "3.1: InvoiceInfo | InvoiceRecipientInfo",
        role = "trade",
        until = "3.1"
    )]
    pub invoice_recipient: Option<NamedAddress>,
    /// The invoice of the supplier.
    #[gaeb(
        path = "3.1: SupplierInvoiceInfo | InvoiceInfo",
        since = "3.2",
        role = "trade"
    )]
    pub invoice: Option<Invoice>,
    /// The articles.
    #[gaeb(path = "OrderItem")]
    pub items: Vec<OrderItem>,
}

/// Why a customer inquires about prices.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum InquiryKind {
    /// For a project (Projektanfrage).
    #[gaeb(value = "project-inquires")]
    Project,
    /// Immediate needs (Sofortbedarf).
    #[gaeb(value = "immediate needs")]
    ImmediateNeeds,
    /// Exhibition (Ausstellung).
    #[gaeb(value = "exhibition")]
    Exhibition,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Whether goods can be called off (Abrufauftrag), or how an order does it.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CallOff {
    /// Calling off is allowed; only in a price inquiry or an order confirmation.
    #[gaeb(value = "V")]
    Allowed,
    /// An order whose goods are called off later.
    #[gaeb(value = "CO")]
    CallOrder,
    /// Calls off a delivery from a call order.
    #[gaeb(value = "COfromCO")]
    FromCallOrder,
    /// Calls off a delivery from a quotation.
    #[gaeb(value = "COfromOffer")]
    FromQuotation,
    /// Creates a call order from a quotation.
    #[gaeb(value = "CreateCOfromOffer")]
    CreateFromQuotation,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Kind of a delivery.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum DeliveryKind {
    /// The date is fixed (Fixtermin).
    #[gaeb(value = "fixed")]
    Fixed,
    /// Delivery (Lieferung).
    #[gaeb(value = "delivery", since = "3.2")]
    Delivery,
    /// Collection by the customer (Abholung).
    #[gaeb(value = "collection", since = "3.2")]
    Collection,
    /// Drop shipment from the manufacturer (Strecke).
    #[gaeb(value = "way", since = "3.2")]
    DropShipment,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A date by which something is due, given as a day or a calendar week.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct DueDate {
    /// Date.
    #[gaeb(
        path = "@offer: OfferFixedPriceDate | DeliveryDate",
        excludes = "week",
        format = "date"
    )]
    pub date: Option<String>,
    /// Time; only of a delivery.
    #[gaeb(
        path = "@offer: OfferFixedPriceTime | DeliveryTime",
        only = "!@offer",
        requires = "date",
        format = "time"
    )]
    pub time: Option<String>,
    /// Number of the calendar week.
    #[gaeb(
        path = "@offer: OfferFixedPriceWeek | DeliveryWeek",
        format = "range 1 53"
    )]
    pub week: Option<String>,
}

/// A discount (Nachlass) or surcharge (Zuschlag) on an item or a whole order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PriceModification {
    /// `info` if it is only for information.
    #[gaeb(path = "Type", values = "info")]
    pub kind: Option<String>,
    /// The part of the quantity it applies to.
    #[gaeb(path = "SubQty", format = "decimal 10 2")]
    pub quantity: Option<String>,
    /// The quantity from which on it applies.
    #[gaeb(path = "Threshold", format = "decimal 10 2")]
    pub threshold: Option<String>,
    /// Name.
    #[gaeb(path = "Name")]
    pub name: Option<String>,
    /// Identifier of the raw material price it depends on; not in 3.1.
    // By mistake, the schema of 3.1 declares it as an identifier of its own, which
    // cannot refer to anything. Many programs write `IDRef` instead.
    #[gaeb(
        path = "3.1 +raw_material_price: Quotation/@ID | Quotation/@IDRef",
        since = "3.2",
        format = "reference"
    )]
    pub raw_material_price: Option<String>,
    /// The change of the price.
    #[gaeb(path = "*", required)]
    pub change: Option<PriceChange>,
}

/// How a price changes.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PriceChange {
    /// Discount in percent.
    #[gaeb(path = "DiscountPcnt", format = "3.1: decimal 5 2 | decimal 9 6")]
    DiscountPercent(String),
    /// Discount as an amount.
    #[gaeb(path = "DiscountAbs", format = "decimal 13 2")]
    DiscountAmount(String),
    /// Surcharge in percent.
    #[gaeb(path = "MarkupPcnt", format = "3.1: decimal 5 2 | decimal 9 6")]
    MarkupPercent(String),
    /// Surcharge as an amount.
    #[gaeb(path = "MarkupAbs", format = "decimal 13 2")]
    MarkupAmount(String),
    /// Factor (Multiplikator).
    #[gaeb(path = "Multiplicator", format = "3.1: decimal 6 4 | decimal 9 6")]
    Factor(String),
}

/// The daily price of a raw material (DEL-Notierung), e.g. of copper.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct RawMaterialPrice {
    /// Identifier within the file, which also names the material, e.g. `CU150`.
    #[gaeb(path = "Kind/@ID", wrapper, format = "id")]
    pub id: Option<String>,
    /// Price, or the lowest one of a range.
    #[gaeb(path = "PriceFrom", format = "decimal 13 2", required)]
    pub lowest: Option<String>,
    /// Highest price of a range.
    #[gaeb(path = "PriceTo", format = "decimal 13 2")]
    pub highest: Option<String>,
    /// Currency.
    #[gaeb(path = ".", role = "iso")]
    pub currency: Option<Currency>,
    /// Conversion factor.
    #[gaeb(path = "ConversionRate", format = "3.1: decimal 5 2 | decimal 9 6")]
    pub conversion_factor: Option<String>,
    /// The weight that the price is for.
    #[gaeb(path = ".", required = "3.2..")]
    pub weight: Option<Weight>,
    /// Weights of the material (Gewichtsanteile).
    #[gaeb(path = "3.2: WeigthPart | WeightPart", since = "3.2")]
    pub shares: Vec<RawMaterialShare>,
}

/// A weight.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Weight {
    /// Value.
    #[gaeb(
        path = "@total: TotalWeight | @metal: WeigthPartValue | Weight",
        requires = "!@total: unit",
        format = "decimal 13 2",
        required = "3.2.. <raw_material_prices> <raw_materials> <shares>"
    )]
    pub value: Option<String>,
    /// Unit, e.g. `KGM`.
    #[gaeb(
        path = "@metal: WPU | UW",
        requires = "!@total: value",
        required = "3.2.. <raw_material_prices> <raw_materials> <shares>"
    )]
    pub unit: Option<String>,
}

/// The weight of a raw material in a quantity of an article (Rohstoffanteil), e.g.
/// 144 kg of copper in 1000 m of cable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(fields = "!@metal: weight quantity unit")]
pub struct RawMaterialShare {
    /// The metal, e.g. `CU` for copper.
    #[gaeb(path = "Resource", essential = "@metal", required)]
    pub material: Option<Metal>,
    /// The weight.
    #[gaeb(path = ".", required)]
    pub weight: Option<Weight>,
    /// Quantity of the article.
    #[gaeb(
        path = "@metal: BaseValue | Base",
        format = "decimal 13 2",
        required = "@metal"
    )]
    pub quantity: Option<String>,
    /// Unit of the quantity.
    #[gaeb(path = "@metal: BU | UnitBase", required = "@metal")]
    pub unit: Option<String>,
    /// Base price of the material (Basis-DEL-Notierung).
    #[gaeb(path = "BaseDELQuotation", format = "decimal 13 2", required)]
    pub base_price: Option<String>,
    /// Current price of the material (aktuelle DEL-Notierung).
    #[gaeb(path = "CurDELQuotation", format = "decimal 13 2", required)]
    pub current_price: Option<String>,
}

/// A metal in an article.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Metal {
    /// Aluminium.
    #[gaeb(value = "AL")]
    Aluminium,
    /// Lead.
    #[gaeb(value = "PB")]
    Lead,
    /// Chromium.
    #[gaeb(value = "CR")]
    Chromium,
    /// Gold.
    #[gaeb(value = "AU")]
    Gold,
    /// Cadmium.
    #[gaeb(value = "CD")]
    Cadmium,
    /// Copper.
    #[gaeb(value = "CU")]
    Copper,
    /// Magnesium.
    #[gaeb(value = "MG")]
    Magnesium,
    /// Nickel.
    #[gaeb(value = "NI")]
    Nickel,
    /// Platinum; GAEB writes `PL` instead of the symbol Pt.
    #[gaeb(value = "PL")]
    Platinum,
    /// Silver.
    #[gaeb(value = "AG")]
    Silver,
    /// Tungsten.
    #[gaeb(value = "W")]
    Tungsten,
    /// Zinc.
    #[gaeb(value = "ZN")]
    Zinc,
    /// Tin.
    #[gaeb(value = "SN")]
    Tin,
    /// Brass (Messing).
    #[gaeb(value = "CUZN", since = "3.3")]
    Brass,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// An article of an order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OrderItem {
    /// Identifier within the file. It is usually the same in the price inquiry
    /// and the documents that follow from it.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// Whether the item is an alternative or provisional.
    #[gaeb(path = "ItemChara")]
    pub kind: Option<OrderItemKind>,
    /// The item is part of a set, or a lump sum.
    #[gaeb(path = "ItemType")]
    pub role: Option<OrderItemRole>,
    /// Identifier of the item that this one repeats (Nachbestellung).
    #[gaeb(path = "RepOrder")]
    pub repeated_item: Option<String>,
    /// The items in the bills of quantities of customer and supplier.
    #[gaeb(path = "RefItems/.")]
    pub references: Vec<OrderItemReference>,
    /// Whether and how the item is delivered; not in a price inquiry.
    #[gaeb(path = "DeliveryChara")]
    pub delivery_status: Option<DeliveryStatus>,
    /// The item is a service (Dienstleistung).
    #[gaeb(path = "Service", since = "3.2")]
    pub service: Option<YesNo>,
    /// Global trade item number (EAN, GTIN).
    #[gaeb(path = "EAN", format = "decimal 13 0")]
    pub gtin: Option<String>,
    /// Who assigned the article number, e.g. as ILN, if not the supplier.
    #[gaeb(path = "ArtNoID", format = "text 13")]
    pub article_number_issuer: Option<String>,
    /// Article number of the supplier.
    #[gaeb(path = "ArtNo", format = "text 15")]
    pub article_number: Option<String>,
    /// Who assigned the other article number, e.g. as ILN.
    #[gaeb(path = "SupplierArtNoID", format = "text 13")]
    pub other_article_number_issuer: Option<String>,
    /// Another article number, e.g. of the manufacturer (Werksnummer).
    #[gaeb(path = "SupplierArtNo", format = "text 15")]
    pub other_article_number: Option<String>,
    /// Article number of the customer.
    #[gaeb(path = "3.1: CustumerArtNo | CustomerArtNo", format = "text 15")]
    pub customer_article_number: Option<String>,
    /// Article number in a catalogue.
    #[gaeb(path = "CatalogArtNo")]
    pub catalogue_article_number: Option<String>,
    /// Number of the catalogue.
    #[gaeb(path = "CatalogNo", requires = "catalogue_article_number")]
    pub catalogue_number: Option<String>,
    /// Quantity.
    #[gaeb(path = "Qty", format = "decimal 13 2", required = "3.1")]
    pub quantity: Option<String>,
    /// Unit, e.g. `m`.
    #[gaeb(path = "QU", format = "text 4", required = "3.1")]
    pub unit: Option<String>,
    /// ISO code of the unit.
    #[gaeb(path = "QU/@ISO", until = "3.1", requires = "unit")]
    pub unit_code: Option<String>,
    /// The supplier has the article in stock (Lagerware).
    #[gaeb(path = "StorageGoods")]
    pub in_stock: Option<YesNo>,
    /// Texts.
    #[gaeb(path = "Description")]
    pub description: Option<Description>,
    /// Comments of the bidder.
    #[gaeb(path = "BidComm", most = "3.1: 1")]
    pub bidder_comments: Vec<Text>,
    /// List price (Bruttopreis).
    #[gaeb(path = "OfferPrice", format = "decimal 10 2")]
    pub list_price: Option<String>,
    /// Net price, which the customer pays (Einkaufspreis).
    #[gaeb(path = "NetPrice", format = "decimal 10 2")]
    pub net_price: Option<String>,
    /// The number of units that the prices are for (Preisbasis), e.g. 100.
    #[gaeb(path = "PriceBasis", format = "decimal 10 2")]
    pub price_basis: Option<String>,
    /// Unit of the price basis, if it is not that of the quantity.
    #[gaeb(path = "AQU")]
    pub price_unit: Option<String>,
    /// Places of delivery, if they differ from that of the order.
    #[gaeb(path = "Address", most = "3.1: 1")]
    pub delivery_addresses: Vec<Address>,
    /// Mode of shipment (Versandart): delivery, collection or drop shipment.
    #[gaeb(path = "ModeOfShipment")]
    pub shipment: Option<String>,
    /// `fixed` if the date of the delivery is fixed (Fixtermin).
    #[gaeb(path = "KindOfDate", values = "fixed")]
    pub delivery_kind: Option<DeliveryKind>,
    /// When to deliver.
    #[gaeb(path = ".")]
    pub delivery: Option<DueDate>,
    /// Discounts and surcharges.
    #[gaeb(path = "PriceModification")]
    pub price_modifications: Vec<PriceModification>,
    /// How the net price was found, e.g. `1` for the list price less the discounts.
    #[gaeb(path = "PriceChara")]
    pub price_source: Option<PriceSource>,
    /// VAT rate in percent.
    #[gaeb(path = "VAT", format = "decimal 5 2")]
    pub vat_percent: Option<String>,
    /// Actual date of the delivery.
    #[gaeb(path = "ProvisionDate", since = "3.2", format = "date")]
    pub actual_delivery_date: Option<String>,
    /// Further values.
    #[gaeb(path = "UserValue")]
    pub user_values: Vec<UserValue>,
    /// Dimensions.
    #[gaeb(path = "Dimension")]
    pub dimensions: Option<Dimensions>,
    /// Weight.
    #[gaeb(path = ".")]
    pub weight: Option<Weight>,
    /// Technical questions are still open (vorbehaltlich der technischen Klärung).
    #[gaeb(path = "TechnClarification")]
    pub needs_clarification: Option<YesNo>,
    /// Number of the item in the purchase order.
    #[gaeb(path = "OrderPosNo", since = "3.2")]
    pub order_item_number: Option<String>,
    /// Country of origin.
    #[gaeb(path = "CountryOfOrigin", since = "3.2")]
    pub country_of_origin: Option<String>,
    /// Cash discounts apply to the item (skontofähig).
    #[gaeb(path = "Discountable", since = "3.2")]
    pub cash_discount_allowed: Option<YesNo>,
    /// The raw materials in the article.
    #[gaeb(path = "MetalResources", since = "3.2", role = "metal")]
    pub raw_materials: Vec<RawMaterialShare>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// How the net price of an article was found (Preiskennzeichen).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PriceSource {
    /// The list price less the discounts.
    #[gaeb(value = "1")]
    ListPrice,
    /// The list price is given, but the discounts cannot be shown.
    #[gaeb(value = "2")]
    HiddenDiscounts,
    /// Neither the list price nor the discounts can be shown.
    #[gaeb(value = "3")]
    NetPriceOnly,
    /// Another text. The schema allows any.
    #[gaeb(other = "3.1..")]
    Other(String),
}

/// Whether an item of an order is an alternative or provisional.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum OrderItemKind {
    /// Normal item.
    #[gaeb(value = "normal")]
    Normal,
    /// Alternative (Alternativposition).
    #[gaeb(value = "alternate")]
    Alternative,
    /// Provisional item (Bedarfsposition).
    #[gaeb(value = "provis")]
    Provisional,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The role of an item of an order.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum OrderItemRole {
    /// A set of articles (Jumbo-Hauptposition).
    #[gaeb(value = "jumbo-main")]
    Set,
    /// An article of a set (Jumbo-Unterposition).
    #[gaeb(value = "jumbo-sub")]
    PartOfSet,
    /// A regular article (Artikel-Hauptposition).
    #[gaeb(value = "articel-main")]
    Article,
    /// A lump sum (Pauschalposition).
    #[gaeb(value = "lump", since = "3.2")]
    LumpSum,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Whether and how an item is delivered.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum DeliveryStatus {
    /// Not delivered.
    #[gaeb(value = "no supply")]
    NotDelivered,
    /// Added by the supplier (Ergänzung).
    #[gaeb(value = "addition")]
    Addition,
    /// Changed by the supplier (Änderung).
    #[gaeb(value = "change")]
    Change,
    /// Replaced by an alternative.
    #[gaeb(value = "alternate")]
    Alternative,
    /// Delivered in part; the rest follows.
    #[gaeb(value = "delivered partly, more follows", since = "3.2")]
    PartlyRestFollows,
    /// Delivered in part; the rest is cancelled.
    #[gaeb(value = "delivered partly, more not applicable", since = "3.2")]
    PartlyRestCancelled,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The ordinal numbers of an article in the bills of quantities of customer and
/// supplier. The other side must not change them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OrderItemReference {
    /// Ordinal number of the customer.
    #[gaeb(path = "3.1: Costumer | Customer")]
    pub customer_number: Option<String>,
    /// Number of the customer's sub-item.
    #[gaeb(
        path = "3.1: CostumerSubNo | CustomerSubNo",
        requires = "customer_number"
    )]
    pub customer_sub_number: Option<String>,
    /// Assignments to the customer's catalogues.
    #[gaeb(
        path = "CustomerCtlgAssign",
        since = "3.3",
        requires = "customer_number"
    )]
    pub customer_assignments: Vec<CatalogueAssignment>,
    /// Ordinal number of the supplier.
    #[gaeb(path = "Supplier")]
    pub supplier_number: Option<String>,
    /// Number of the supplier's sub-item.
    #[gaeb(path = "SupplierSubNo", requires = "supplier_number")]
    pub supplier_sub_number: Option<String>,
    /// Assignments to the supplier's catalogues.
    #[gaeb(
        path = "SupplierCtlgAssign",
        since = "3.3",
        requires = "supplier_number"
    )]
    pub supplier_assignments: Vec<CatalogueAssignment>,
}

/// A value for which GAEB has no field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct UserValue {
    /// Name.
    #[gaeb(path = "Name", required)]
    pub name: Option<String>,
    /// Value.
    #[gaeb(path = "Value")]
    pub value: Option<String>,
}

/// The dimensions of an article.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Dimensions {
    /// Unit of measure.
    #[gaeb(path = "UM", format = "text 3", required)]
    pub unit: Option<String>,
    /// Height.
    #[gaeb(path = "Height", format = "number")]
    pub height: Option<String>,
    /// Width.
    #[gaeb(path = "Width", format = "number")]
    pub width: Option<String>,
    /// Length.
    #[gaeb(path = "Length", format = "number")]
    pub length: Option<String>,
}
