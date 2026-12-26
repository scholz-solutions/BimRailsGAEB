//! Cost determinations and construction cost catalogues: costs by building
//! elements instead of work.

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, Address, BillOfQuantities, Breakdown, Catalogue, CatalogueAssignment, Currency,
    Description, Item, Price, PriceRange, Text, Totals, YesNo,
};
use crate::calc::Figure;

/// The costs of a construction project (Kostenermittlung), e.g. by DIN 276, or a
/// construction cost catalogue (Baukostenkatalog), which belongs to no project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostDetermination {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The bills of quantities that the cost elements refer to.
    #[gaeb(path = "BoQ")]
    pub bills_of_quantities: Vec<BillOfQuantities>,
    /// Which number the sections and elements have. Without it, [`CostNumbers::Part`]
    /// applies.
    #[gaeb(path = "DP", shared)]
    pub numbers: Option<CostNumbers>,
    /// Short name.
    #[gaeb(path = "ECInfo/Name", format = "text 20", required)]
    pub name: Option<String>,
    /// Title.
    #[gaeb(path = "ECInfo/LblEC", format = "text 60")]
    pub title: Option<String>,
    /// Kind of the cost determination.
    #[gaeb(path = "ECInfo/ECType")]
    pub kind: Option<CostDeterminationKind>,
    /// Method of the cost determination.
    #[gaeb(path = "ECInfo/ECMethod")]
    pub method: Option<CostMethod>,
    /// Date.
    #[gaeb(path = "ECInfo/Date", format = "date")]
    pub date: Option<String>,
    /// Currency.
    #[gaeb(path = "ECInfo/.")]
    pub currency: Option<Currency>,
    /// Date of the latest information that the costs are based on.
    #[gaeb(path = "ECInfo/DateOfInformation/Date", format = "date")]
    pub basis_date: Option<String>,
    /// List of the documents that the costs are based on, e.g. plans and minutes.
    #[gaeb(path = "ECInfo/DateOfInformation/AddText", requires = "basis_date")]
    pub basis_documents: Vec<AdditionalText>,
    /// Date of the prices (Preisstand).
    #[gaeb(path = "ECInfo/DateOfPrice", format = "date")]
    pub price_date: Option<String>,
    /// Structure of the numbers, from the top level to the element.
    #[gaeb(path = "ECInfo/ECBkdn", role = "cost")]
    pub breakdown: Vec<Breakdown>,
    /// Catalogues the assignments refer to.
    #[gaeb(path = "ECInfo/Ctlg")]
    pub catalogues: Vec<Catalogue>,
    /// Members of a consortium (Arbeitsgemeinschaft), or single companies.
    #[gaeb(path = "ECInfo/ConsortiumMember")]
    pub consortium_members: Vec<ConsortiumMember>,
    /// Assignments to catalogues.
    #[gaeb(path = "ECInfo/CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Totals.
    #[gaeb(path = "ECInfo/Totals/.")]
    pub totals: Totals,
    /// Additional texts.
    #[gaeb(path = "ECInfo/AddText")]
    pub additional_texts: Vec<AdditionalText>,
    /// Top level content.
    #[gaeb(path = "ECBody/*", wrapper)]
    pub content: Vec<CostEntry>,
}

/// How the sections and elements of a cost determination are numbered.
/// [`Document::convert`](super::Document::convert) changes the numbers accordingly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Gaeb)]
#[gaeb(names)]
pub enum CostNumbers {
    /// Each has only the part for its own level, e.g. `1` (50.1 and 51.1).
    #[gaeb(value = "50: 50.1 | 51.1")]
    Part,
    /// Each has the full number, e.g. `133.0.1` (50.2 and 51.2).
    #[gaeb(value = "50: 50.2 | 51.2")]
    Full,
}

