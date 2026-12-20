//! Items, markup items and their texts, prices, quantities and further
//! data.

use bimrails_gaeb_derive::Gaeb;

use super::{
    Acceptance, AdditionalText, Address, AlternativeBidStatus, CatalogueAssignment,
    ChangeOrderStatus, FormattedText, MultilineText, Yes, YesNo,
};

/// An item (Position).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Item {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(attr = "RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Index of the reference number: one letter, digit or underscore.
    #[gaeb(attr = "RNoIndex", format = "rno_part", max_len = "1")]
    pub index: Option<String>,
    /// Group of a base item and its alternatives (Zuordnungszahl).
    #[gaeb(
        path = "ALNGroupNo",
        forbidden = "84",
        format = "integer",
        range = "0..999",
        requires = "alternative_number"
    )]
    pub alternative_group: Option<String>,
    /// Number within the group: 0 for the base item, else the alternative.
    #[gaeb(
        path = "ALNSerNo",
        forbidden = "84",
        format = "integer",
        range = "0..9",
        requires = "alternative_group"
    )]
    pub alternative_number: Option<String>,
    /// Which of the base item and its alternatives is awarded.
    #[gaeb(
        path = "Accepted",
        forbidden = "84 | 3.2.. 83 85",
        requires = "alternative_group"
    )]
    pub accepted: Option<Acceptance>,
    /// Provisional item (Bedarfsposition).
    #[gaeb(path = "Provis", forbidden = "84")]
    pub provisional: Option<Provisional>,
    /// The provisional item is awarded.
    #[gaeb(path = "ProvisAccpt", forbidden = "84 | 3.2.. 83 85")]
    pub provisional_accepted: Option<YesNo>,
    /// Lump sum item (Pauschalposition).
    #[gaeb(path = "LumpSumItem", forbidden = "84")]
    pub lump_sum: Option<YesNo>,
    /// The item is dropped.
    #[gaeb(path = "NotAppl", forbidden = "84 | 3.2.. 83 85")]
    pub not_applicable: Option<YesNo>,
    /// The bidder offers no price for the item.
    #[gaeb(path = "NotOffered", since = "3.2", forbidden = "!84")]
    pub not_offered: Option<Yes>,
    /// Hourly paid work (Stundenlohnarbeiten).
    #[gaeb(path = "HourIt", forbidden = "84")]
    pub hourly: Option<YesNo>,
    /// Key item (Schwerpunktposition).
    #[gaeb(path = "KeyIt", forbidden = "84")]
    pub key: Option<YesNo>,
    /// The bidder is asked for a breakdown of the unit price.
    #[gaeb(path = "UPBkdn", forbidden = "84")]
    pub price_breakdown: Option<YesNo>,
    /// Markup items apply to the item.
    #[gaeb(path = "MarkupIt", forbidden = "84")]
    pub markup: Option<YesNo>,
    /// Number of the change order (Nachtrag).
    #[gaeb(
        path = "CONo",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "0..999",
        requires = "change_order_status"
    )]
    pub change_order_number: Option<String>,
    /// Status of the change order.
    #[gaeb(
        path = "COStatus",
        forbidden = "84 | 3.2.. 85",
        requires = "change_order_number"
    )]
    pub change_order_status: Option<ChangeOrderStatus>,
    /// The text refers to or repeats another item's text.
    #[gaeb(path = "RefDescr", forbidden = "84")]
    pub text_reference: Option<TextReference>,
    /// The item whose text is referred to (Bezugsposition).
    #[gaeb(path = "RefRNo", forbidden = "84", excludes = "referenced_performance")]
    pub referenced_item: Option<Reference>,
    /// The performance description referred to.
    #[gaeb(path = "RefPerfNo", forbidden = "84")]
    pub referenced_performance: Option<Reference>,
    /// Kind of the provision of plant (Vorhalteleistung).
    #[gaeb(
        path = "HoldOutType",
        since = "3.2",
        forbidden = "84",
        requires = "use_duration"
    )]
    pub hold_out: Option<HoldOutKind>,
    /// Duration of the use, in time units.
    #[gaeb(
        path = "UseDur",
        since = "3.2",
        forbidden = "84",
        digits = "13,2",
        requires = "hold_out"
    )]
    pub use_duration: Option<String>,
    /// Time unit of the duration of the use.
    #[gaeb(
        path = "UseDurLblTime",
        since = "3.2",
        forbidden = "84",
        requires = "hold_out"
    )]
    pub use_duration_unit: Option<TimeUnit>,
    /// The base items of an extension or dismantling item.
    #[gaeb(
        path = "RefBaseItem",
        since = "3.2",
        forbidden = "84",
        requires = "hold_out"
    )]
    pub base_items: Vec<Reference>,
    /// The quantity is to be determined by the bidder (freie Menge).
    #[gaeb(
        path = "QtyTBD",
        forbidden = "84 | 3.2.. 85",
        excludes = "quantity_splits"
    )]
    pub quantity_to_be_determined: Option<Yes>,
    /// Quantity.
    #[gaeb(path = "Qty", digits = "11,3")]
    pub quantity: Option<String>,
    /// Parts of the quantity, e.g. per cost group.
    #[gaeb(path = "QtySplit", forbidden = "84", requires = "quantity")]
    pub quantity_splits: Vec<QuantitySplit>,
    /// Predicted quantity.
    #[gaeb(
        path = "PredQty",
        forbidden = "84 | 3.2.. 83 85",
        digits = "11,3",
        excludes = "billed_quantity"
    )]
    pub predicted_quantity: Option<String>,
    /// Billed quantity.
    #[gaeb(
        path = "BillQty",
        forbidden = "84 | 3.2.. 83 85 86 87",
        digits = "11,3"
    )]
    pub billed_quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(
        path = "QU",
        required = "3.2.. 83 85",
        forbidden = "3.2.. 84",
        max_len = "4"
    )]
    pub unit: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Unit price.
    #[gaeb(path = "UP", forbidden = "3.2.. 83", digits = "13,3")]
    pub unit_price: Option<String>,
    /// Unit price for quantities above 110 %.
    #[gaeb(
        path = "UP110",
        forbidden = "84 | 3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub unit_price_above_110: Option<String>,
    /// Unit price component 1.
    #[gaeb(
        path = "UPComp1",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component1: Option<String>,
    /// Unit price component 2.
    #[gaeb(
        path = "UPComp2",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component2: Option<String>,
    /// Unit price component 3.
    #[gaeb(
        path = "UPComp3",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component3: Option<String>,
    /// Unit price component 4.
    #[gaeb(
        path = "UPComp4",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component4: Option<String>,
    /// Unit price component 5.
    #[gaeb(
        path = "UPComp5",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component5: Option<String>,
    /// Unit price component 6.
    #[gaeb(
        path = "UPComp6",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component6: Option<String>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        forbidden = "3.2.. 83",
        digits = "3.1: 5,2 | 9,6",
        requires = "unit_price"
    )]
    pub discount_percent: Option<String>,
    /// Lowest unit price of a catalogue.
    #[gaeb(path = "UPFrom", forbidden = "84 | 3.2.. 83 85 86 87", digits = "13,3")]
    pub unit_price_from: Option<String>,
    /// Mean unit price of a catalogue.
    #[gaeb(path = "UPAvg", forbidden = "84 | 3.2.. 83 85 86 87", digits = "13,3")]
    pub unit_price_average: Option<String>,
    /// Highest unit price of a catalogue.
    #[gaeb(path = "UPTo", forbidden = "84 | 3.2.. 83 85 86 87", digits = "13,3")]
    pub unit_price_to: Option<String>,
    /// Lowest wage part of a catalogue.
    #[gaeb(
        path = "UPWgFrom",
        forbidden = "84 | 3.2.. 83 85 86 87",
        digits = "13,3"
    )]
    pub wage_from: Option<String>,
    /// Mean wage part of a catalogue.
    #[gaeb(
        path = "UPWgAvg",
        forbidden = "84 | 3.2.. 83 85 86 87",
        digits = "13,3"
    )]
    pub wage_average: Option<String>,
    /// Highest wage part of a catalogue.
    #[gaeb(path = "UPWgTo", forbidden = "84 | 3.2.. 83 85 86 87", digits = "13,3")]
    pub wage_to: Option<String>,
    /// Total, after the discount.
    #[gaeb(path = "IT", forbidden = "3.2.. 83", digits = "13,2")]
    pub total: Option<String>,
    /// VAT rate in percent, if not the one above.
    #[gaeb(path = "VAT", digits = "5,2")]
    pub vat: Option<String>,
    /// How the price is meant, only for maintenance.
    #[gaeb(path = "PriceInfo", forbidden = "84 | 3.2.. 83 86 87")]
    pub price_info: Option<PriceInfo>,
    /// Time quantity, in the time unit of the bill.
    #[gaeb(path = "TimeQu", forbidden = "3.2.. 83", digits = "3.4: 13,3 | 13,2")]
    pub time_quantity: Option<String>,
    /// Texts.
    #[gaeb(path = "Description")]
    pub description: Option<Description>,
    /// Comments of the bidder.
    #[gaeb(path = "BidComm", forbidden = "3.2.. 83")]
    pub bidder_comments: Vec<MultilineText>,
    /// The text is the leading description of the sub-descriptions
    /// (Leitbeschreibung).
    #[gaeb(path = "SumDescr", forbidden = "84")]
    pub leading_description: Option<Yes>,
    /// Sub-descriptions (Unterbeschreibungen).
    #[gaeb(path = "SubDescr", requires = "!84: leading_description")]
    pub sub_descriptions: Vec<SubDescription>,
    /// The offered product.
    #[gaeb(path = "Product")]
    pub product: Option<Product>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Cost approaches, only in catalogues.
    #[gaeb(path = "CostApproach", since = "3.2", forbidden = "!80")]
    pub cost_approaches: Vec<CostApproach>,
    /// Quantity determination (Mengenermittlung).
    #[gaeb(path = "QtyDeterm", since = "3.2")]
    pub quantity_determination: Option<QuantityDetermination>,
    /// Sustainability data.
    #[gaeb(path = "Sustainability", since = "3.4")]
    pub sustainability: Option<Sustainability>,
}

