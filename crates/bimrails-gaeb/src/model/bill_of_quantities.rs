//! The bill of quantities, its levels and lot groups.

use bimrails_gaeb_derive::Gaeb;

use super::{
    Address, Align, Approval, Catalogue, CatalogueAssignment, ChangeOrderMark, CostType,
    Description, FileFormat, Item, MarkupItem, SustainabilityIndicatorInfo, Text, Totals, YesNo,
};
use crate::calc::Computed;
use crate::node;

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "31: id name breakdown catalogue_assignments catalogues quantity_determination content attachments | 84: id name breakdown totals quantity_determination content lot_groups | Z: id name title date breakdown catalogue_assignments catalogues sustainability_indicators content"
)]
pub struct BillOfQuantities {
    /// Identifier within the file.
    #[gaeb(path = "31: BoQ/@ID | @ID", format = "id", required)]
    pub id: Option<String>,
    /// Short name.
    #[gaeb(
        path = "31: BoQ/RefBoQName | BoQInfo/Name",
        before = "31: RefBoQID",
        forbidden = "3.2 31 | 84Z",
        format = "text 20",
        required = "!31"
    )]
    pub name: Option<String>,
    /// Title.
    #[gaeb(path = "BoQInfo/LblBoQ", format = "text 60", required = "!Z")]
    pub title: Option<String>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "BoQInfo/CPVCode", forbidden = "3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
    /// Change order (Nachtrag).
    #[gaeb(path = "BoQInfo/.", forbidden = "3.2.. 85 89")]
    pub change_order: Option<ChangeOrderMark>,
    /// Date.
    #[gaeb(
        path = "BoQInfo/Date",
        forbidden = "83Z 86ZR",
        format = "date",
        required = "86ZE"
    )]
    pub date: Option<String>,
    /// Which texts the bill contains.
    #[gaeb(path = "BoQInfo/OutlCompl", required)]
    pub text_completeness: Option<TextCompleteness>,
    /// Structure of the ordinal numbers, from the top level to the item.
    #[gaeb(path = "31: BoQ/BoQBkdn | BoQInfo/BoQBkdn", required, most = "7")]
    pub breakdown: Vec<Breakdown>,
    /// Number of unit price components: 0 or 2 to 6.
    #[gaeb(path = "BoQInfo/NoUPComps", values = "0 2 3 4 5 6")]
    pub component_count: Option<String>,
    /// Names of the unit price components.
    #[gaeb(path = "BoQInfo/LblUPComp#", requires = "component_count")]
    pub component_labels: [Option<ComponentLabel>; 6],
    /// Time unit of the time quantities of the items.
    #[gaeb(path = "BoQInfo/LblTime", format = "text 20")]
    pub time_unit: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(
        path = "31: BoQ/CtlgAssign | BoQInfo/CtlgAssign",
        forbidden = "86ZE | 3.2 31"
    )]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Totals.
    #[gaeb(
        path = "BoQInfo/Totals/.",
        forbidden = "3.2.. 83",
        required = "3.1 84 | 89"
    )]
    pub totals: Totals,
    /// Catalogues the assignments refer to.
    #[gaeb(
        path = "31: BoQ/Ctlg | BoQInfo/Ctlg",
        before = "31: CtlgAssign",
        forbidden = "86ZE"
    )]
    pub catalogues: Vec<Catalogue>,
    /// Sustainability indicators used by the items.
    #[gaeb(
        path = "BoQInfo/CtlgSustainability",
        since = "3.4",
        forbidden = "83Z 86ZE"
    )]
    pub sustainability_indicators: Vec<SustainabilityIndicatorInfo>,
    /// Cost types of the cost approaches of the items.
    #[gaeb(path = "BoQInfo/CostType", only = "50 51 52 80")]
    pub cost_types: Vec<CostType>,
    /// Information about the quantity determination.
    #[gaeb(
        path = "31: QtyDetermInfo | BoQInfo/QtyDetermInfo",
        before = "31: DP",
        since = "3.2",
        forbidden = "50 51 52",
        required = "31"
    )]
    pub quantity_determination: Option<QuantityDeterminationInfo>,
    /// Top level content.
    #[gaeb(
        path = "31: BoQ/BoQBody | BoQBody",
        before = "31: CtlgAssign",
        required
    )]
    pub content: Content,
    /// Lot groups (Losgruppen).
    #[gaeb(path = "LotGrp")]
    pub lot_groups: Vec<LotGroup>,
    /// Files that the quantity takeoffs refer to. A text line of a takeoff
    /// names one with `#Bild` and its name.
    #[gaeb(
        path = "BoQ/CtlgAttachment/Attachment",
        since = "3.3-2023",
        only = "31"
    )]
    pub attachments: Vec<Attachment>,
}

