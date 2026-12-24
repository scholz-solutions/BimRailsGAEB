//! The bill of quantities, its levels and lot groups.

use bimrails_gaeb_derive::Gaeb;

use super::{
    Address, Align, Catalogue, CatalogueAssignment, ChangeOrderMark, CostType, Description, Item,
    MarkupItem, SustainabilityIndicatorInfo, Text, Totals, YesNo,
};
use crate::Error;
use crate::fields::{Holds, Member, Read, Write, variant};
use crate::parts::{Node, Part, Sealed, Slot};
use crate::rules::{Clause, Cx};
use crate::xml::Element;

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct BillOfQuantities {
    /// Identifier within the file.
    #[gaeb(path = "@ID", required, format = "id")]
    pub id: Option<String>,
    /// Short name.
    #[gaeb(path = "BoQInfo/Name", required, max_len = "20")]
    pub name: Option<String>,
    /// Title.
    #[gaeb(
        path = "BoQInfo/LblBoQ",
        required = "!84",
        forbidden = "84",
        max_len = "60"
    )]
    pub title: Option<String>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "BoQInfo/CPVCode", forbidden = "84 | 3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
    /// Change order (Nachtrag).
    #[gaeb(path = "BoQInfo/.", forbidden = "84 | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// Date.
    #[gaeb(path = "BoQInfo/Date", forbidden = "84", format = "date")]
    pub date: Option<String>,
    /// Which texts the bill contains.
    #[gaeb(path = "BoQInfo/OutlCompl", required = "!84", forbidden = "84")]
    pub outline_completeness: Option<TextCompleteness>,
    /// Structure of the reference numbers, from the top level to the item.
    #[gaeb(path = "BoQInfo/BoQBkdn", min = "1", max = "7")]
    pub breakdown: Vec<Breakdown>,
    /// Number of unit price components: 0 or 2 to 6.
    #[gaeb(path = "BoQInfo/NoUPComps", forbidden = "84", values = "0 2 3 4 5 6")]
    pub unit_price_components: Option<String>,
    /// Names of the unit price components.
    #[gaeb(
        path = "BoQInfo/LblUPComp#",
        forbidden = "84",
        requires = "unit_price_components"
    )]
    pub component_labels: [Option<ComponentLabel>; 6],
    /// Name of the time unit of the time quantities of the items.
    #[gaeb(path = "BoQInfo/LblTime", forbidden = "84", max_len = "20")]
    pub time_unit: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "BoQInfo/CtlgAssign", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Totals.
    #[gaeb(path = "BoQInfo/Totals", required = "3.1 84", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
    /// Catalogues the assignments refer to.
    #[gaeb(path = "BoQInfo/Ctlg", forbidden = "84")]
    pub catalogues: Vec<Catalogue>,
    /// Sustainability indicators used by the items.
    #[gaeb(path = "BoQInfo/CtlgSustainability", since = "3.4", forbidden = "84")]
    pub sustainability_indicators: Vec<SustainabilityIndicatorInfo>,
    /// Cost types of the cost approaches of the items.
    #[gaeb(path = "BoQInfo/CostType", since = "3.2", forbidden = "!80")]
    pub cost_types: Vec<CostType>,
    /// Information about the quantity determination.
    #[gaeb(path = "BoQInfo/QtyDetermInfo", since = "3.2")]
    pub quantity_determination: Option<QuantityDeterminationInfo>,
    /// Top level content.
    #[gaeb(path = "BoQBody")]
    pub content: Content,
    /// Lot groups (Losgruppen).
    #[gaeb(path = "LotGrp")]
    pub lot_groups: Vec<LotGroup>,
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
    #[gaeb(path = "Alignment", values = "left right")]
    pub alignment: Option<Align>,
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

/// Name and kind of a unit price component.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ComponentLabel {
    /// The name.
    #[gaeb(path = ".", max_len = "20")]
    pub name: String,
    /// What the component holds.
    #[gaeb(path = "@Type", since = "3.2", required = "3.2..")]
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

/// Information about the quantity determination (Mengenermittlung).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct QuantityDeterminationInfo {
    /// Identifier.
    #[gaeb(path = "@ID", since = "3.3")]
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

/// The content of a bill or category: a list of categories, or of items;
/// both with remarks and performance descriptions in between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Categories.
    Categories(Vec<Entry>),
    /// Items.
    Items(Vec<Entry>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Categories(Vec::new())
    }
}

/// The element of the items within the content.
const ITEMS: &str = "Itemlist";

fn read_entries(element: &Element, cx: &Cx<'_>) -> Result<Vec<Entry>, Error> {
    let cx = &cx.at(&element.name);
    let known = |e: &&Element| variant(Entry::members(), e, cx).is_some();
    let entries = element.elements().filter(known);
    entries.map(|e| Entry::read(e, cx)).collect()
}