/// Kind of a cost determination. GAEB does not say which stage of DIN 276, such
/// as Kostenschätzung or Kostenberechnung, each kind stands for.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CostDeterminationKind {
    /// Cost estimate.
    #[gaeb(value = "cost estimate")]
    Estimate,
    /// Cost estimation.
    #[gaeb(value = "cost estimation")]
    Estimation,
    /// Cost determination.
    #[gaeb(value = "cost determination")]
    Determination,
    /// Cost planning.
    #[gaeb(value = "cost planning")]
    Planning,
    /// Another kind.
    #[gaeb(value = "other")]
    OtherKind,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Method of a cost determination.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CostMethod {
    /// By areas (Kostenflächenarten).
    #[gaeb(value = "cost by area method")]
    Areas,
    /// By comparison with other buildings (Objektvergleich).
    #[gaeb(value = "cost by object comparison")]
    Comparison,
    /// By elements.
    #[gaeb(value = "cost by elements")]
    Elements,
    /// Another method.
    #[gaeb(value = "other")]
    OtherMethod,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A member of a consortium (Arbeitsgemeinschaft), or a single company.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ConsortiumMember {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id")]
    pub id: Option<String>,
    /// Description.
    #[gaeb(path = "Description")]
    pub description: Option<String>,
    /// Address.
    #[gaeb(path = "Address")]
    pub address: Option<Address>,
}

/// An entry of a cost determination or of one of its sections.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CostEntry {
    /// A section, e.g. a cost group (Kostengruppe).
    #[gaeb(path = "ECCtgy")]
    Section(CostSection),
    /// An element with costs.
    #[gaeb(path = "CostElement")]
    Element(CostElement),
    /// An element with a quantity but without costs.
    #[gaeb(path = "DimensionElement")]
    Dimension(CostElement),
    /// An element without quantity and costs.
    #[gaeb(path = "CategoryElement")]
    Category(CostElement),
}

/// A section of a cost determination, e.g. a cost group (Kostengruppe).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostSection {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the number for this level.
    #[gaeb(path = "@ElePart")]
    pub number: Option<String>,
    /// The full number.
    #[gaeb(path = "EleNo", forbidden = "50.1 51.1", required)]
    pub full_number: Option<String>,
    /// Title.
    #[gaeb(path = "Descr", required)]
    pub title: Option<Text>,
    /// Sections and elements.
    #[gaeb(path = "ECBody/*")]
    pub content: Vec<CostEntry>,
    /// Properties.
    #[gaeb(path = "Property")]
    pub properties: Vec<Property>,
    /// Share in percent. The totals do not depend on it.
    #[gaeb(path = "Portion", format = "decimal 9 6")]
    pub portion: Option<String>,
    /// Totals.
    #[gaeb(path = "Totals/.")]
    pub totals: Totals,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A building element, e.g. an outer wall.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "<Dimension>: id number full_number title catalogue_id catalogue_assignments remark properties quantity unit markup | <Category>: id number full_number title catalogue_id catalogue_assignments remark properties markup"
)]
pub struct CostElement {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id", required)]
    pub id: Option<String>,
    /// The part of the number for this level.
    #[gaeb(path = "@ElePart", required = "50.1 51.1")]
    pub number: Option<String>,
    /// The full number.
    #[gaeb(path = "EleNo", forbidden = "50.1 51.1", required)]
    pub full_number: Option<String>,
    /// Title.
    #[gaeb(path = "Descr", required)]
    pub title: Option<Text>,
    /// Identifier in a catalogue.
    #[gaeb(path = "CatID")]
    pub catalogue_id: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Texts.
    #[gaeb(path = "Description")]
    pub description: Option<Description>,
    /// Remark.
    #[gaeb(path = "Remark")]
    pub remark: Option<Text>,
    /// Properties.
    #[gaeb(path = "Property")]
    pub properties: Vec<Property>,
    /// The element refers to nothing else.
    #[gaeb(path = "BillElement", values = "Yes")]
    pub bill_element: Option<YesNo>,
    /// Quantity.
    #[gaeb(path = "Qty", format = "decimal 11 3")]
    pub quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(path = "QU", format = "text 4", required)]
    pub unit: Option<String>,
    /// Unit price.
    #[gaeb(path = ".", role = "cost")]
    pub price: Option<Price>,
    /// Markup in percent.
    #[gaeb(path = "Markup", format = "decimal 9 6")]
    pub markup: Option<String>,
    /// Total with the markup, calculated from the quantity and the unit price, or
    /// else from the elements in this one. A value set here is kept only if
    /// there is nothing to calculate it from.
    #[gaeb(path = "IT", format = "decimal 13 2")]
    pub total: Option<Figure>,
    /// Range of the unit price in a catalogue.
    #[gaeb(path = ".")]
    pub price_range: Option<PriceRange>,
    /// What the element consists of.
    #[gaeb(path = "RefGroup")]
    pub reference_groups: Vec<ReferenceGroup>,
    /// The elements that this one consists of.
    #[gaeb(path = "CostElement", forbidden = "50.1")]
    pub elements: Vec<CostElement>,
}

