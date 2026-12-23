//! Items, markup items and their quantities and further data.

use bimrails_gaeb_derive::{Gaeb, python};

use super::{
    AdditionalText, Address, Alternative, AlternativeBidStatus, CatalogueAssignment,
    ChangeOrderMark, Description, Price, PriceRange, Text, YesNo,
};

/// An item (Position).
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Item {
    /// Identifier within the file.
    #[gaeb(path = "@ID", key, required, format = "id")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(path = "@RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Index of the reference number: one letter, digit or underscore.
    #[gaeb(path = "@RNoIndex", format = "rno_part", max_len = "1")]
    pub index: Option<String>,
    /// Position among a base and its alternatives.
    #[gaeb(path = ".", forbidden = "84")]
    pub alternative: Option<Alternative>,
    /// What kind of item it is.
    #[gaeb(path = ".")]
    pub flags: ItemFlags,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// The item or performance description the text refers to.
    #[gaeb(path = ".", forbidden = "84")]
    pub text_source: Option<TextSource>,
    /// Provision of plant (Vorhalteleistung).
    #[gaeb(path = ".", since = "3.2", forbidden = "84")]
    pub usage: Option<Usage>,
    /// The quantity is to be determined by the bidder (freie Menge).
    #[gaeb(
        path = "QtyTBD",
        forbidden = "84 | 3.2.. 85",
        excludes = "quantity_splits",
        values = "Yes"
    )]
    pub quantity_to_be_determined: Option<YesNo>,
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
    #[gaeb(path = ".", forbidden = "3.2.. 83")]
    pub price: Option<Price>,
    /// Range of the unit price in a catalogue.
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 83 85 86 87")]
    pub price_range: Option<PriceRange>,
    /// Range of the wage part of the unit price in a catalogue.
    #[gaeb(path = ".", role = "wage", forbidden = "84 | 3.2.. 83 85 86 87")]
    pub wage_range: Option<PriceRange>,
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
    pub bidder_comments: Vec<Text>,
    /// The text is the leading description of the sub-descriptions
    /// (Leitbeschreibung).
    #[gaeb(path = "SumDescr", forbidden = "84", values = "Yes")]
    pub leading_description: Option<YesNo>,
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
    /// Sustainability indicators.
    #[gaeb(path = "Sustainability/Indicator", since = "3.4")]
    pub sustainability: Vec<SustainabilityIndicator>,
}

/// A markup item (Zuschlagsposition): a markup in percent on other items.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MarkupItem {
    /// Identifier within the file.
    #[gaeb(path = "@ID", key, required, format = "id")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(path = "@RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Index of the reference number: one letter, digit or underscore.
    #[gaeb(path = "@RNoIndex", format = "rno_part", max_len = "1")]
    pub index: Option<String>,
    /// Position among a base and its alternatives.
    #[gaeb(path = ".", forbidden = "84")]
    pub alternative: Option<Alternative>,
    /// What kind of item it is.
    #[gaeb(path = ".")]
    pub flags: ItemFlags,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// The item or performance description the text refers to.
    #[gaeb(path = ".", forbidden = "84")]
    pub text_source: Option<TextSource>,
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

/// What kind of item an item or markup item is.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ItemFlags {
    /// Provisional item (Bedarfsposition).
    #[gaeb(path = "Provis", forbidden = "84")]
    pub provisional: Option<Provisional>,
    /// The provisional item is awarded.
    #[gaeb(path = "ProvisAccpt", forbidden = "84 | 3.2.. 83 85")]
    pub provisional_accepted: Option<YesNo>,
    /// Lump sum item (Pauschalposition).
    #[gaeb(path = "LumpSumItem", only = "<Item>", forbidden = "84")]
    pub lump_sum: Option<YesNo>,
    /// The item is dropped.
    #[gaeb(path = "NotAppl", forbidden = "84 | 3.2.. 83 85")]
    pub not_applicable: Option<YesNo>,
    /// The bidder offers no price for the item.
    #[gaeb(
        path = "NotOffered",
        only = "3.2.. <Item>",
        forbidden = "!84",
        values = "Yes"
    )]
    pub not_offered: Option<YesNo>,
    /// Hourly paid work (Stundenlohnarbeiten).
    #[gaeb(path = "HourIt", forbidden = "84")]
    pub hourly: Option<YesNo>,
    /// Key item (Schwerpunktposition).
    #[gaeb(path = "KeyIt", forbidden = "84")]
    pub key: Option<YesNo>,
    /// The bidder is asked for a breakdown of the unit price.
    #[gaeb(path = "UPBkdn", only = "<Item>", forbidden = "84")]
    pub price_breakdown: Option<YesNo>,
    /// Markup items apply to the item.
    #[gaeb(path = "MarkupIt", only = "<Item>", forbidden = "84")]
    pub markup: Option<YesNo>,
}

