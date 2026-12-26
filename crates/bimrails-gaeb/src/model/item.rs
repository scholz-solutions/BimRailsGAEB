//! Items and markup items, with their quantities and other details.

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, Address, Alternative, AlternativeBidStatus, AuditNote, CatalogueAssignment,
    ChangeOrderMark, Description, Price, PriceRange, Text, YesNo,
};
use crate::calc::{Amount, Computed};

/// An item (Position).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "31: id number index catalogue_assignments quantity_determination | <Hourly>: id number index flags quantity predicted_quantity unit price total description catalogue_assignments | Z: id number index quantity predicted_quantity unit catalogue_assignments price description markup_requested markup"
)]
pub struct Item {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the ordinal number for this item.
    #[gaeb(path = "@RNoPart", format = "part 14", required)]
    pub number: Option<String>,
    /// Index of the ordinal number: one letter, digit or underscore.
    #[gaeb(path = "@RNoIndex", format = "part 1")]
    pub index: Option<String>,
    /// Full ordinal number, such as `01.02.0010` or, with an index, `01.02.0010.A`. It
    /// joins the numbers of the categories above and the own one. `None` without an own
    /// number. Not in the XML.
    #[gaeb()]
    pub full_number: Computed<Option<String>>,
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
        forbidden = "84 | 3.2.. 85 89",
        excludes = "quantity_splits; 3.2.. 83: quantity",
        values = "Yes"
    )]
    pub quantity_to_be_determined: Option<YesNo>,
    /// Quantity.
    #[gaeb(
        path = "Qty",
        forbidden = "89 83Z 84Z 86ZR",
        format = "decimal 11 3",
        required = "86ZE"
    )]
    pub quantity: Option<String>,
    /// Parts of the quantity, e.g. per cost group.
    #[gaeb(path = "QtySplit", forbidden = "84 89", requires = "quantity")]
    pub quantity_splits: Vec<QuantitySplit>,
    /// Predicted quantity.
    #[gaeb(
        path = "PredQty",
        forbidden = "84 86ZE | Z <Item> | 3.2.. 83 85 89 !83Z",
        excludes = "billed_quantity; <Hourly>: quantity",
        format = "decimal 11 3",
        required = "Z"
    )]
    pub predicted_quantity: Option<String>,
    /// Quantity in an invoice (Rechnungsmenge).
    #[gaeb(
        path = "BillQty",
        forbidden = "84 | 3.2.. 83 85 86 87",
        format = "decimal 11 3",
        required = "89"
    )]
    pub billed_quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(
        path = "QU",
        forbidden = "3.2.. 84 86ZE",
        values = "<Hourly>: h",
        format = "text 4",
        required = "Z | 3.2.. 83 85 89"
    )]
    pub unit: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84 86ZE | 3.2 31 | <Hourly> ..3.2")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Unit price.
    #[gaeb(
        path = ".",
        forbidden = "3.2.. 83 !83Z | 83Z <Hourly> | 84Z <Item> | 86ZE",
        required = "Z",
        expected = "84 !+not_offered !+not_applicable"
    )]
    pub price: Option<Price>,
    /// Range of the unit price in a catalogue.
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 83 85 86 87 89")]
    pub price_range: Option<PriceRange>,
    /// Range of the wage part of the unit price in a catalogue.
    #[gaeb(path = ".", role = "wage", forbidden = "84 | 3.2.. 83 85 86 87 89")]
    pub wage_range: Option<PriceRange>,
    /// Total after the discount and the markup of a time contract; `None` if the item
    /// does not count, or if its price or quantity is missing or not a number.
    #[gaeb(
        path = "IT",
        before = "<Hourly>: CtlgAssign",
        forbidden = "3.2.. 83",
        required = "89"
    )]
    pub total: Computed<Option<Amount>>,
    /// VAT rate in percent, if it differs from that of the category or bill.
    #[gaeb(path = "VAT", format = "decimal 5 2")]
    pub vat_percent: Option<String>,
    /// How the price is meant, only for maintenance.
    #[gaeb(path = "PriceInfo", forbidden = "84 | 3.2.. 83 86 87")]
    pub price_info: Option<PriceInfo>,
    /// Time quantity, in the time unit of the bill.
    #[gaeb(
        path = "TimeQu",
        forbidden = "3.2.. 83",
        format = "3.4: decimal 13 3 | decimal 13 2"
    )]
    pub time_quantity: Option<String>,
    /// Texts.
    #[gaeb(
        path = "Description",
        forbidden = "84Z",
        before = "<Hourly>: CtlgAssign",
        required = "Z | 89"
    )]
    pub description: Option<Description>,
    /// Comments of the bidder.
    #[gaeb(path = "BidComm", forbidden = "3.2.. 83 89")]
    pub bidder_comments: Vec<Text>,
    /// The text is the leading description of the sub-descriptions
    /// (Leitbeschreibung).
    #[gaeb(path = "SumDescr", forbidden = "84", values = "Yes")]
    pub leading_description: Option<YesNo>,
    /// Sub-descriptions (Unterbeschreibungen).
    #[gaeb(path = "SubDescr", requires = "!84 !89: leading_description")]
    pub sub_descriptions: Vec<SubDescription>,
    /// The offered product.
    #[gaeb(path = "Product")]
    pub product: Option<Product>,
    /// Results of the audit of an invoice.
    #[gaeb(path = "CheckNote", only = "89")]
    pub audit_notes: Vec<AuditNote>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83 89")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Cost approaches, only in the phases 50 to 52 and 80.
    #[gaeb(path = "CostApproach", since = "3.2", forbidden = "!50 !51 !52 !80")]
    pub cost_approaches: Vec<CostApproach>,
    /// Quantity determination (Mengenermittlung).
    #[gaeb(
        path = "QtyDeterm",
        before = "31: CtlgAssign",
        since = "3.2",
        forbidden = "50 51 52"
    )]
    pub quantity_determination: Option<QuantityDetermination>,
    /// Sustainability indicators.
    #[gaeb(path = "Sustainability/Indicator", since = "3.4", forbidden = "89")]
    pub sustainability: Vec<SustainabilityIndicator>,
    /// Bidders are asked for a markup or markdown on the given unit price.
    #[gaeb(path = "BidUpDownReq", only = "83Z", required)]
    pub markup_requested: Option<YesNo>,
    /// Markup or markdown (Aufgebot, Abgebot) of the bidder on the unit price, in
    /// percent. If it is missing or zero, that of the category applies.
    #[gaeb(
        path = "BidUpDownPct",
        only = "84Z 86ZR",
        format = "decimal 9 6",
        required = "84Z"
    )]
    pub markup: Option<String>,
}

