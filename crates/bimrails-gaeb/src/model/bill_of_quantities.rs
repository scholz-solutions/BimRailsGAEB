//! The bill of quantities, its levels and totals.

use bimrails_gaeb_derive::Gaeb;

use super::{Item, MultilineText, YesNo};

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct BillOfQuantities {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// Name, breakdown and totals.
    #[gaeb(path = "BoQInfo")]
    pub info: BillOfQuantitiesInfo,
    /// Top level content.
    #[gaeb(path = "BoQBody", one_of)]
    pub content: Content,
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
    /// Which texts the bill contains.
    #[gaeb(path = "OutlCompl", required = "!84", forbidden = "84")]
    pub outline_completeness: Option<TextCompleteness>,
    /// Structure of the reference numbers, from the top level to the item.
    #[gaeb(path = "BoQBkdn", min = "1", max = "7")]
    pub breakdown: Vec<Breakdown>,
    /// Totals.
    #[gaeb(path = "Totals", required = "3.1 84", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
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

/// Totals of a bill or a category, as given; nothing is calculated.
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

/// The content of one level: either categories or items.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(one_of)]
pub enum Content {
    /// Sub-categories.
    #[gaeb(path = "BoQCtgy")]
    Categories(Vec<Category>),
    /// Items.
    #[gaeb(path = "Itemlist/Item")]
    Items(Vec<Item>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Items(Vec::new())
    }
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
    /// Sub-categories or items.
    #[gaeb(path = "BoQBody", one_of)]
    pub content: Content,
    /// Totals.
    #[gaeb(path = "Totals", required = "84 | 3.2.. 86 87", forbidden = "3.2.. 83")]
    pub totals: Option<Totals>,
}