/// A file that belongs to a quantity takeoff, e.g. a photo or a drawing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Attachment {
    /// Name of the file.
    #[gaeb(path = "Name", required)]
    pub name: Option<String>,
    /// Text.
    #[gaeb(path = "Text")]
    pub text: Option<String>,
    /// Description.
    #[gaeb(path = "Descrip")]
    pub description: Option<String>,
    /// Format of the file.
    #[gaeb(path = "Type", role = "file", required)]
    pub format: Option<FileFormat>,
    /// The content of the file, in Base64.
    #[gaeb(path = "Data", required)]
    pub data: Option<String>,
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// One level of the ordinal number (Ordnungszahl), or of the number of a cost
/// element.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Breakdown {
    /// Kind of the level.
    #[gaeb(path = "Type", role = "@cost: cost", essential = "Z", required)]
    pub kind: Option<BreakdownKind>,
    /// Name of the level.
    #[gaeb(path = "@cost: LblOutline | LblBoQBkdn", format = "text 40")]
    pub name: Option<String>,
    /// Number of characters.
    #[gaeb(path = "Length", format = "@cost: integer | range 1 14", required)]
    pub length: Option<String>,
    /// Whether only digits are allowed.
    #[gaeb(path = "Num", values = "Z: Yes", required)]
    pub numeric: Option<YesNo>,
    /// Alignment of alphanumeric parts.
    #[gaeb(path = "Alignment", forbidden = "Z", values = "left right")]
    pub alignment: Option<Align>,
}

/// Kind of a level of a number.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum BreakdownKind {
    /// Lot.
    #[gaeb(value = "Lot", only = "!@cost !Z", instead = "Level")]
    Lot,
    /// Level of the bill or of the cost determination.
    #[gaeb(value = "@cost: CELevel | BoQLevel")]
    Level,
    /// Item or cost element.
    #[gaeb(value = "@cost: Element | Item")]
    Item,
    /// Index.
    #[gaeb(value = "Index", only = "!Z")]
    Index,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Name and kind of a unit price component.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ComponentLabel {
    /// The name.
    #[gaeb(path = ".", format = "text 20")]
    pub name: String,
    /// What the component holds.
    #[gaeb(path = "@Type", since = "3.2", required)]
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A code of the Common Procurement Vocabulary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CpvCode {
    /// The code.
    #[gaeb(path = "CPVNo", format = "text 12", required)]
    pub code: Option<String>,
    /// Its text.
    #[gaeb(path = "CPVText", format = "text 100", required)]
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
    #[gaeb(path = "OrdDescr", format = "text 40")]
    pub order: Option<String>,
    /// Name of the construction project or section.
    #[gaeb(path = "ProjDescr", format = "text 80")]
    pub project: Option<String>,
    /// First day of the work.
    #[gaeb(path = "ServiceProvisionStartDate", format = "date")]
    pub service_start: Option<String>,
    /// Last day of the work.
    #[gaeb(path = "ServiceProvisionEndDate", format = "date")]
    pub service_end: Option<String>,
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The content of a bill or category: either categories or items. Remarks and
/// performance descriptions can appear in both.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Content {
    /// Categories.
    #[gaeb(path = "*")]
    Categories(Vec<Entry>),
    /// Items. If a file has other entries next to the list of items, which the
    /// schema does not allow, they are read as if they came first in it.
    #[gaeb(path = "Itemlist/*", wrapper)]
    Items(Vec<Entry>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Categories(Vec::new())
    }
}

impl Content {
    /// Returns the entries, whichever kind they are.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        match self {
            Self::Categories(entries) | Self::Items(entries) => entries,
        }
    }

    /// Returns the entries for changing them.
    pub fn entries_mut(&mut self) -> &mut Vec<Entry> {
        match self {
            Self::Categories(entries) | Self::Items(entries) => entries,
        }
    }

    /// Calls `change` for every entry with what applies to it from above. For a category,
    /// it returns what applies to the entries in it.
    pub(crate) fn hand_down<T>(&mut self, above: &T, change: &dyn Fn(&T, &mut Entry) -> T) {
        for entry in self.entries_mut() {
            let below = change(above, entry);
            if let Entry::Category(it) = entry
                && let Some(content) = &mut it.content
            {
                content.hand_down(&below, change);
            }
        }
    }
}

