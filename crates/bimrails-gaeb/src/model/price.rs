//! Prices and totals, as given; nothing is calculated.

use bimrails_gaeb_derive::{Gaeb, python};

/// A currency.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Currency {
    /// ISO 4217 code.
    #[gaeb(path = "Cur", max_len = "4")]
    pub code: Option<String>,
    /// Name.
    #[gaeb(path = "CurLbl", max_len = "50", requires = "code")]
    pub label: Option<String>,
}

/// The unit price of an item or a sub-description.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Price {
    /// Unit price.
    #[gaeb(path = "UP", digits = "13,3")]
    pub unit: Option<String>,
    /// Unit price for quantities above 110 %.
    #[gaeb(
        path = "UP110",
        only = "<Item>",
        forbidden = "84",
        digits = "13,3",
        requires = "unit"
    )]
    pub above_110: Option<String>,
    /// The components of the unit price; the bill has their names.
    #[gaeb(path = "UPComp#", digits = "13,3", requires = "unit")]
    pub components: [Option<String>; 6],
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        only = "<Item>",
        digits = "3.1: 5,2 | 9,6",
        requires = "unit"
    )]
    pub discount_percent: Option<String>,
}

/// The range of the unit price or of its wage part in a catalogue.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PriceRange {
    /// Lowest price.
    #[gaeb(path = "@wage: UPWgFrom | UPFrom", digits = "13,3")]
    pub lowest: Option<String>,
    /// Mean price.
    #[gaeb(path = "@wage: UPWgAvg | UPAvg", digits = "13,3")]
    pub average: Option<String>,
    /// Highest price.
    #[gaeb(path = "@wage: UPWgTo | UPTo", digits = "13,3")]
    pub highest: Option<String>,
}

/// Totals of a bill, a category or a lot group, as given; nothing is
/// calculated.
#[python]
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

/// Net totals of the unit price components.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ComponentTotals {
    /// The totals, one per component.
    #[gaeb(path = "UpComp#", digits = "13,2")]
    pub components: [Option<String>; 6],
}

/// Net total and VAT amount of one VAT rate.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct VatPart {
    /// Net total.
    #[gaeb(path = "TotalNetPart", required, digits = "13,2")]
    pub total_net: Option<String>,
    /// VAT amount.
    #[gaeb(path = "VATAmount", required, digits = "13,2")]
    pub vat_amount: Option<String>,
    /// VAT rate in percent.
    #[gaeb(path = "@VATPcnt", digits = "5,2")]
    pub vat_percent: Option<String>,
}