/// A property of a section or an element, e.g. an area.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Property {
    /// Identifier within the file.
    #[gaeb(path = "@ID", format = "id")]
    pub id: Option<String>,
    /// Name.
    #[gaeb(path = "Name", format = "text 80", required)]
    pub name: Option<String>,
    /// Title.
    #[gaeb(path = "LblProp")]
    pub title: Option<Text>,
    /// How the value is calculated (Mengenansatz), e.g. `2.5*(3+4)`.
    #[gaeb(path = "ArithmeticQuantityApproach")]
    pub formula: Option<String>,
    /// Value, calculated from the formula. A value set here is kept only if there
    /// is no formula that can be calculated.
    #[gaeb(path = "ValueQuantityApproach", format = "decimal 13 3")]
    pub value: Option<Figure>,
    /// Unit, e.g. `m2`.
    #[gaeb(path = "QU", format = "text 4", required)]
    pub unit: Option<String>,
    /// Where the value comes from.
    #[gaeb(path = "Type")]
    pub source: Option<PropertySource>,
    /// Identifier of the object in a CAD model, a GUID.
    #[gaeb(path = "CAD_ID")]
    pub cad_id: Option<String>,
}

/// Where the value of a property comes from.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PropertySource {
    /// Entered by hand.
    #[gaeb(value = "manual value")]
    Manual,
    /// From a CAD model.
    #[gaeb(value = "cad value")]
    Cad,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// References that belong together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ReferenceGroup {
    /// Title.
    #[gaeb(path = "Title", format = "text 40")]
    pub title: Option<String>,
    /// The references.
    #[gaeb(path = "*")]
    pub references: Vec<Reference>,
}

/// What a reference of a cost element refers to.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Reference {
    /// An item of a bill of quantities.
    #[gaeb(path = "BoQItemRef")]
    Item(Box<CostReference>),
    /// A category of a bill of quantities, e.g. a trade for budgeting.
    #[gaeb(path = "BoQCtgyRef")]
    ItemCategory(Box<CostReference>),
    /// An element with costs.
    #[gaeb(path = "CostElementRef")]
    Element(Box<CostReference>),
    /// An element without quantity and costs.
    #[gaeb(path = "CategoryElementRef")]
    Category(Box<CostReference>),
    /// An element with a quantity but without costs.
    #[gaeb(path = "DimensionElementRef")]
    Dimension(Box<CostReference>),
    /// A member of the consortium: its identifier.
    #[gaeb(path = "ConsortiumMemberRef/@IDRef", format = "reference")]
    ConsortiumMember(String),
    /// An item of a bill of quantities in another file.
    #[gaeb(path = "ProjectBoQItemRef", forbidden = "50")]
    ProjectItem(ProjectItemReference),
}

/// A reference of a cost element to a part of the same file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CostReference {
    /// Identifier of the part.
    #[gaeb(path = "@IDRef", format = "reference", required = "!<Item>", essential)]
    pub id: Option<String>,
    /// Kind of the reference.
    #[gaeb(path = "@Type")]
    pub kind: Option<ReferenceKind>,
    /// Share in percent.
    #[gaeb(path = "Portion", format = "decimal 9 6")]
    pub portion: Option<String>,
    /// Values that replace those of the item.
    #[gaeb(path = "AddItem", only = "<Item>")]
    pub item: Option<Item>,
}

/// Kind of a reference.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ReferenceKind {
    /// Base.
    #[gaeb(value = "base")]
    Base,
    /// Alternative.
    #[gaeb(value = "alternative")]
    Alternative,
    /// Optional.
    #[gaeb(value = "optional")]
    Optional,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A reference to an item of a bill of quantities in another file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ProjectItemReference {
    /// Name of the bill of quantities.
    #[gaeb(path = "BoQName", format = "text 60", required)]
    pub bill: Option<String>,
    /// The ordinal number of the item.
    #[gaeb(path = "BoQItemRNo", format = "text 20", required)]
    pub number: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}