/// A markup item (Zuschlagsposition): a markup in percent on other items.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MarkupItem {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(attr = "RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Index of the reference number: one letter, digit or underscore.
    #[gaeb(attr = "RNoIndex", format = "rno_part", max_len = "1")]
    pub index: Option<String>,
    /// Group of a base item and its alternatives (Zuordnungszahl).
    #[gaeb(
        path = "ALNGroupNo",
        forbidden = "84",
        format = "integer",
        range = "0..999",
        requires = "alternative_number"
    )]
    pub alternative_group: Option<String>,
    /// Number within the group: 0 for the base item, else the alternative.
    #[gaeb(
        path = "ALNSerNo",
        forbidden = "84",
        format = "integer",
        range = "0..9",
        requires = "alternative_group"
    )]
    pub alternative_number: Option<String>,
    /// Which of the base item and its alternatives is awarded.
    #[gaeb(
        path = "Accepted",
        forbidden = "84 | 3.2.. 83 85",
        requires = "alternative_group"
    )]
    pub accepted: Option<Acceptance>,
    /// Provisional item (Bedarfsposition).
    #[gaeb(path = "Provis", forbidden = "84")]
    pub provisional: Option<Provisional>,
    /// The provisional item is awarded.
    #[gaeb(path = "ProvisAccpt", forbidden = "84 | 3.2.. 83 85")]
    pub provisional_accepted: Option<YesNo>,
    /// The item is dropped.
    #[gaeb(path = "NotAppl", forbidden = "84 | 3.2.. 83 85")]
    pub not_applicable: Option<YesNo>,
    /// Hourly paid work (Stundenlohnarbeiten).
    #[gaeb(path = "HourIt", forbidden = "84")]
    pub hourly: Option<YesNo>,
    /// Key item (Schwerpunktposition).
    #[gaeb(path = "KeyIt", forbidden = "84")]
    pub key: Option<YesNo>,
    /// Number of the change order (Nachtrag).
    #[gaeb(
        path = "CONo",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "0..999",
        requires = "change_order_status"
    )]
    pub change_order_number: Option<String>,
    /// Status of the change order.
    #[gaeb(
        path = "COStatus",
        forbidden = "84 | 3.2.. 85",
        requires = "change_order_number"
    )]
    pub change_order_status: Option<ChangeOrderStatus>,
    /// The text refers to or repeats another item's text.
    #[gaeb(path = "RefDescr", forbidden = "84")]
    pub text_reference: Option<TextReference>,
    /// The item whose text is referred to (Bezugsposition).
    #[gaeb(path = "RefRNo", forbidden = "84", excludes = "referenced_performance")]
    pub referenced_item: Option<Reference>,
    /// The performance description referred to.
    #[gaeb(path = "RefPerfNo", forbidden = "84")]
    pub referenced_performance: Option<Reference>,
    /// Which items the markup applies to.
    #[gaeb(path = "MarkupType", required = "!84", forbidden = "84")]
    pub kind: Option<MarkupKind>,
    /// The quantities of the items the markup applies to.
    #[gaeb(path = "MarkupSubQty", forbidden = "84")]
    pub marked_quantities: Vec<MarkedQuantity>,
    /// Sum of the totals of the items the markup applies to.
    #[gaeb(
        path = "ITMarkup",
        required = "3.2.. 86",
        forbidden = "3.2.. 83",
        digits = "13,2"
    )]
    pub marked_total: Option<String>,
    /// Markup in percent.
    #[gaeb(
        path = "Markup",
        required = "3.2.. 86",
        forbidden = "3.2.. 83",
        digits = "3.1: 5,2 | 9,6"
    )]
    pub markup: Option<String>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        forbidden = "3.2.. 83",
        digits = "3.1: 5,2 | 9,6"
    )]
    pub discount_percent: Option<String>,
    /// Total, after the discount.
    #[gaeb(
        path = "IT",
        required = "3.2.. 87",
        forbidden = "3.2.. 83",
        digits = "13,2"
    )]
    pub total: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub description: Option<Description>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
}