/// A markup item (Zuschlagsposition): a markup in percent on other items.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "<ClientMarkup> <ContractorMarkup>: id number index items markup description catalogue_assignments"
)]
pub struct MarkupItem {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the ordinal number for this item.
    #[gaeb(path = "@RNoPart", format = "part 14", required)]
    pub number: Option<String>,
    /// Index of the ordinal number: one letter, digit or underscore.
    #[gaeb(path = "@RNoIndex", format = "part 1")]
    pub index: Option<String>,
    /// Full ordinal number, such as `01.02.0010` or, with an index, `01.02.0010.A`. It
    /// joins the numbers of the categories above and the own one. `None` without an own
    /// number. Not in the XML.
    #[gaeb()]
    pub full_number: Computed<Option<String>>,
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
    /// Identifiers of the items the markup applies to, only for master
    /// agreements.
    #[gaeb(
        path = "RefItem/@IDRef",
        only = "<ClientMarkup> <ContractorMarkup>",
        forbidden = "83Z 84Z 86ZR",
        format = "reference",
        required = "86ZE"
    )]
    pub items: Vec<String>,
    /// Which items the markup applies to.
    #[gaeb(path = "MarkupType", forbidden = "84", required = "!50 !51 !52")]
    pub kind: Option<MarkupKind>,
    /// The quantities of the items the markup applies to.
    #[gaeb(path = "MarkupSubQty", forbidden = "84")]
    pub marked_quantities: Vec<MarkedQuantity>,
    /// Sum of the totals of the items the markup applies to.
    #[gaeb(path = "ITMarkup", forbidden = "3.2.. 83", required = "3.2.. 86 89")]
    pub marked_total: Computed<Option<Amount>>,
    /// Markup in percent.
    #[gaeb(
        path = "Markup",
        forbidden = "3.2.. 83 !83Z | 83Z <ContractorMarkup> | 86ZE",
        format = "3.1: decimal 5 2 | decimal 9 6",
        required = "3.2.. 86 89 | Z",
        expected = "84 !+not_applicable"
    )]
    pub markup: Option<String>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        forbidden = "3.2.. 83",
        format = "3.1: decimal 5 2 | decimal 9 6"
    )]
    pub discount_percent: Option<String>,
    /// Total after the discount.
    #[gaeb(path = "IT", forbidden = "3.2.. 83", required = "3.2.. 87 89")]
    pub total: Computed<Option<Amount>>,
    /// Texts.
    #[gaeb(
        path = "Description",
        forbidden = "84Z",
        required = "!84 <MarkupItem> | Z"
    )]
    pub description: Option<Description>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84 86ZE")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Results of the audit of an invoice.
    #[gaeb(path = "CheckNote", only = "89")]
    pub audit_notes: Vec<AuditNote>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83 89")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
}

