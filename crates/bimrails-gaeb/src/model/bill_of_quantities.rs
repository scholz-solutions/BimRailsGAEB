//! The bill of quantities, its levels, lot groups and totals.

use bimrails_gaeb_derive::Gaeb;

use super::{
    Address, CatalogueAssignment, Description, Item, Line, MarkupItem, MultilineText,
    PerformanceText, Reference, YesNo,
};

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct BillOfQuantities {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// Name, breakdown, totals and catalogues.
    #[gaeb(path = "BoQInfo")]
    pub info: BillOfQuantitiesInfo,
    /// Top level content.
    #[gaeb(path = "BoQBody")]
    pub content: Content,
    /// Lot groups (Losgruppen).
    #[gaeb(path = "LotGrp")]
    pub lot_groups: Vec<LotGroup>,
}

/// Information about a bill of quantities.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct BillOfQuantitiesInfo {
    /// Short name.
    #[gaeb(path = "Name", required, max_len = "20")]
    pub name: Option<String>,
    /// Title.
    #[gaeb(path = "LblBoQ", required = "!84", forbidden = "84", max_len = "60")]
    pub title: Option<String>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "CPVCode", forbidden = "84 | 3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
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
    /// Date.
    #[gaeb(path = "Date", forbidden = "84", format = "date")]
    pub date: Option<String>,
    /// Which texts the bill contains.
    #[gaeb(path = "OutlCompl", required = "!84", forbidden = "84")]
    pub outline_completeness: Option<TextCompleteness>,
    /// Structure of the reference numbers, from the top level to the item.
    #[gaeb(path = "BoQBkdn", min = "1", max = "7")]
    pub breakdown: Vec<Breakdown>,
    /// Number of unit price components: 0 or 2 to 6.
    #[gaeb(path = "NoUPComps", forbidden = "84", values = "0 2 3 4 5 6")]
    pub unit_price_components: Option<String>,
    /// Name of unit price component 1.
    #[gaeb(
        path = "LblUPComp1",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label1: Option<ComponentLabel>,
    /// Name of unit price component 2.
    #[gaeb(
        path = "LblUPComp2",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label2: Option<ComponentLabel>,
    /// Name of unit price component 3.
    #[gaeb(
        path = "LblUPComp3",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label3: Option<ComponentLabel>,
    /// Name of unit price component 4.
    #[gaeb(
        path = "LblUPComp4",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label4: Option<ComponentLabel>,
    /// Name of unit price component 5.
    #[gaeb(
        path = "LblUPComp5",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label5: Option<ComponentLabel>,
    /// Name of unit price component 6.
    #[gaeb(
        path = "LblUPComp6",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_label6: Option<ComponentLabel>,
    /// Name of the time unit of the time quantities of the items.
    #[gaeb(path = "LblTime", forbidden = "84", max_len = "20")]
    pub time_unit: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Totals.
    #[gaeb(path = "Totals", required = "3.1 84", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
    /// Catalogues the assignments refer to.
    #[gaeb(path = "Ctlg", forbidden = "84")]
    pub catalogues: Vec<Catalogue>,
    /// Sustainability indicators used by the items.
    #[gaeb(path = "CtlgSustainability", since = "3.4", forbidden = "84")]
    pub sustainability_indicators: Vec<SustainabilityIndicatorInfo>,
    /// Cost types of the cost approaches of the items.
    #[gaeb(path = "CostType", since = "3.2", forbidden = "!80")]
    pub cost_types: Vec<CostType>,
    /// Information about the quantity determination.
    #[gaeb(path = "QtyDetermInfo", since = "3.2")]
    pub quantity_determination: Option<QuantityDeterminationInfo>,
}