/// A reference to an element of the document by its identifier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Reference {
    /// Identifier of the element referred to.
    #[gaeb(attr = "IDRef", required, format = "idref")]
    pub id: Option<String>,
}

/// Kind of a provisional item.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Provisional {
    /// Counted in the total.
    #[gaeb(value = "WithTotal")]
    WithTotal,
    /// Not counted in the total.
    #[gaeb(value = "WithoutTotal")]
    WithoutTotal,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// How an item uses another item's text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TextReference {
    /// Refers to it (Bezugsbeschreibung).
    #[gaeb(value = "Ref")]
    Reference,
    /// Repeats it (Wiederholungsbeschreibung).
    #[gaeb(value = "Rep")]
    Repetition,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Kind of the provision of plant.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum HoldOutKind {
    /// Base period (Grundeinsatz).
    #[gaeb(value = "BaseUseItem")]
    Base,
    /// Extension (Verlängerung).
    #[gaeb(value = "ExtUseItem")]
    Extension,
    /// Rent (Vermietung).
    #[gaeb(value = "RentUseItem")]
    Rent,
    /// Dismantling (Abbau).
    #[gaeb(value = "DismantleUseItem", since = "3.4")]
    Dismantling,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A time unit.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TimeUnit {
    /// Minute.
    #[gaeb(value = "minute")]
    Minute,
    /// Hour.
    #[gaeb(value = "hour")]
    Hour,
    /// Day.
    #[gaeb(value = "day")]
    Day,
    /// Week.
    #[gaeb(value = "week")]
    Week,
    /// Month.
    #[gaeb(value = "month")]
    Month,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// How the price of a maintenance item is meant.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PriceInfo {
    /// Approximately.
    #[gaeb(value = "approx")]
    Approximately,
    /// Lump sum.
    #[gaeb(value = "lump")]
    LumpSum,
    /// By scope.
    #[gaeb(value = "scope")]
    Scope,
    /// Up to.
    #[gaeb(value = "to")]
    UpTo,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Which items a markup applies to.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum MarkupKind {
    /// All items of the category.
    #[gaeb(value = "AllInCat")]
    AllInCategory,
    /// The items marked for markups.
    #[gaeb(value = "IdentAsMark")]
    Marked,
    /// The items listed in the marked quantities.
    #[gaeb(value = "ListInSubQty")]
    Listed,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A part of the quantity of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantitySplit {
    /// The part in percent.
    #[gaeb(
        path = "QtyPcnt",
        digits = "3.1: 5,2 | 9,6",
        excludes = "quantity",
        either = "quantity"
    )]
    pub percent: Option<String>,
    /// The part as quantity.
    #[gaeb(path = "Qty", digits = "11,3")]
    pub quantity: Option<String>,
    /// What the part is assigned to.
    #[gaeb(path = "CtlgAssign", required = "..3.2")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// The quantity of an item that a markup applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MarkedQuantity {
    /// The item.
    #[gaeb(path = "RefItem", required)]
    pub item: Option<Reference>,
    /// Its quantity or part of it.
    #[gaeb(path = "SubQty", digits = "11,3")]
    pub quantity: Option<String>,
}

/// A sub-description (Unterbeschreibung) of a leading description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SubDescription {
    /// Number.
    #[gaeb(path = "SubDNo", required, format = "integer", range = "1..99")]
    pub number: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub description: Option<Description>,
    /// The bidder has to give the quantity.
    #[gaeb(
        path = "QtySpec",
        forbidden = "84",
        requires = "3.1: quantity",
        excludes = "3.1: quantity_to_be_determined"
    )]
    pub quantity_requested: Option<Yes>,
    /// The quantity is to be determined by the bidder (freie Menge).
    #[gaeb(
        path = "QtyTBD",
        forbidden = "84",
        requires = "3.1: quantity; 3.2..: quantity_requested"
    )]
    pub quantity_to_be_determined: Option<Yes>,
    /// Quantity.
    #[gaeb(
        path = "Qty",
        digits = "11,3",
        requires = "3.1 !84: quantity_requested|quantity_to_be_determined"
    )]
    pub quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(
        path = "QU",
        forbidden = "3.2.. 84",
        max_len = "4",
        requires = "!84: quantity"
    )]
    pub unit: Option<String>,
    /// The bidder has to give the unit price.
    #[gaeb(path = "UPSpec", forbidden = "84")]
    pub unit_price_requested: Option<YesNo>,
    /// The bidder is asked for a breakdown of the unit price.
    #[gaeb(path = "UPBkdn", forbidden = "84")]
    pub price_breakdown: Option<YesNo>,
    /// Unit price.
    #[gaeb(path = "UP", forbidden = "3.2.. 83", digits = "13,3")]
    pub unit_price: Option<String>,
    /// Unit price component 1.
    #[gaeb(
        path = "UPComp1",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component1: Option<String>,
    /// Unit price component 2.
    #[gaeb(
        path = "UPComp2",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component2: Option<String>,
    /// Unit price component 3.
    #[gaeb(
        path = "UPComp3",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component3: Option<String>,
    /// Unit price component 4.
    #[gaeb(
        path = "UPComp4",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component4: Option<String>,
    /// Unit price component 5.
    #[gaeb(
        path = "UPComp5",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component5: Option<String>,
    /// Unit price component 6.
    #[gaeb(
        path = "UPComp6",
        forbidden = "3.2.. 83",
        digits = "13,3",
        requires = "unit_price"
    )]
    pub component6: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// An offered product.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Product {
    /// Address of the manufacturer.
    #[gaeb(path = "Address")]
    pub manufacturer: Option<Address>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
    /// The articles.
    #[gaeb(path = "Article", required)]
    pub articles: Vec<Article>,
}

