//! Invoices and their audit.

use bimrails_gaeb_derive::Gaeb;

use super::{AdditionalText, CashDiscount, Currency, NamedAddress, YesNo};

/// An invoice (Rechnung) for construction work, or of a supplier in an
/// `Order`.
///
/// Its amounts are not calculated, because the client defines how they follow from
/// the bill of quantities.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "89B: number service_start service_end issuer | @previous: number date kind vat_amount total_net | @trade: number date currency legal_text value_date additional_texts totals cash_discounts total_gross"
)]
pub struct Invoice {
    /// Number. In a supplement, it is that of the electronic invoice that the file belongs to.
    #[gaeb(
        path = "@trade @previous: InvoiceNo | 89B: InvoiceHeader/RefInvoiceNo | InvoiceHeader/InvoiceNo",
        format = "!@trade !@previous !89B: text 80",
        required = "!89B"
    )]
    pub number: Option<String>,
    /// Date.
    #[gaeb(
        path = "@trade @previous: InvoiceDate | InvoiceHeader/InvoiceDate",
        before = "@previous: InvoiceNo",
        format = "date",
        required
    )]
    pub date: Option<String>,
    /// Kind.
    #[gaeb(
        path = "@previous: InvoiceType | InvoiceHeader/InvoiceType",
        before = "@previous: InvoiceNo",
        required
    )]
    pub kind: Option<InvoiceKind>,
    /// Whether it is a credit note (Gutschrift).
    #[gaeb(path = "InvoiceHeader/CreditNote", values = "Yes")]
    pub credit_note: Option<YesNo>,
    /// Which work the invoices of a series contain.
    #[gaeb(path = "InvoiceHeader/SettlementType")]
    pub settlement: Option<Settlement>,
    /// Position in the series, e.g. 3 for the third interim invoice.
    #[gaeb(path = "InvoiceHeader/SequentialNo", format = "integer")]
    pub sequence_number: Option<String>,
    /// First day of the work.
    #[gaeb(
        path = "InvoiceHeader/ServiceProvisionStartDate",
        format = "date",
        required = "!89B | +number | +service_end"
    )]
    pub service_start: Option<String>,
    /// Last day of the work.
    #[gaeb(
        path = "InvoiceHeader/ServiceProvisionEndDate",
        format = "date",
        required = "!89B | +number | +service_start"
    )]
    pub service_end: Option<String>,
    /// Who issues the invoice.
    #[gaeb(path = "InvoiceCreator", role = "invoice", required)]
    pub issuer: Option<NamedAddress>,
    /// Who receives the invoice.
    #[gaeb(path = "InvoiceRecipient", role = "invoice", required)]
    pub recipient: Option<NamedAddress>,
    /// Results of the audit.
    #[gaeb(path = "CheckNote")]
    pub audit_notes: Vec<AuditNote>,
    /// Budget item of the client (Haushaltsstelle).
    #[gaeb(path = "BudgetDept")]
    pub budget_item: Option<String>,
    /// Booking number.
    #[gaeb(path = "BookingNo")]
    pub booking_number: Option<String>,
    /// Note about an enclosed quantity determination.
    #[gaeb(path = "QuantityDeterminationRemark")]
    pub quantity_determination_note: Option<String>,
    /// The amounts that lead to the total, in the order of their calculation.
    #[gaeb(path = "InvoiceShare", required)]
    pub shares: Vec<InvoiceShare>,
    /// Currency.
    #[gaeb(path = ".", role = "iso", only = "@trade", required)]
    pub currency: Option<Currency>,
    /// Texts required by law.
    #[gaeb(path = "StandardText", only = "@trade")]
    pub legal_text: Option<String>,
    /// Date from which on the periods of payment count (Valuta).
    #[gaeb(path = "ValutaDate", only = "@trade", format = "date")]
    pub value_date: Option<String>,
    /// Additional texts. Those of other invoices are in the field `award_texts` of the
    /// document.
    #[gaeb(path = "@trade: AddText", only = "@trade")]
    pub additional_texts: Vec<AdditionalText>,
    /// Sum of the items for each VAT rate.
    #[gaeb(path = "Totals", only = "@trade")]
    pub totals: Vec<InvoiceTotal>,
    /// Cash discounts (Skonto) and periods of payment.
    #[gaeb(path = "@trade: CashDiscount | Terms", most = "!@trade: 3")]
    pub cash_discounts: Vec<CashDiscount>,
    /// Payments received so far.
    #[gaeb(path = "PaymentMade")]
    pub payments: Vec<Payment>,
    /// Invoices issued before this one.
    #[gaeb(path = "InvoiceMadeOut", role = "previous")]
    pub previous_invoices: Vec<Invoice>,
    /// VAT of a previous invoice.
    #[gaeb(
        path = "TotalVAT",
        only = "@previous",
        before = "@previous: InvoiceDate",
        format = "decimal 13 2",
        required
    )]
    pub vat_amount: Option<String>,
    /// Net total of a previous invoice.
    #[gaeb(
        path = "Total",
        only = "@previous",
        before = "@previous: InvoiceDate",
        format = "decimal 13 2",
        required
    )]
    pub total_net: Option<String>,
    /// Gross total.
    #[gaeb(
        path = "@trade: InvoiceTotalsGross | TotalGross",
        before = "@trade: CashDiscount",
        format = "decimal 13 2",
        required
    )]
    pub total_gross: Option<String>,
}