/// Which texts a bill of quantities contains.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TextCompleteness {
    /// Short and long texts.
    #[gaeb(value = "AllTxt")]
    All,
    /// Short texts.
    #[gaeb(value = "OutTxt")]
    Outline,
    /// Long texts.
    #[gaeb(value = "DetailTxt")]
    Detail,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// One level of the reference number.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Breakdown {
    /// Kind of the level.
    #[gaeb(path = "Type", required)]
    pub kind: Option<BreakdownKind>,
    /// Name of the level.
    #[gaeb(path = "LblBoQBkdn", max_len = "40")]
    pub label: Option<String>,
    /// Number of characters.
    #[gaeb(path = "Length", required, format = "integer", range = "1..14")]
    pub length: Option<String>,
    /// Numeric only.
    #[gaeb(path = "Num", required)]
    pub numeric: Option<YesNo>,
    /// Alignment of alphanumeric parts.
    #[gaeb(path = "Alignment")]
    pub alignment: Option<Side>,
}

/// Kind of a level of the reference number.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum BreakdownKind {
    /// Lot.
    #[gaeb(value = "Lot")]
    Lot,
    /// Level of the bill.
    #[gaeb(value = "BoQLevel")]
    Level,
    /// Item.
    #[gaeb(value = "Item")]
    Item,
    /// Index.
    #[gaeb(value = "Index")]
    Index,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Left or right.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Side {
    /// Left.
    #[gaeb(value = "left")]
    Left,
    /// Right.
    #[gaeb(value = "right")]
    Right,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Name and kind of a unit price component.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ComponentLabel {
    /// The name.
    #[gaeb(text, max_len = "20")]
    pub name: String,
    /// What the component holds.
    #[gaeb(attr = "Type", since = "3.2", required = "3.2..")]
    pub kind: Option<ComponentKind>,
}

/// What a unit price component holds.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ComponentKind {
    /// Wages.
    #[gaeb(value = "Wages")]
    Wages,
    /// Materials.
    #[gaeb(value = "Materials")]
    Materials,
    /// Plant.
    #[gaeb(value = "Plant")]
    Plant,
    /// Miscellaneous.
    #[gaeb(value = "Miscellaneous")]
    Miscellaneous,
    /// Unknown.
    #[gaeb(value = "Unknown")]
    Unknown,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A code of the Common Procurement Vocabulary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CpvCode {
    /// The code.
    #[gaeb(path = "CPVNo", required, max_len = "12")]
    pub code: Option<String>,
    /// Its text.
    #[gaeb(path = "CPVText", required, max_len = "100")]
    pub text: Option<String>,
}

/// Status of a change order.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ChangeOrderStatus {
    /// Filed (angemeldet).
    #[gaeb(value = "Filed")]
    Filed,
    /// Offered (angeboten).
    #[gaeb(value = "Offered")]
    Offered,
    /// Acknowledged formally (formal bestätigt).
    #[gaeb(value = "FormAckn")]
    FormallyAcknowledged,
    /// Recognised (anerkannt).
    #[gaeb(value = "Recog")]
    Recognised,
    /// Objection to the rejection (Widerspruch gegen Ablehnung).
    #[gaeb(value = "ObjToRecj")]
    ObjectionToRejection,
    /// Approved (beauftragt).
    #[gaeb(value = "Approved")]
    Approved,
    /// Rejected (abgelehnt).
    #[gaeb(value = "Rejected")]
    Rejected,
    /// Withdrawn (zurückgezogen).
    #[gaeb(value = "Withdrawn")]
    Withdrawn,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Status of a part of an alternative bid (Nebenangebot).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum AlternativeBidStatus {
    /// Unchanged.
    #[gaeb(value = "Identical")]
    Identical,
    /// Changed; the whole part is given.
    #[gaeb(value = "Modified")]
    Modified,
    /// New; the whole part is given.
    #[gaeb(value = "New")]
    New,
    /// Dropped; only the reference number and this status are given.
    #[gaeb(value = "N/A")]
    NotApplicable,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Which of a base and its alternatives is awarded (Beauftragt).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Acceptance {
    /// The alternative is awarded.
    #[gaeb(value = "AltAccept")]
    AlternativeAccepted,
    /// The base is not awarded.
    #[gaeb(value = "BasReject")]
    BaseRejected,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A catalogue that catalogue assignments refer to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Catalogue {
    /// Identifier, used by the assignments.
    #[gaeb(path = "CtlgID", required, max_len = "3.1: 20 | 100")]
    pub id: Option<String>,
    /// Kind of the catalogue.
    #[gaeb(path = "CtlgType", required)]
    pub kind: Option<CatalogueKind>,
    /// Name.
    #[gaeb(path = "CtlgName", required, max_len = "80")]
    pub name: Option<String>,
    /// How entries are assigned.
    #[gaeb(path = "CtlgAssignType", since = "3.3")]
    pub assignment: Option<AssignmentKind>,
}

/// Kind of a catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CatalogueKind {
    /// Cost groups of DIN 276, 1981.
    #[gaeb(value = "cost group DIN 276-81")]
    CostGroupDin276_1981,
    /// Cost groups of DIN 276, 1993.
    #[gaeb(value = "cost group DIN 276-93")]
    CostGroupDin276_1993,
    /// Cost groups of DIN 276, 2006.
    #[gaeb(value = "cost group DIN 276-06")]
    CostGroupDin276_2006,
    /// Cost groups of DIN 276-1, 2008-12.
    #[gaeb(value = "cost group DIN 276-1 2008-12", forbidden = "3.1-2007")]
    CostGroupDin276_2008,
    /// Cost groups of DIN 276, 2018-12.
    #[gaeb(value = "cost group DIN 276 2018-12", since = "3.3")]
    CostGroupDin276_2018,
    /// Locality.
    #[gaeb(value = "locality")]
    Locality,
    /// Work category.
    #[gaeb(value = "work category")]
    WorkCategory,
    /// Cost unit.
    #[gaeb(value = "cost unit")]
    CostUnit,
    /// Building information model.
    #[gaeb(value = "BIM", since = "3.3")]
    Bim,
    /// Miscellaneous.
    #[gaeb(value = "miscellaneous")]
    Miscellaneous,
    /// Any other kind; written from 3.3.
    #[gaeb(other = "3.3..")]
    Other(String),
}

/// How the entries of a catalogue are assigned.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum AssignmentKind {
    /// One entry per object.
    #[gaeb(value = "Unique")]
    Unique,
    /// Several entries per object.
    #[gaeb(value = "Multi")]
    Multi,
    /// Entries with percentages.
    #[gaeb(value = "Percentaged")]
    Percentaged,
    /// Entries with absolute quantities.
    #[gaeb(value = "Absolute")]
    Absolute,
    /// Entries with percentages or absolute quantities.
    #[gaeb(value = "PctAbs")]
    PercentagedOrAbsolute,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A cost type of the cost approaches (Kostenart), only in catalogues.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostType {
    /// Key, used by the cost approaches.
    #[gaeb(attr = "Key", required)]
    pub key: Option<String>,
    /// Description.
    #[gaeb(path = "CostDescription")]
    pub description: Option<Line>,
    /// Unit.
    #[gaeb(path = "CostTypeUnit", max_len = "4")]
    pub unit: Option<String>,
    /// Markup in percent.
    #[gaeb(path = "Markup", digits = "9,6")]
    pub markup: Option<String>,
}

/// Information about the quantity determination (Mengenermittlung).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDeterminationInfo {
    /// Identifier.
    #[gaeb(attr = "ID", since = "3.3")]
    pub id: Option<String>,
    /// Method of the quantity determination.
    #[gaeb(path = "MethodDescription", required)]
    pub method: Option<QuantityMethod>,
    /// Name of the order.
    #[gaeb(path = "OrdDescr", max_len = "40")]
    pub order: Option<String>,
    /// Name of the construction project or section.
    #[gaeb(path = "ProjDescr", max_len = "80")]
    pub project: Option<String>,
    /// Start of the work.
    #[gaeb(path = "ServiceProvisionStartDate", format = "date")]
    pub start: Option<String>,
    /// End of the work.
    #[gaeb(path = "ServiceProvisionEndDate", format = "date")]
    pub end: Option<String>,
    /// Address of the creator.
    #[gaeb(path = "Creator")]
    pub creator: Option<Address>,
    /// Address of the checker.
    #[gaeb(path = "Profiler")]
    pub checker: Option<Address>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// Method of the quantity determination.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum QuantityMethod {
    /// REB procedure 23.003, 1979.
    #[gaeb(value = "REB23003-1979")]
    Reb23003_1979,
    /// REB procedure 23.003, 2009.
    #[gaeb(value = "REB23003-2009")]
    Reb23003_2009,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A sustainability indicator that items use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SustainabilityIndicatorInfo {
    /// Key, used by the indicators of the items.
    #[gaeb(attr = "Key", required, max_len = "50")]
    pub key: Option<String>,
    /// Information about the indicator.
    #[gaeb(path = "IndicatorInfo")]
    pub info: IndicatorInfo,
}

/// Information about a sustainability indicator.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct IndicatorInfo {
    /// Description.
    #[gaeb(path = "Desc", max_len = "256")]
    pub description: Option<String>,
}

/// Totals of a bill, a category or a lot group, as given; nothing is
/// calculated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Totals {
    /// Total.
    #[gaeb(path = "Total", required, digits = "13,2")]
    pub total: Option<String>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        digits = "3.1: 5,2 | 9,6",
        requires = "total_after_discount",
        excludes = "discount_amount total_lump_sum"
    )]
    pub discount_percent: Option<String>,
    /// Discount amount.
    #[gaeb(
        path = "DiscountAmt",
        digits = "13,2",
        requires = "total_after_discount",
        excludes = "total_lump_sum"
    )]
    pub discount_amount: Option<String>,
    /// Total after discount.
    #[gaeb(
        path = "TotAfterDisc",
        digits = "13,2",
        requires = "discount_percent|discount_amount"
    )]
    pub total_after_discount: Option<String>,
    /// Lump sum.
    #[gaeb(path = "TotalLSUM", digits = "13,2", excludes = "total_after_discount")]
    pub total_lump_sum: Option<String>,
    /// VAT rate in percent.
    #[gaeb(path = "VAT", digits = "5,2")]
    pub vat: Option<String>,
    /// Net total.
    #[gaeb(path = "TotalNet", since = "3.2", digits = "13,2")]
    pub total_net: Option<String>,
    /// Net totals of the unit price components.
    #[gaeb(path = "TotalNetUpComp", since = "3.2")]
    pub total_net_components: Option<ComponentTotals>,
    /// Totals per VAT rate.
    #[gaeb(path = "VATPart", since = "3.2")]
    pub vat_parts: Vec<VatPart>,
    /// VAT amount.
    #[gaeb(path = "VATAmount", since = "3.2", digits = "13,2")]
    pub vat_amount: Option<String>,
    /// Gross total.
    #[gaeb(path = "TotalGross", digits = "13,2")]
    pub total_gross: Option<String>,
}