/// An article of a product.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Article {
    /// Brand or series.
    #[gaeb(path = "Brand", max_len = "60")]
    pub brand: Option<String>,
    /// Article number.
    #[gaeb(path = "ArtNo", max_len = "15")]
    pub number: Option<String>,
    /// Quantity.
    #[gaeb(path = "Qty", digits = "11,3")]
    pub quantity: Option<String>,
    /// Unit.
    #[gaeb(path = "QU", max_len = "4")]
    pub unit: Option<String>,
    /// Short description.
    #[gaeb(path = "ArtOutline", required = "3.1")]
    pub outline: Option<MultilineText>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A cost approach (Kostenansatz) of a catalogue item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostApproach {
    /// Key of the cost type.
    #[gaeb(attr = "Key", required)]
    pub cost_type: Option<String>,
    /// Quantity.
    #[gaeb(path = "CostApproachQty", required, digits = "13,3")]
    pub quantity: Option<String>,
    /// Unit, if not the one of the cost type.
    #[gaeb(path = "CostApproachQU", max_len = "4")]
    pub unit: Option<String>,
    /// Performance, a divisor of the value.
    #[gaeb(path = "Performance", digits = "13,3")]
    pub performance: Option<String>,
    /// Value in the currency of the bill.
    #[gaeb(path = "Value", required, digits = "13,3")]
    pub value: Option<String>,
}