/// An entry of the content of a bill or category.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Entry {
    /// A category. It cannot be next to items.
    #[gaeb(path = "BoQCtgy", only = "!<Items>")]
    Category(Category),
    /// An item. It cannot be next to categories.
    #[gaeb(path = "Item", only = "<Items>")]
    Item(Item),
    /// A markup item (Zuschlagsposition). It cannot be next to categories.
    #[gaeb(path = "MarkupItem", only = "<Items>", forbidden = "31 Z")]
    MarkupItem(MarkupItem),
    /// Hourly paid work (Stundenlohnarbeiten) in a master agreement. It cannot be next
    /// to categories, and neither can the other items for master agreements.
    #[gaeb(path = "MastAgrItems/HourItem", only = "<Items> 50 51 52 Z")]
    Hourly(Item),
    /// Material in a master agreement.
    #[gaeb(path = "MastAgrItems/MaterialItem", only = "<Items> 50 51 52 Z")]
    Material(Item),
    /// A markup that the client sets in a master agreement.
    #[gaeb(path = "MastAgrItems/MarkupItemOWN", only = "<Items> 50 51 52 Z !84Z")]
    ClientMarkup(MarkupItem),
    /// A markup that the contractor offers in a master agreement.
    #[gaeb(path = "MastAgrItems/MarkupItemCTR", only = "<Items> 50 51 52 Z")]
    ContractorMarkup(MarkupItem),
    /// A remark (Hinweistext).
    #[gaeb(path = "Remark", forbidden = "31 84Z 86ZE")]
    Remark(Remark),
    /// A performance description (Ausführungsbeschreibung).
    #[gaeb(path = "PerfDescr", forbidden = "31 Z")]
    PerformanceDescription(PerformanceDescription),
}