/// Kind of an invoice.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum InvoiceKind {
    /// Interim invoice (Abschlagsrechnung).
    #[gaeb(value = "deduction")]
    Interim,
    /// Final invoice (Schlussrechnung).
    #[gaeb(value = "final account")]
    Final,
    /// Final invoice for a part of the work (Teilschlussrechnung).
    #[gaeb(value = "part final account")]
    PartialFinal,
    /// Advance payment (Vorauszahlung).
    #[gaeb(value = "advance payment")]
    AdvancePayment,
    /// The only invoice (Einzelrechnung).
    #[gaeb(value = "single invoice")]
    Single,
    /// Draft for the audit (Entwurf, Prüfrechnung).
    #[gaeb(value = "pro forma invoice")]
    Draft,
    /// Audited invoice (geprüfte Rechnung).
    #[gaeb(value = "reviewed invoice")]
    Audited,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Which work the invoices of a series contain.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Settlement {
    /// All work so far (kumuliert).
    #[gaeb(value = "accumulated")]
    Accumulated,
    /// Only the work of the period.
    #[gaeb(value = "periodic")]
    Periodic,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The result of an audit (Prüfvermerk) of an invoice or one of its items.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct AuditNote {
    /// Whether it is approved.
    #[gaeb(path = "State", required)]
    pub status: Option<AuditStatus>,
    /// Date.
    #[gaeb(path = "CheckDate", format = "date", required)]
    pub date: Option<String>,
    /// Text.
    #[gaeb(path = "Annotation", format = "text 256", required)]
    pub text: Option<String>,
}

/// Whether an invoice or an item is approved.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum AuditStatus {
    /// Approved.
    #[gaeb(value = "approved")]
    Approved,
    /// Partially approved.
    #[gaeb(value = "partially approved")]
    PartiallyApproved,
    /// Not approved.
    #[gaeb(value = "unapproved")]
    NotApproved,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// An amount that leads to the total of an invoice (Rechnungsanteil), such as the
/// price of the work, a retention or a subtotal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct InvoiceShare {
    /// Kind.
    #[gaeb(path = "InvoiceShareType", required)]
    pub kind: Option<InvoiceShareKind>,
    /// Name.
    #[gaeb(path = "Description", format = "text 256", required)]
    pub name: Option<String>,
    /// The amount.
    #[gaeb(
        path = "Total",
        excludes = "percent",
        format = "decimal 13 2",
        required = "!+percent"
    )]
    pub amount: Option<String>,
    /// The amount in percent.
    #[gaeb(path = "Percent", format = "decimal 9 6")]
    pub percent: Option<String>,
    /// Whether it is a counterclaim (Gegenforderung), which is deducted.
    #[gaeb(path = "CounterClaim", values = "Yes")]
    pub counterclaim: Option<YesNo>,
}