/// The quantity determination of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDetermination {
    /// The determined quantity.
    #[gaeb(path = "Qty", digits = "11,3")]
    pub quantity: Option<String>,
    /// The lines of the determination.
    #[gaeb(path = "QDetermItem")]
    pub lines: Vec<QuantityDeterminationLine>,
}

/// A line of a quantity determination.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDeterminationLine {
    /// The line of the quantity takeoff.
    #[gaeb(path = "QTakeoff")]
    pub takeoff: Takeoff,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A line of a quantity takeoff (Aufmaßzeile) in the fixed format of REB
/// 23.003.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Takeoff {
    /// The line: 80 characters, the first eleven blank.
    #[gaeb(attr = "Row", raw, required, format = "takeoff_row")]
    pub row: Option<String>,
}

/// Sustainability data of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Sustainability {
    /// The indicators.
    #[gaeb(path = "Indicator", required)]
    pub indicators: Vec<SustainabilityIndicator>,
}

/// A sustainability indicator of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SustainabilityIndicator {
    /// Key of the indicator in the bill.
    #[gaeb(attr = "Key", required, max_len = "50")]
    pub key: Option<String>,
    /// Value.
    #[gaeb(attr = "Value", required = "84", format = "float")]
    pub value: Option<String>,
    /// Unit of measure.
    #[gaeb(attr = "UoM", required = "84")]
    pub unit: Option<String>,
    /// Conversion factor.
    #[gaeb(attr = "ConversionFactor", format = "float")]
    pub conversion_factor: Option<String>,
    /// Source, e.g. a URL.
    #[gaeb(path = "Source")]
    pub source: Option<String>,
    /// Comment.
    #[gaeb(path = "Comment")]
    pub comment: Option<String>,
    /// Values per stage of the life cycle.
    #[gaeb(path = "Stage")]
    pub stages: Vec<LifeCycleStage>,
}