impl Entry {
    /// Identifier within the file.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        node::id(self)
    }

    /// Whether the entry is marked as dropped (entfällt).
    pub(crate) fn is_dropped(&self) -> bool {
        let mark = match self {
            Self::Category(it) => &it.not_applicable,
            Self::Item(it) | Self::Hourly(it) | Self::Material(it) => &it.flags.not_applicable,
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                &it.flags.not_applicable
            }
            Self::Remark(_) | Self::PerformanceDescription(_) => return false,
        };
        *mark == Some(YesNo::Yes)
    }

    /// Whether it only contains text. Such an entry can be next to categories and next to
    /// items, and has no amounts.
    pub(crate) fn is_text(&self) -> bool {
        matches!(self, Self::Remark(_) | Self::PerformanceDescription(_))
    }

    /// Whether the client has approved the change order of the entry, if it says that it
    /// belongs to one.
    pub(crate) fn is_approved(&self) -> bool {
        let approval = self.change_order().and_then(ChangeOrderMark::approval);
        approval.is_none_or(|it| it == Approval::Given)
    }

    /// What the entry itself says about its change order.
    pub(crate) fn change_order(&self) -> Option<&ChangeOrderMark> {
        let mark = match self {
            Self::Category(it) => &it.change_order,
            Self::Item(it) | Self::Hourly(it) | Self::Material(it) => &it.change_order,
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                &it.change_order
            }
            // They have no status.
            Self::Remark(_) | Self::PerformanceDescription(_) => return None,
        };
        mark.as_deref()
    }

    /// The change order and the mark for dropped entries, if this kind of entry has both.
    pub(crate) fn marks_mut(&mut self) -> Option<Marks<'_>> {
        Some(match self {
            Self::Category(it) => (&mut it.change_order, &mut it.not_applicable),
            Self::Item(it) | Self::Hourly(it) | Self::Material(it) => {
                (&mut it.change_order, &mut it.flags.not_applicable)
            }
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                (&mut it.change_order, &mut it.flags.not_applicable)
            }
            Self::Remark(_) | Self::PerformanceDescription(_) => return None,
        })
    }

    /// The full ordinal number, if this kind of entry has one.
    pub(crate) fn full_number(&self) -> Option<&str> {
        let number = match self {
            Self::Category(it) => &it.full_number,
            Self::Item(it) | Self::Hourly(it) | Self::Material(it) => &it.full_number,
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                &it.full_number
            }
            Self::Remark(_) | Self::PerformanceDescription(_) => return None,
        };
        number.as_deref()
    }

    /// The parts of the ordinal number, if this kind of entry has one.
    pub(crate) fn numbering(&mut self) -> Option<Numbering<'_>> {
        let (number, index, full_number) = match self {
            Self::Category(it) => (&mut it.number, None, &mut it.full_number),
            Self::Item(it) | Self::Hourly(it) | Self::Material(it) => {
                (&mut it.number, Some(&mut it.index), &mut it.full_number)
            }
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                (&mut it.number, Some(&mut it.index), &mut it.full_number)
            }
            Self::Remark(_) | Self::PerformanceDescription(_) => return None,
        };
        Some(Numbering {
            number,
            index,
            full_number,
        })
    }
}

type Marks<'a> = (&'a mut Option<Box<ChangeOrderMark>>, &'a mut Option<YesNo>);

/// The ordinal number of an entry.
pub(crate) struct Numbering<'a> {
    pub(crate) number: &'a mut Option<String>,
    /// `None` for a category, which cannot have an index.
    pub(crate) index: Option<&'a mut Option<String>>,
    pub(crate) full_number: &'a mut Computed<Option<String>>,
}