fn write_entries(entries: &[Entry], element: &mut Element, cx: &Cx<'_>) -> Result<(), Error> {
    let name = element.name.clone();
    let cx = &cx.at(&name);
    entries.iter().try_for_each(|e| e.write(element, cx))
}

/// Read from the element `BoQBody`. Entries besides a list of items, which the
/// schema does not know, are put in front of the items.
impl Read for Content {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let mut entries = read_entries(element, cx)?;
        let mut lists = element.elements().filter(|e| e.name == ITEMS).peekable();
        if lists.peek().is_none() {
            return Ok(Self::Categories(entries));
        }
        for list in lists {
            entries.extend(read_entries(list, cx)?);
        }
        Ok(Self::Items(entries))
    }
}

impl Write for Content {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error> {
        match self {
            Self::Categories(entries) => write_entries(entries, element, cx),
            Self::Items(entries) => {
                let mut list = Element::new(ITEMS);
                write_entries(entries, &mut list, cx).map_err(|e| e.within(ITEMS))?;
                element.children.push(list);
                Ok(())
            }
        }
    }
}

impl Node for Content {
    fn parts(&mut self) -> Vec<(&'static Member, &mut dyn Slot)> {
        const MANY: Member = Member {
            holds: Holds::Many,
            ..Member::NEW
        };
        const LISTED: Member = Member {
            path: &[(Clause::ALWAYS, &[ITEMS, "."])],
            ..MANY
        };
        match self {
            Self::Categories(entries) => vec![(&MANY, entries)],
            Self::Items(entries) => vec![(&LISTED, entries)],
        }
    }
}

impl Sealed for Content {}

impl Part for Content {}

/// An entry of the content of a bill or category.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum Entry {
    /// A category; not between items.
    #[gaeb(path = "BoQCtgy", only = "!<Itemlist>")]
    Category(Category),
    /// An item; only between items.
    #[gaeb(path = "Item", only = "<Itemlist>")]
    Item(Item),
    /// A markup item (Zuschlagsposition); only between items.
    #[gaeb(path = "MarkupItem", only = "<Itemlist>")]
    MarkupItem(MarkupItem),
    /// A remark (Hinweistext).
    #[gaeb(path = "Remark")]
    Remark(Remark),
    /// A performance description (Ausführungsbeschreibung).
    #[gaeb(path = "PerfDescr")]
    PerformanceDescription(PerformanceDescription),
}

/// A category, e.g. a lot, section or title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Category {
    /// Identifier within the file.
    #[gaeb(path = "@ID", required, format = "id")]
    pub id: Option<String>,
    /// This level's part of the reference number.
    #[gaeb(path = "@RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Title.
    #[gaeb(path = "LblTx", required = "!84", forbidden = "84")]
    pub label: Option<Text>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "CPVCode", forbidden = "84 | 3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// Position among a base and its alternatives.
    #[gaeb(path = ".", forbidden = "84")]
    pub alternative: Option<Alternative>,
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

/// Position of a category or item in a group of a base and its alternatives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Alternative {
    /// Number of the group (Zuordnungszahl).
    #[gaeb(
        path = "<BoQCtgy>: ALNBGroupNo | ALNGroupNo",
        format = "integer",
        range = "0..999",
        requires = "number"
    )]
    pub group: Option<String>,
    /// Number within the group: 0 for the base, else the alternative.
    #[gaeb(
        path = "<BoQCtgy>: ALNBSerNo | ALNSerNo",
        format = "integer",
        range = "0..9",
        requires = "group"
    )]
    pub number: Option<String>,
    /// Which of the base and its alternatives is awarded.
    #[gaeb(path = "Accepted", forbidden = "3.2.. 83 85", requires = "group")]
    pub accepted: Option<Acceptance>,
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

/// A remark (Hinweistext): text without quantity and price.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Remark {
    /// Identifier within the file.
    #[gaeb(path = "@ID", required, format = "id")]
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
    #[gaeb(path = "@ID", required, format = "id")]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "PerfNo", required, format = "integer", range = "0..9999")]
    pub number: Option<String>,
    /// Title.
    #[gaeb(path = "PerfLbl", required = "!84", forbidden = "84", max_len = "55")]
    pub label: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", role = "performance", required = "!84")]
    pub descriptions: Vec<Description>,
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
    #[gaeb(path = "@ID", required, format = "id")]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "LotGrNo", required)]
    pub number: Option<String>,
    /// The lots.
    #[gaeb(
        path = "RefLotNo/@IDRef",
        required = "3.1 | 83",
        forbidden = "3.2.. 84",
        format = "idref"
    )]
    pub lots: Vec<String>,
    /// Totals.
    #[gaeb(path = "Totals", required = "3.2.. 84", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}