/// The value of an indicator in one stage of the life cycle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct LifeCycleStage {
    /// Key of the stage, e.g. `A1-A3`.
    #[gaeb(attr = "Key", required, max_len = "20")]
    pub key: Option<String>,
    /// Value.
    #[gaeb(attr = "Value", required = "84", format = "float")]
    pub value: Option<String>,
}

/// The texts of an item, markup item, remark or sub-description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Description {
    /// Identifier.
    #[gaeb(attr = "ID", since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Key of the standard text library STLB-Bau.
    #[gaeb(path = "STLBBau", forbidden = "84", excludes = "standard_number")]
    pub stlb_bau: Option<StlbBau>,
    /// Number of the standard text (Standardleistungsnummer).
    #[gaeb(path = "StLNo", forbidden = "84")]
    pub standard_number: Option<StandardNumber>,
    /// Number in the catalogue the text comes from.
    #[gaeb(path = "WICNo", forbidden = "84", max_len = "40")]
    pub catalogue_number: Option<String>,
    /// Short and long text, or short text only.
    #[gaeb(one_of, required = "3.1 | 83 84 85 86 87")]
    pub text: Option<DescriptionText>,
    /// Comment for the submission.
    #[gaeb(
        path = "SubmissionComment",
        since = "3.2",
        forbidden = "83 84 85 86 87"
    )]
    pub submission_comment: Option<MultilineText>,
}