/// Net totals of the up to six unit price components.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ComponentTotals {
    /// Component 1.
    #[gaeb(path = "UpComp1", digits = "13,2")]
    pub component1: Option<String>,
    /// Component 2.
    #[gaeb(path = "UpComp2", digits = "13,2")]
    pub component2: Option<String>,
    /// Component 3.
    #[gaeb(path = "UpComp3", digits = "13,2")]
    pub component3: Option<String>,
    /// Component 4.
    #[gaeb(path = "UpComp4", digits = "13,2")]
    pub component4: Option<String>,
    /// Component 5.
    #[gaeb(path = "UpComp5", digits = "13,2")]
    pub component5: Option<String>,
    /// Component 6.
    #[gaeb(path = "UpComp6", digits = "13,2")]
    pub component6: Option<String>,
}

/// Net total and VAT amount of one VAT rate.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct VatPart {
    /// Net total.
    #[gaeb(path = "TotalNetPart", required, digits = "13,2")]
    pub total_net: Option<String>,
    /// VAT amount.
    #[gaeb(path = "VATAmount", required, digits = "13,2")]
    pub vat_amount: Option<String>,
    /// VAT rate in percent.
    #[gaeb(attr = "VATPcnt", digits = "5,2")]
    pub vat_percent: Option<String>,
}