/// Material that is paid by its cost (Materialposition).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MaterialItem {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the ordinal number for this item.
    #[gaeb(path = "@RNoPart", format = "part 14", required)]
    pub number: Option<String>,
    /// Index of the ordinal number: one letter, digit or underscore.
    #[gaeb(path = "@RNoIndex", format = "part 1")]
    pub index: Option<String>,
    /// Full ordinal number, such as `01.02.0010` or, with an index, `01.02.0010.A`. It
    /// joins the numbers of the categories above and the own one. `None` without an own
    /// number. Not in the XML.
    #[gaeb()]
    pub full_number: Computed<Option<String>>,
    /// The total that the client expects.
    #[gaeb(
        path = "PredIT",
        forbidden = "84Z",
        format = "decimal 13 2",
        required = "Z"
    )]
    pub predicted_total: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", forbidden = "84Z", required = "Z")]
    pub description: Option<Description>,
    /// Markup or markdown (Aufgebot, Abgebot) of the bidder in percent.
    #[gaeb(
        path = "BidUpDownPct",
        forbidden = "83Z 86ZE",
        format = "decimal 9 6",
        required = "Z"
    )]
    pub markup: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84Z 86ZE")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// Flags that say what kind of item it is. Several can apply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(fields = "<Hourly>: marked")]
