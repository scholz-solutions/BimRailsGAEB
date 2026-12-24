//! Catalogues and other lists of a bill of quantities, and the references
//! to their entries.

use bimrails_gaeb_derive::Gaeb;

use super::Text;

/// Assignment to an entry of a catalogue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CatalogueAssignment {
    /// Identifier of the catalogue.
    #[gaeb(path = "CtlgID", required, max_len = "100")]
    pub catalogue_id: Option<String>,
    /// Key of the entry.
    #[gaeb(path = "CtlgCode", required, max_len = "100")]
    pub code: Option<String>,
    /// Quantity assigned to the entry.
    #[gaeb(path = "Quantity", since = "3.3", digits = "16,6")]
    pub quantity: Option<String>,
    /// Whether the quantity is absolute or a percentage.
    #[gaeb(path = "Quantity/@Type", since = "3.3", requires = "quantity")]
    pub quantity_kind: Option<QuantityKind>,
}

/// Kind of a catalogue quantity.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum QuantityKind {
    /// Absolute quantity.
    #[gaeb(value = "Absolut")]
    Absolute,
    /// Percentage.
    #[gaeb(value = "Pct")]
    Percent,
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
    #[gaeb(
        value = "cost group DIN 276-1 2008-12",
        since = "3.1-2009",
        instead = "Miscellaneous"
    )]
    CostGroupDin276_2008,
    /// Cost groups of DIN 276, 2018-12.
    #[gaeb(
        value = "cost group DIN 276 2018-12",
        since = "3.3",
        instead = "Miscellaneous"
    )]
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
    #[gaeb(value = "BIM", since = "3.3", instead = "Miscellaneous")]
    Bim,
    /// Miscellaneous.
    #[gaeb(value = "miscellaneous")]
    Miscellaneous,
    /// Any other kind; written from 3.3.
    #[gaeb(other = "3.3..", instead = "Miscellaneous")]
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
    #[gaeb(path = "@Key", required)]
    pub key: Option<String>,
    /// Description.
    #[gaeb(path = "CostDescription")]
    pub description: Option<Text>,
    /// Unit.
    #[gaeb(path = "CostTypeUnit", max_len = "4")]
    pub unit: Option<String>,
    /// Markup in percent.
    #[gaeb(path = "Markup", digits = "9,6")]
    pub markup: Option<String>,
}

/// A sustainability indicator that items use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct SustainabilityIndicatorInfo {
    /// Key, used by the indicators of the items.
    #[gaeb(path = "@Key", required, max_len = "50")]
    pub key: Option<String>,
    /// Description.
    #[gaeb(path = "IndicatorInfo/Desc", wrapper, max_len = "256")]
    pub description: Option<String>,
}