/// The texts of a performance description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PerformanceText {
    /// The texts.
    #[gaeb(flatten)]
    pub description: Description,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// Key of a text of the standard text library STLB-Bau.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbBau {
    /// Catalogue and group of the work.
    #[gaeb(path = "STLBBauCtlg")]
    pub catalogue: StlbCatalogue,
    /// The chosen characteristics.
    #[gaeb(path = "STLBBauID")]
    pub characteristics: Vec<StlbCharacteristic>,
}

/// Catalogue and group of an STLB-Bau text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbCatalogue {
    /// Name of the catalogue.
    #[gaeb(path = "CtlgName", required, max_len = "10")]
    pub name: Option<String>,
    /// Version of the catalogue, e.g. `2024-04`.
    #[gaeb(path = "VersDate", format = "year_month")]
    pub version: Option<String>,
    /// Work category (Leistungsbereich).
    #[gaeb(path = "WCtg", max_len = "3")]
    pub work_category: Option<String>,
    /// Identifier of the group.
    #[gaeb(path = "Group", required, format = "integer")]
    pub group: Option<String>,
    /// Cost group.
    #[gaeb(path = "CostGrp", max_len = "20")]
    pub cost_group: Option<String>,
}

/// A characteristic of an STLB-Bau text and its chosen value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbCharacteristic {
    /// Identifier of the characteristic.
    #[gaeb(path = "ArtChrIdent", required, format = "integer")]
    pub characteristic: Option<String>,
    /// Index of the characteristic; not for text complements.
    #[gaeb(path = "ArtChIdx", format = "integer")]
    pub index: Option<String>,
    /// Identifier of the value; not for text complements.
    #[gaeb(path = "ChVIdent", format = "integer")]
    pub value: Option<String>,
    /// The characteristic is part of the short text.
    #[gaeb(path = "OutlTextPart")]
    pub in_outline: Option<Yes>,
}

/// Number of a standard text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StandardNumber {
    /// The number: up to 17 digits.
    #[gaeb(text, format = "numeric", max_len = "17")]
    pub number: String,
    /// The library of the text.
    #[gaeb(attr = "Type")]
    pub library: Option<StandardLibrary>,
}

/// Library of a standard text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum StandardLibrary {
    /// Standardleistungsbuch.
    #[gaeb(value = "StLB")]
    StLB,
    /// Standardleistungskatalog.
    #[gaeb(value = "StLK")]
    StLK,
    /// STLB-Bau for time contracts.
    #[gaeb(value = "STLB-BauZ")]
    StlbBauZ,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Short and long text, or short text only.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(one_of)]
pub enum DescriptionText {
    /// Short and long text.
    #[gaeb(path = "CompleteText")]
    Complete(CompleteText),
    /// Short text only.
    #[gaeb(path = "OutlineText", forbidden = "84")]
    Outline(OutlineText),
}

/// Short and long text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CompleteText {
    /// Text of the standard text library A.
    #[gaeb(path = "ComplTSA", forbidden = "84")]
    pub standard_text_a: Option<YesNo>,
    /// Text of the standard text library B.
    #[gaeb(path = "ComplTSB", forbidden = "84")]
    pub standard_text_b: Option<YesNo>,
    /// Long text.
    #[gaeb(path = "DetailTxt", required)]
    pub detail: Option<DetailText>,
    /// Short text.
    #[gaeb(path = "OutlineText", forbidden = "84")]
    pub outline: Option<OutlineText>,
}