pub struct ItemFlags {
    /// Provisional item (Bedarfsposition).
    #[gaeb(path = "Provis", forbidden = "84")]
    pub provisional: Option<Provisional>,
    /// The provisional item is awarded.
    #[gaeb(path = "ProvisAccpt", forbidden = "84 | 3.2.. 83 85")]
    pub provisional_awarded: Option<YesNo>,
    /// Lump sum item (Pauschalposition).
    #[gaeb(path = "LumpSumItem", only = "<Item> <item>", forbidden = "84")]
    pub lump_sum: Option<YesNo>,
    /// The item is dropped.
    #[gaeb(path = "NotAppl", forbidden = "84 | 3.2.. 83 85 89")]
    pub not_applicable: Option<YesNo>,
    /// The bidder offers no price for the item.
    #[gaeb(
        path = "NotOffered",
        only = "3.2.. <Item> <item>",
        forbidden = "!84",
        values = "Yes"
    )]
    pub not_offered: Option<YesNo>,
    /// Hourly paid work (Stundenlohnarbeiten).
    #[gaeb(path = "HourIt", forbidden = "84")]
    pub hourly: Option<YesNo>,
    /// Key item (Schwerpunktposition).
    #[gaeb(path = "KeyIt", forbidden = "84")]
    pub key_item: Option<YesNo>,
    /// The bidder is asked for a breakdown of the unit price.
    #[gaeb(path = "UPBkdn", only = "<Item> <item>", forbidden = "84")]
    pub price_breakdown_requested: Option<YesNo>,
    /// Markup items apply to the item.
    #[gaeb(path = "MarkupIt", only = "<Item> <item> <Hourly>", forbidden = "84")]
    pub marked: Option<YesNo>,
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The item or performance description that the text of an item refers to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TextSource {
    /// Whether others refer to the text, or it refers to another one.
    #[gaeb(path = "RefDescr")]
    pub kind: Option<TextReference>,
    /// The item (Bezugsposition).
    #[gaeb(
        path = "RefRNo/@IDRef",
        excludes = "performance_description",
        format = "reference"
    )]
    pub item: Option<String>,
    /// The performance description.
    #[gaeb(path = "RefPerfNo/@IDRef", format = "reference")]
    pub performance_description: Option<String>,
}

/// Whether other items share the text of an item, or the item shares that of another.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TextReference {
    /// It has the full text, to which others refer (Bezugsbeschreibung).
    #[gaeb(value = "Ref")]
    Reference,
    /// It refers to the text of another item (Wiederholungsbeschreibung).
    #[gaeb(value = "Rep")]
    Repetition,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Use of provided plant (Vorhalteleistung).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Usage {
    /// Kind of the provision.
    #[gaeb(path = "HoldOutType", requires = "duration")]
    pub kind: Option<UsageKind>,
    /// Duration, in time units.
    #[gaeb(path = "UseDur", requires = "duration_unit", format = "decimal 13 2")]
    pub duration: Option<String>,
    /// Time unit of the duration.
    #[gaeb(path = "UseDurLblTime", requires = "kind")]
    pub duration_unit: Option<TimeUnit>,
    /// The base items of an extension or dismantling item.
    #[gaeb(path = "RefBaseItem/@IDRef", requires = "kind", format = "reference")]
    pub base_items: Vec<String>,
}

/// Kind of the provision of plant.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum UsageKind {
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Which items a markup applies to.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum MarkupKind {
    /// All items before it in the category.
    #[gaeb(value = "AllInCat")]
    AllInCategory,
    /// The marked items since the previous markup item.
    #[gaeb(value = "IdentAsMark")]
    Marked,
    /// The items listed in the marked quantities.
    #[gaeb(value = "ListInSubQty")]
    Listed,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A part of the quantity of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantitySplit {
    /// The part in percent.
    #[gaeb(
        path = "QtyPcnt",
        excludes = "quantity",
        format = "3.1: decimal 5 2 | decimal 9 6",
        required = "!+quantity"
    )]
    pub percent: Option<String>,
    /// The part as quantity.
    #[gaeb(path = "Qty", format = "decimal 11 3")]
    pub quantity: Option<String>,
    /// What the part is assigned to.
    #[gaeb(path = "CtlgAssign", required = "..3.2")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// The quantity of an item that a markup applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MarkedQuantity {
    /// The item.
    #[gaeb(path = "RefItem/@IDRef", format = "reference", required)]
    pub item: Option<String>,
    /// Its quantity or part of it.
    #[gaeb(path = "SubQty", format = "decimal 11 3")]
    pub quantity: Option<String>,
}

