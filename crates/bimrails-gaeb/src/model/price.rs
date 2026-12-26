//! Prices, totals and terms of payment.

use bimrails_gaeb_derive::Gaeb;

use crate::calc::{Amount, Compare, Computed};

/// A currency.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Currency {
    /// ISO 4217 code.
    // An order has it in an attribute. The schemas also allow the code as text there.
    #[gaeb(
        path = "@iso +code: Cur/@ISO | Cur",
        values = "Z: EUR",
        format = "!@iso: text 4"
    )]
    pub code: Option<String>,
    /// Name.
    #[gaeb(
        path = "CurLbl",
        forbidden = "Z",
        requires = "code",
        format = "text 50"
    )]
    pub name: Option<String>,
}

/// The unit price of an item, a sub-description or a cost element.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(fields = "<Hourly>: unit | @cost: unit | Z: unit")]
pub struct Price {
    /// Unit price.
    #[gaeb(
        path = "UP",
        before = "<Hourly>: CtlgAssign",
        format = "decimal 13 3",
        required = "Z"
    )]
    pub unit: Option<String>,
    /// Unit price for quantities above 110 % of the tendered quantity.
    #[gaeb(
        path = "UP110",
        only = "<Item> <item>",
        forbidden = "84 89",
        requires = "unit",
        format = "decimal 13 3"
    )]
    pub above_110: Option<String>,
    /// Components of the unit price. Their names are in the bill.
    #[gaeb(path = "UPComp#", requires = "unit", format = "decimal 13 3")]
    pub components: [Option<String>; 6],
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        only = "<Item> <item>",
        requires = "unit",
        format = "3.1: decimal 5 2 | decimal 9 6"
    )]
    pub discount_percent: Option<String>,
}

/// The range of the unit price or of its wage part in a catalogue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PriceRange {
    /// Lowest price.
    #[gaeb(path = "@wage: UPWgFrom | UPFrom", format = "decimal 13 3")]
    pub lowest: Option<String>,
    /// Mean price.
    #[gaeb(path = "@wage: UPWgAvg | UPAvg", format = "decimal 13 3")]
    pub average: Option<String>,
    /// Highest price.
    #[gaeb(path = "@wage: UPWgTo | UPTo", format = "decimal 13 3")]
    pub highest: Option<String>,
}

/// The totals of a bill, a category, a lot group or a cost determination, and the
/// agreed discounts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Totals {
    /// Sum of the content, before any discount.
    #[gaeb(path = "Total", required)]
    pub total: Computed<Option<Amount>>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        excludes = "discount_amount lump_sum",
        format = "3.1: decimal 5 2 | decimal 9 6"
    )]
    pub discount_percent: Option<String>,
    /// Discount as an amount.
    #[gaeb(path = "DiscountAmt", excludes = "lump_sum", format = "decimal 13 2")]
    pub discount_amount: Option<String>,
    /// Total after the discount, if there is one.
    #[gaeb(path = "TotAfterDisc")]
    pub total_after_discount: Computed<Option<Amount>>,
    /// Lump sum, which replaces the total.
    #[gaeb(path = "TotalLSUM", format = "decimal 13 2")]
    pub lump_sum: Option<String>,
    /// VAT rate in percent, for entries that have no rate of their own.
    #[gaeb(path = "VAT", format = "decimal 5 2")]
    pub vat_percent: Option<String>,
    /// Net total: the total after the discount, or the lump sum.
    #[gaeb(path = "TotalNet", since = "3.2")]
    pub total_net: Computed<Option<Amount>>,
    /// Share of each unit price component in the net total.
    #[gaeb(path = "TotalNetUpComp/UpComp#", since = "3.2")]
    pub total_net_components: Computed<[Option<Amount>; 6]>,
    /// Net total and VAT for each VAT rate. Empty if the rate of any part is
    /// unknown.
    #[gaeb(path = "VATPart", since = "3.2")]
    pub vat_parts: Computed<Vec<VatPart>>,
    /// VAT of all rates.
    #[gaeb(path = "VATAmount", since = "3.2")]
    pub vat_amount: Computed<Option<Amount>>,
    /// Net total plus VAT.
    #[gaeb(path = "TotalGross")]
    pub total_gross: Computed<Option<Amount>>,
}

/// Net total and VAT of one VAT rate.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct VatPart {
    /// Net total.
    #[gaeb(path = "TotalNetPart", required)]
    pub total_net: Computed<Option<Amount>>,
    /// VAT, rounded once for the net total of the rate and not per item.
    #[gaeb(path = "VATAmount", required)]
    pub vat_amount: Computed<Option<Amount>>,
    /// VAT rate in percent.
    #[gaeb(path = "@VATPcnt")]
    pub vat_percent: Computed<Option<String>>,
}

/// Compares the parts with the same VAT rate, in any order.
impl Compare for Vec<VatPart> {
    fn differences(&self, result: &Self) -> Vec<(String, String)> {
        let differences = self.iter().filter_map(|own| {
            let has_same_rate =
                |it: &&VatPart| it.vat_percent.differences(&own.vat_percent).is_empty();
            result.iter().find(has_same_rate).map(|result| {
                let net = own.total_net.differences(&result.total_net);
                let vat = own.vat_amount.differences(&result.vat_amount);
                net.into_iter().chain(vat)
            })
        });
        differences.flatten().collect()
    }
}

/// A cash discount (Skonto).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CashDiscount {
    /// Period of payment in days.
    #[gaeb(
        path = "CashDiscDays/@Days",
        excludes = "date",
        format = "positive",
        required = "!+date !+day_kind"
    )]
    pub days: Option<String>,
    /// Which days count.
    #[gaeb(path = "CashDiscDays/@TypeOfDays", excludes = "date")]
    pub day_kind: Option<DayKind>,
    /// Date of payment.
    #[gaeb(path = "CashDiscDate", format = "date")]
    pub date: Option<String>,
    /// Discount in percent.
    #[gaeb(
        path = "DiscountPcnt",
        format = "3.1: decimal 5 2 | decimal 9 6",
        required
    )]
    pub percent: Option<String>,
}

/// Which days count.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum DayKind {
    /// Working days.
    #[gaeb(value = "work days")]
    WorkingDays,
    /// Week days.
    #[gaeb(value = "week days")]
    WeekDays,
    /// Calendar days.
    #[gaeb(value = "calendar days")]
    CalendarDays,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}