/// The content of a bill or category: categories, or a list of items; both
/// with remarks and performance descriptions in between.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Content {
    /// Categories, remarks and performance descriptions, in order.
    #[gaeb(children)]
    pub entries: Vec<ContentEntry>,
    /// Items, remarks and performance descriptions, in order.
    #[gaeb(path = "Itemlist", excludes = "entries")]
    pub items: Option<ItemList>,
}

/// An entry of the categories of a level.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum ContentEntry {
    /// A category.
    #[gaeb(name = "BoQCtgy")]
    Category(Category),
    /// A remark (Hinweistext).
    #[gaeb(name = "Remark")]
    Remark(Remark),
    /// A performance description (Ausführungsbeschreibung).
    #[gaeb(name = "PerfDescr")]
    PerformanceDescription(PerformanceDescription),
}

/// The items of the lowest level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ItemList {
    /// Items, remarks and performance descriptions, in order.
    #[gaeb(children)]
    pub entries: Vec<ItemListEntry>,
}

/// An entry of a list of items.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum ItemListEntry {
    /// An item.
    #[gaeb(name = "Item")]
    Item(Item),
    /// A markup item (Zuschlagsposition).
    #[gaeb(name = "MarkupItem")]
    MarkupItem(MarkupItem),
    /// A remark (Hinweistext).
    #[gaeb(name = "Remark")]
    Remark(Remark),
    /// A performance description (Ausführungsbeschreibung).
    #[gaeb(name = "PerfDescr")]
    PerformanceDescription(PerformanceDescription),
}