/// A sub-description (Unterbeschreibung) of a leading description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SubDescription {
    /// Number.
    #[gaeb(path = "SubDNo", format = "range 1 99", required)]
    pub number: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84 !89")]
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
        requires = "3.1 !84: quantity_requested|quantity_to_be_determined",
        format = "decimal 11 3"
    )]
    pub quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(
        path = "QU",
        forbidden = "3.2.. 84",
        requires = "!84: quantity",
        format = "text 4"
    )]
    pub unit: Option<String>,
    /// The bidder has to give the unit price.
    #[gaeb(path = "UPSpec", forbidden = "84")]
    pub unit_price_requested: Option<YesNo>,
    /// The bidder is asked for a breakdown of the unit price.
    #[gaeb(path = "UPBkdn", forbidden = "84")]
    pub price_breakdown_requested: Option<YesNo>,
    /// Unit price.
    #[gaeb(path = ".", forbidden = "3.2.. 83")]
    pub price: Option<Price>,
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
    #[gaeb(path = "Brand", format = "text 60")]
    pub brand: Option<String>,
    /// Article number.
    #[gaeb(path = "ArtNo", format = "text 15")]
    pub number: Option<String>,
    /// Quantity.
    #[gaeb(path = "Qty", format = "decimal 11 3")]
    pub quantity: Option<String>,
    /// Unit.
    #[gaeb(path = "QU", format = "text 4")]
    pub unit: Option<String>,
    /// Short description.
    #[gaeb(path = "ArtOutline", required = "3.1")]
    pub outline: Option<Text>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A cost approach (Kostenansatz): the costs of one cost type per unit of the item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostApproach {
    /// Key of the cost type.
    #[gaeb(path = "@Key", required)]
    pub cost_type: Option<String>,
    /// Quantity.
    #[gaeb(path = "CostApproachQty", format = "decimal 13 3", required)]
    pub quantity: Option<String>,
    /// Unit, if not the one of the cost type.
    #[gaeb(path = "CostApproachQU", format = "text 4")]
    pub unit: Option<String>,
    /// Output, e.g. in m² per hour. The value is already divided by it.
    #[gaeb(path = "Performance", format = "decimal 13 3")]
    pub output: Option<String>,
    /// Costs in the currency of the bill (Kalkulationswert).
    #[gaeb(path = "Value", format = "decimal 13 3", required)]
    pub value: Option<String>,
    /// Costs per unit of the cost type (Kosten pro Einheit): the value times the
    /// output, divided by the quantity. Not in the XML.
    #[gaeb()]
    pub cost_per_unit: Computed<Option<String>>,
}

/// The quantity determination of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDetermination {
    /// Quantity with three decimals, calculated from the lines. It is `None` if
    /// they do not follow the rules. A value set here is kept only if no line
    /// contains a calculation.
    #[gaeb(path = "Qty", format = "decimal 11 3")]
    pub quantity: Option<String>,
    /// The lines of the determination.
    #[gaeb(path = "QDetermItem")]
    pub lines: Vec<QuantityDeterminationLine>,
}

/// A line of a quantity determination.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDeterminationLine {
    /// Row of the quantity takeoff (Aufmaßzeile) in the fixed format of REB
    /// 23.003: 80 characters, the first eleven blank.
    #[gaeb(path = "QTakeoff/@Row", raw, format = "takeoff", required)]
    pub takeoff: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A sustainability indicator of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SustainabilityIndicator {
    /// Key of the indicator in the bill.
    #[gaeb(path = "@Key", required, format = "text 50")]
    pub key: Option<String>,
    /// Value.
    #[gaeb(path = "@Value", format = "float", required = "84")]
    pub value: Option<String>,
    /// Unit of measure.
    #[gaeb(path = "@UoM", required = "84")]
    pub unit: Option<String>,
    /// Conversion factor.
    #[gaeb(path = "@ConversionFactor", format = "float")]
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
    #[gaeb(path = "@Key", required, format = "text 20")]
    pub key: Option<String>,
    /// Value.
    #[gaeb(path = "@Value", format = "float", required = "84")]
    pub value: Option<String>,
}