/// A category, e.g. a lot, section or title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "31: id number catalogue_assignments content | Z: id number title catalogue_assignments content markup_requested markup"
)]
pub struct Category {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the ordinal number for this level.
    #[gaeb(path = "@RNoPart", format = "part 14", required)]
    pub number: Option<String>,
    /// Full ordinal number, such as `01.02`. It joins the numbers of the categories above
    /// and the own one. `None` without an own number. Not in the XML.
    #[gaeb(unique)]
    pub full_number: Computed<Option<String>>,
    /// Title.
    #[gaeb(path = "LblTx", forbidden = "84 86ZE", required)]
    pub title: Option<Text>,
    /// Codes of the Common Procurement Vocabulary.
    #[gaeb(path = "CPVCode", forbidden = "84 | 3.2.. 85")]
    pub cpv_codes: Vec<CpvCode>,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 85 89")]
    pub change_order: Option<Box<ChangeOrderMark>>,
    /// Position among a base and its alternatives.
    #[gaeb(path = ".", forbidden = "84")]
    pub alternative: Option<Box<Alternative>>,
    /// The category is dropped.
    #[gaeb(path = "NotApplBoQ", forbidden = "84 | 3.2.. 85 89")]
    pub not_applicable: Option<YesNo>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", forbidden = "84 86ZE")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Sub-categories or items.
    #[gaeb(path = "BoQBody")]
    pub content: Option<Content>,
    /// Totals.
    #[gaeb(
        path = "Totals/.",
        forbidden = "3.2.. 83",
        required = "84 | 3.2.. 86 87 89"
    )]
    pub totals: Totals,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83 89")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Bidders are asked for a markup or markdown on the given prices of the items
    /// in the category.
    #[gaeb(path = "BidUpDownReq", only = "83Z", required)]
    pub markup_requested: Option<YesNo>,
    /// Markup or markdown (Aufgebot, Abgebot) of the bidder on these prices, in
    /// percent. A markup further down replaces it, unless that is zero.
    #[gaeb(path = "BidUpDownPct", only = "84Z 86ZR", format = "decimal 9 6")]
    pub markup: Option<String>,
}

/// Position of a category or item in a group of a base and its alternatives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Alternative {
    /// Number of the group (Zuordnungszahl).
    #[gaeb(
        path = "<Category>: ALNBGroupNo | ALNGroupNo",
        requires = "number",
        format = "range 0 999"
    )]
    pub group: Option<String>,
    /// Number within the group: 0 for the base, a higher number for each alternative.
    #[gaeb(
        path = "<Category>: ALNBSerNo | ALNSerNo",
        requires = "group",
        format = "range 0 9"
    )]
    pub number: Option<String>,
    /// Which of the base and its alternatives is awarded.
    #[gaeb(path = "Accepted", forbidden = "3.2.. 83 85", requires = "group")]
    pub awarded: Option<AlternativeAward>,
}

/// Which of a base and its alternatives is awarded (Beauftragt).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum AlternativeAward {
    /// The alternative is awarded.
    #[gaeb(value = "AltAccept")]
    AlternativeAwarded,
    /// The base is not awarded.
    #[gaeb(value = "BasReject")]
    BaseRejected,
    /// A value outside the schema.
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
    /// Dropped; only the ordinal number and this status are given.
    #[gaeb(value = "N/A")]
    NotApplicable,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A remark (Hinweistext): text without quantity and price.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Remark {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", required = "!84")]
    pub description: Option<Description>,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 Z | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 Z | 3.2.. 83 89")]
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
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "PerfNo", format = "range 0 9999", required)]
    pub number: Option<String>,
    /// Title.
    #[gaeb(path = "PerfLbl", forbidden = "84", format = "text 55", required)]
    pub title: Option<String>,
    /// Texts.
    #[gaeb(path = "Description", role = "performance", required = "!84")]
    pub descriptions: Vec<Description>,
    /// Change order (Nachtrag).
    #[gaeb(path = ".", forbidden = "84 | 3.2.. 85")]
    pub change_order: Option<ChangeOrderMark>,
    /// Status in an alternative bid.
    #[gaeb(path = "AlterBidStatus", forbidden = "84 | 3.2.. 83 89")]
    pub alternative_bid_status: Option<AlternativeBidStatus>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A lot group (Losgruppe): lots that are awarded together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct LotGroup {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// Number.
    #[gaeb(path = "LotGrNo", required)]
    pub number: Option<String>,
    /// Identifiers of the lots.
    #[gaeb(
        path = "RefLotNo/@IDRef",
        forbidden = "3.2.. 84",
        format = "reference",
        required = "3.1 | 83 89",
        essential = "!84"
    )]
    pub lots: Vec<String>,
    /// Totals.
    #[gaeb(path = "Totals/.", forbidden = "3.2.. 83", required = "3.2.. 84 89")]
    pub totals: Totals,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}