/// Kind of a provisional item.
#[python]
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

/// The item or performance description that the text of an item refers to.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TextSource {
    /// The text refers to or repeats the other text.
    #[gaeb(path = "RefDescr")]
    pub kind: Option<TextReference>,
    /// The item (Bezugsposition).
    #[gaeb(
        path = "RefRNo/@IDRef",
        refers = "Item MarkupItem",
        format = "idref",
        excludes = "performance_description"
    )]
    pub item: Option<String>,
    /// The performance description.
    #[gaeb(
        path = "RefPerfNo/@IDRef",
        refers = "PerformanceDescription",
        format = "idref"
    )]
    pub performance_description: Option<String>,
}

/// How an item uses another item's text.
#[python]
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

/// Use of provided plant (Vorhalteleistung).
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Usage {
    /// Kind of the provision.
    #[gaeb(path = "HoldOutType", requires = "duration")]
    pub kind: Option<HoldOutKind>,
    /// Duration, in time units.
    #[gaeb(path = "UseDur", digits = "13,2", requires = "kind")]
    pub duration: Option<String>,
    /// Time unit of the duration.
    #[gaeb(path = "UseDurLblTime", requires = "kind")]
    pub duration_unit: Option<TimeUnit>,
    /// The base items of an extension or dismantling item.
    #[gaeb(
        path = "RefBaseItem/@IDRef",
        refers = "Item",
        format = "idref",
        requires = "kind"
    )]
    pub base_items: Vec<String>,
}

/// Kind of the provision of plant.
#[python]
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
#[python]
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
#[python]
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
#[python]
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
#[python]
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
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MarkedQuantity {
    /// The item.
    #[gaeb(path = "RefItem/@IDRef", refers = "Item", required, format = "idref")]
    pub item: Option<String>,
    /// Its quantity or part of it.
    #[gaeb(path = "SubQty", digits = "11,3")]
    pub quantity: Option<String>,
}

/// A sub-description (Unterbeschreibung) of a leading description.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SubDescription {
    /// Number.
    #[gaeb(path = "SubDNo", key, required, format = "integer", range = "1..99")]
    pub number: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub description: Option<Description>,
    /// The bidder has to give the quantity.
    #[gaeb(
        path = "QtySpec",
        forbidden = "84",
        requires = "3.1: quantity",
        excludes = "3.1: quantity_to_be_determined",
        values = "Yes"
    )]
    pub quantity_requested: Option<YesNo>,
    /// The quantity is to be determined by the bidder (freie Menge).
    #[gaeb(
        path = "QtyTBD",
        forbidden = "84",
        requires = "3.1: quantity; 3.2..: quantity_requested",
        values = "Yes"
    )]
    pub quantity_to_be_determined: Option<YesNo>,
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
    #[gaeb(path = ".", forbidden = "3.2.. 83")]
    pub price: Option<Price>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// An offered product.
#[python]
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
#[python]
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
    pub outline: Option<Text>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A cost approach (Kostenansatz) of a catalogue item.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostApproach {
    /// Key of the cost type.
    #[gaeb(path = "@Key", refers = "CostType", required)]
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
#[python]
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
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDeterminationLine {
    /// Row of the quantity takeoff (Aufmaßzeile) in the fixed format of REB
    /// 23.003: 80 characters, the first eleven blank.
    #[gaeb(path = "QTakeoff/@Row", raw, required, format = "takeoff_row")]
    pub takeoff: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A sustainability indicator of an item.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SustainabilityIndicator {
    /// Key of the indicator in the bill.
    #[gaeb(
        path = "@Key",
        refers = "SustainabilityIndicatorInfo",
        required,
        max_len = "50"
    )]
    pub key: Option<String>,
    /// Value.
    #[gaeb(path = "@Value", required = "84", format = "float")]
    pub value: Option<String>,
    /// Unit of measure.
    #[gaeb(path = "@UoM", required = "84")]
    pub unit: Option<String>,
    /// Conversion factor.
    #[gaeb(path = "@ConversionFactor", format = "positive_float")]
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
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct LifeCycleStage {
    /// Key of the stage, e.g. `A1-A3`.
    #[gaeb(path = "@Key", required, max_len = "20")]
    pub key: Option<String>,
    /// Value.
    #[gaeb(path = "@Value", required = "84", format = "float")]
    pub value: Option<String>,
}