/// A category, e.g. a lot, section or title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Category {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// This level's part of the reference number.
    #[gaeb(attr = "RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Title.
    #[gaeb(path = "LblTx", required = "!84", forbidden = "84")]
    pub label: Option<MultilineText>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "CPVCode", forbidden = "84 | 3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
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
    /// Group of a base and its alternatives (Zuordnungszahl).
    #[gaeb(
        path = "ALNBGroupNo",
        forbidden = "84",
        format = "integer",
        range = "0..999",
        requires = "alternative_number"
    )]
    pub alternative_group: Option<String>,
    /// Number within the group: 0 for the base, else the alternative.
    #[gaeb(
        path = "ALNBSerNo",
        forbidden = "84",
        format = "integer",
        range = "0..9",
        requires = "alternative_group"
    )]
    pub alternative_number: Option<String>,
    /// Which of the base and its alternatives is awarded.
    #[gaeb(
        path = "Accepted",
        forbidden = "84 | 3.2.. 83 85",
        requires = "alternative_group"
    )]
    pub accepted: Option<Acceptance>,
    /// The category is dropped.
    #[gaeb(path = "NotApplBoQ", forbidden = "84 | 3.2.. 85")]
    pub not_applicable: Option<YesNo>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Sub-categories or items.
    #[gaeb(path = "BoQBody")]
    pub content: Option<Content>,
    /// Totals.
    #[gaeb(path = "Totals", required = "84 | 3.2.. 86 87", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
}

/// A remark (Hinweistext): text without quantity and price.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Remark {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub description: Option<Description>,
    /// Number of the change order (Nachtrag).
    #[gaeb(
        path = "CONo",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "0..999"
    )]
    pub change_order_number: Option<String>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A performance description (Ausführungsbeschreibung) that items refer
/// to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PerformanceDescription {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "PerfNo", required, format = "integer", range = "0..9999")]
    pub number: Option<String>,
    /// Title.
    #[gaeb(path = "PerfLbl", required = "!84", forbidden = "84", max_len = "55")]
    pub label: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub descriptions: Vec<PerformanceText>,
    /// Number of the change order (Nachtrag).
    #[gaeb(
        path = "CONo",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "0..999"
    )]
    pub change_order_number: Option<String>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A lot group (Losgruppe): lots that are awarded together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct LotGroup {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "LotGrNo", required)]
    pub number: Option<String>,
    /// The lots.
    #[gaeb(path = "RefLotNo", required = "3.1 | 83", forbidden = "3.2.. 84")]
    pub lots: Vec<Reference>,
    /// Totals.
    #[gaeb(path = "Totals", required = "3.2.. 84", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}