/// Kind of an amount in an invoice.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum InvoiceShareKind {
    /// Basic amount (Grundbetrag).
    #[gaeb(value = "basic amount")]
    BasicAmount,
    /// Retention for the performance of the contract (Sicherheitseinbehalt
    /// Vertragserfüllung).
    #[gaeb(value = "security deposit for fulfillment of a contract")]
    PerformanceRetention,
    /// Retention for claims for defects (Sicherheitseinbehalt Mängelansprüche).
    #[gaeb(value = "security deposit for requirements off defects")]
    DefectsRetention,
    /// Security (Sicherheitsleistung).
    #[gaeb(value = "security deposit")]
    Security,
    /// Contract penalty (Vertragsstrafe).
    #[gaeb(value = "contract penalty")]
    ContractPenalty,
    /// Construction sign (Bautafel).
    #[gaeb(value = "construction sign building-blackboard")]
    ConstructionSign,
    /// Electricity on the site (Baustrom).
    #[gaeb(value = "power consumed on site")]
    Electricity,
    /// Water.
    #[gaeb(value = "water")]
    Water,
    /// Cleaning (Reinigung).
    #[gaeb(value = "preparation")]
    Cleaning,
    /// Builder's risk insurance (Bauwesenversicherung).
    #[gaeb(value = "insurance against builder's risk")]
    BuildersRiskInsurance,
    /// Withholding tax on construction work (Bauabzugssteuer).
    #[gaeb(value = "construction withholding tax")]
    ConstructionWithholdingTax,
    /// Other deduction (sonstiger Abzug).
    #[gaeb(value = "other type of discount")]
    OtherDeduction,
    /// Sum of the payments so far.
    #[gaeb(value = "amount payments received")]
    PaymentsReceived,
    /// Sum of the invoices so far.
    #[gaeb(value = "amount invoices")]
    PreviousInvoices,
    /// Sum of the outstanding amounts.
    #[gaeb(value = "outstanding amount")]
    Outstanding,
    /// Subtotal (Zwischensumme).
    #[gaeb(value = "subtotal")]
    Subtotal,
    /// Surcharge for very small orders (Kleinstauftragszuschlag STLB-BauZ).
    #[gaeb(value = "small contract extra amount")]
    SmallOrderSurcharge,
    /// Surcharge or deduction in percent (STLB-BauZ).
    #[gaeb(value = "percentage extra or deduction amount")]
    PercentageAdjustment,
    /// Discount (Nachlass).
    #[gaeb(value = "discount")]
    Discount,
    /// VAT.
    #[gaeb(value = "VAT")]
    Vat,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A payment that was made (geleistete Zahlung).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Payment {
    /// VAT.
    #[gaeb(path = "TotalVAT", format = "decimal 13 2", required)]
    pub vat_amount: Option<String>,
    /// Deducted cash discount (Skonto).
    #[gaeb(path = "DiscountAmt", format = "decimal 13 2")]
    pub cash_discount: Option<String>,
    /// VAT of the cash discount.
    #[gaeb(path = "DiscountVATAmt", format = "decimal 13 2")]
    pub cash_discount_vat: Option<String>,
    /// Net total.
    #[gaeb(path = "Total", format = "decimal 13 2", required)]
    pub total_net: Option<String>,
    /// Date.
    #[gaeb(path = "PaymentDate", format = "date", required)]
    pub date: Option<String>,
    /// Kind of the paid invoice.
    #[gaeb(path = "InvoiceType")]
    pub invoice_kind: Option<InvoiceKind>,
    /// Number of the paid invoice.
    #[gaeb(path = "InvoiceNo", required)]
    pub invoice_number: Option<String>,
    /// Number of the payment.
    #[gaeb(path = "PaymentNo")]
    pub number: Option<String>,
    /// Note.
    #[gaeb(path = "PaymentNote")]
    pub note: Option<String>,
}

/// The sum of the items with one VAT rate, as stated by the supplier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct InvoiceTotal {
    /// VAT rate in percent.
    #[gaeb(path = "VATRate", format = "decimal 5 2", required)]
    pub vat_percent: Option<String>,
    /// Sum of the items.
    #[gaeb(path = "ItemTotal", format = "decimal 13 2", required)]
    pub total: Option<String>,
}