/// Short text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OutlineText {
    /// Text of the standard text library A.
    #[gaeb(path = "OutlTSA")]
    pub standard_text_a: Option<YesNo>,
    /// The short text.
    #[gaeb(path = "OutlTxt", required)]
    pub text: Option<OutlineBody>,
}

/// Content of a short text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OutlineBody {
    /// Style sheet.
    #[gaeb(path = "Style", since = "3.2")]
    pub style_sheet: Option<StyleSheet>,
    /// Lines and text complements, in order.
    #[gaeb(children)]
    pub content: Vec<OutlineContent>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
}

/// Part of a short text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum OutlineContent {
    /// Text.
    #[gaeb(name = "TextOutlTxt")]
    Text(MultilineText),
    /// Text complement.
    #[gaeb(name = "TextComplement")]
    Complement(TextComplement),
}

/// Long text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct DetailText {
    /// Style sheet.
    #[gaeb(path = "Style", since = "3.2", forbidden = "3.2 84")]
    pub style_sheet: Option<StyleSheet>,
    /// Texts, text complements and attachments, in order.
    #[gaeb(children)]
    pub content: Vec<DetailContent>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
}

/// Part of a long text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum DetailContent {
    /// Formatted text.
    #[gaeb(name = "Text", forbidden = "..3.2 84")]
    Text(FormattedText<TextComplement>),
    /// Text complement.
    #[gaeb(name = "TextComplement")]
    Complement(TextComplement),
    /// Name of an attached file.
    #[gaeb(name = "attachment", forbidden = "84")]
    Attachment(String),
}

/// A style sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StyleSheet {
    /// The style sheet.
    #[gaeb(text, raw)]
    pub content: String,
    /// Its type.
    #[gaeb(attr = "type")]
    pub kind: Option<StyleSheetKind>,
}

/// Type of a style sheet.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum StyleSheetKind {
    /// CSS.
    #[gaeb(value = "text/css")]
    Css,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A part of a text to be completed by the client or the bidder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(name = "TextComplement")]
pub struct TextComplement {
    /// Text before the complement.
    #[gaeb(path = "ComplCaption", required = "3.1 !84", forbidden = "84")]
    pub caption: Option<MultilineText>,
    /// The complement as a number.
    #[gaeb(one_of)]
    pub value: Option<ComplementValue>,
    /// The complement.
    #[gaeb(path = "ComplBody", required)]
    pub body: Option<MultilineText>,
    /// Text after the complement.
    #[gaeb(path = "ComplTail", required = "3.1 !84", forbidden = "84")]
    pub tail: Option<MultilineText>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Identifier.
    #[gaeb(attr = "ID", since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Number of the mark in the text.
    #[gaeb(attr = "MarkLbl", required, format = "integer")]
    pub mark: Option<String>,
    /// Who completes it.
    #[gaeb(attr = "Kind", required)]
    pub kind: Option<ComplementKind>,
    /// Not completed.
    #[gaeb(attr = "Empty")]
    pub empty: Option<Yes>,
    /// Identifier of the STLB-Bau characteristic.
    #[gaeb(attr = "ArtChrIdent", format = "integer")]
    pub characteristic: Option<String>,
}

/// The value of a text complement as a number.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(one_of)]
pub enum ComplementValue {
    /// A decimal number.
    #[gaeb(path = "ComplBodyDec")]
    Decimal(DecimalValue),
    /// An integer.
    #[gaeb(path = "ComplBodyInt")]
    Integer(IntegerValue),
}

/// A decimal number in the attribute `Value`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct DecimalValue {
    /// The number.
    #[gaeb(attr = "Value", format = "decimal")]
    pub value: Option<String>,
}

/// An integer in the attribute `Value`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct IntegerValue {
    /// The number.
    #[gaeb(attr = "Value", format = "integer")]
    pub value: Option<String>,
}

/// Who completes a text complement.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ComplementKind {
    /// The bidder.
    #[gaeb(value = "Bidder")]
    Bidder,
    /// The client.
    #[gaeb(value = "Owner")]
    Owner,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
