//! Information about the award: procedure, dates, change orders,
//! maintenance, master agreements, cash discounts and wage changes.

use bimrails_gaeb_derive::Gaeb;

use super::{Address, CatalogueAssignment, Currency, Text, YesNo};

/// Information about the award.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct AwardInfo {
    /// Identifier of the bill of quantities, a GUID.
    #[gaeb(
        path = "BoQID",
        since = "3.2",
        forbidden = "85 86 87",
        max_len = "3.2: 36"
    )]
    pub bill_id: Option<String>,
    /// Kind of the procedure (Vergabeart).
    #[gaeb(path = "Cat", forbidden = "84 | 3.2.. 85 86 87")]
    pub procedure: Option<Procedure>,
    /// Special kind of the award.
    #[gaeb(path = "SpecialType", forbidden = "84 | 3.2.. 85 86 87")]
    pub special: Option<SpecialAward>,
    /// Currency.
    #[gaeb(path = ".")]
    pub currency: Option<Currency>,
    /// Date of the bid.
    #[gaeb(path = "BidDate", format = "date")]
    pub bid_date: Option<String>,
    /// Date of the opening of the bids.
    #[gaeb(path = "OpenDate", forbidden = "84 | 3.2.. 85 86 87", format = "date")]
    pub opening_date: Option<String>,
    /// Time of the opening of the bids.
    #[gaeb(
        path = "OpenTime",
        forbidden = "84 | 3.2.. 85 86 87",
        format = "time",
        requires = "opening_date"
    )]
    pub opening_time: Option<String>,
    /// End of the period for the award (Zuschlagsfrist).
    #[gaeb(path = "EvalEnd", forbidden = "84 | 3.2.. 85 86 87", format = "date")]
    pub award_period_end: Option<String>,
    /// Place to hand in the bids.
    #[gaeb(path = "SubmLoc", forbidden = "84 | 3.2.. 85 86 87", max_len = "60")]
    pub submission_place: Option<String>,
    /// Expected start of the construction.
    #[gaeb(path = "CnstStart", forbidden = "84 | 3.2.. 85", format = "date")]
    pub construction_start: Option<String>,
    /// Expected end of the construction.
    #[gaeb(path = "CnstEnd", forbidden = "84 | 3.2.. 85", format = "date")]
    pub construction_end: Option<String>,
    /// Number of the contract.
    #[gaeb(path = "ContrNo", forbidden = "84 | 3.2.. 85", max_len = "20")]
    pub contract_number: Option<String>,
    /// Date of the contract.
    #[gaeb(path = "ContrDate", forbidden = "84 | 3.2.. 85", format = "date")]
    pub contract_date: Option<String>,
    /// Kind of the acceptance of the work (Abnahme).
    #[gaeb(path = "AcceptType", forbidden = "84 | 3.2.. 85", max_len = "60")]
    pub acceptance_kind: Option<String>,
    /// Date of the acceptance of the work.
    #[gaeb(
        path = "AcceptDate",
        forbidden = "84 | 3.2.. 85 86 87",
        format = "date"
    )]
    pub acceptance_date: Option<String>,
    /// Duration of the warranty.
    #[gaeb(
        path = "WarrDur",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "0..99"
    )]
    pub warranty_duration: Option<String>,
    /// Unit of the duration of the warranty.
    #[gaeb(path = "WarrUnit", forbidden = "84 | 3.2.. 85")]
    pub warranty_unit: Option<WarrantyUnit>,
    /// End of the warranty.
    #[gaeb(path = "WarrEnd", forbidden = "84 | 3.2.. 85", format = "date")]
    pub warranty_end: Option<String>,
    /// Performance bond, in percent of the contract sum with change orders.
    #[gaeb(
        path = "PerformPcnt",
        forbidden = "84 | 3.2.. 85",
        digits = "3.1: 5,2 | 9,6"
    )]
    pub performance_bond: Option<String>,
    /// Warranty bond, in percent of the final sum.
    #[gaeb(
        path = "WarrantPcnt",
        forbidden = "84 | 3.2.. 85",
        digits = "3.1: 5,2 | 9,6"
    )]
    pub warranty_bond: Option<String>,
    /// Change orders (Nachträge).
    #[gaeb(path = "COInfo", forbidden = "84 | 3.2.. 85")]
    pub change_orders: Vec<ChangeOrder>,
    /// Maintenance, only for maintenance awards.
    #[gaeb(path = "MaintInfo", forbidden = "84 | 3.2.. 85")]
    pub maintenance: Option<Maintenance>,
    /// Master agreement, only for master agreements (Rahmenvertrag).
    #[gaeb(path = "MastAgrInfo", forbidden = "80 84 | 3.2.. 85")]
    pub master_agreement: Option<MasterAgreement>,
    /// Cash discounts (Skonto).
    #[gaeb(path = "CashDiscount", forbidden = "3.2.. 83", max = "3")]
    pub cash_discounts: Vec<CashDiscount>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84 87")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// Kind of the award procedure (Vergabeart).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Procedure {
    /// Open procedure (offenes Verfahren).
    #[gaeb(value = "OpenProc")]
    OpenProcedure,
    /// Closed procedure (nicht offenes Verfahren).
    #[gaeb(value = "ClosedProc")]
    ClosedProcedure,
    /// Negotiated procedure (Verhandlungsverfahren).
    #[gaeb(value = "NegProc")]
    NegotiatedProcedure,
    /// Negotiated procedure after a public competition.
    #[gaeb(value = "NegProcOpen", since = "3.2")]
    NegotiatedProcedureOpen,
    /// Competitive dialogue (wettbewerblicher Dialog).
    #[gaeb(value = "CompetDialog", since = "3.2")]
    CompetitiveDialogue,
    /// Innovation partnership.
    #[gaeb(value = "InnovationPartnership", since = "3.3")]
    InnovationPartnership,
    /// Public call for bids (öffentliche Ausschreibung).
    #[gaeb(value = "OpenCall")]
    OpenCall,
    /// Restricted call for bids (beschränkte Ausschreibung).
    #[gaeb(value = "SelectCall")]
    SelectiveCall,
    /// Restricted call for bids after a public competition.
    #[gaeb(value = "SelectCallPostOpen", since = "3.2")]
    SelectiveCallAfterCompetition,
    /// Negotiated award (freihändige Vergabe).
    #[gaeb(value = "NegCont")]
    NegotiatedContract,
    /// International NATO call for bids.
    #[gaeb(value = "IntNATO")]
    InternationalNato,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Special kind of an award.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum SpecialAward {
    /// Maintenance.
    #[gaeb(value = "Maint")]
    Maintenance,
    /// Master agreement (Rahmenvertrag).
    #[gaeb(value = "MastAgree")]
    MasterAgreement,
    /// Master agreement for maintenance.
    #[gaeb(value = "MastMaintAgree")]
    MaintenanceMasterAgreement,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Unit of the duration of a warranty.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum WarrantyUnit {
    /// Months.
    #[gaeb(value = "Months")]
    Months,
    /// Years.
    #[gaeb(value = "Years")]
    Years,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A change order (Nachtrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ChangeOrder {
    /// Number.
    #[gaeb(path = "CONo", key, required, format = "integer", range = "0..999")]
    pub number: Option<String>,
    /// Exchange phase of the change order.
    #[gaeb(path = "COPhase")]
    pub phase: Option<ChangeOrderPhase>,
    /// Status.
    #[gaeb(path = "COStatus")]
    pub status: Option<ChangeOrderStatus>,
    /// Who initiated the change order.
    #[gaeb(path = "COInit")]
    pub initiator: Option<Initiator>,
    /// Reasons.
    #[gaeb(path = "COReas", role = "formatted")]
    pub reasons: Option<Text>,
    /// Name of the bill of quantities of the contract.
    #[gaeb(path = "RefBoQCOInfo", max_len = "60")]
    pub contract_bill: Option<String>,
    /// Date of the award of the change order.
    #[gaeb(path = "CODate", format = "date")]
    pub date: Option<String>,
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

/// The change order (Nachtrag) a part of a bill belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ChangeOrderMark {
    /// Number of the change order.
    #[gaeb(
        path = "CONo",
        refers = "ChangeOrder",
        format = "integer",
        range = "0..999",
        requires = "status"
    )]
    pub number: Option<String>,
    /// Status of the change order.
    #[gaeb(path = "COStatus", requires = "number")]
    pub status: Option<ChangeOrderStatus>,
}

/// Exchange phase of a change order.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ChangeOrderPhase {
    /// Request for a change order bid.
    #[gaeb(value = "CallChangOrder")]
    Request,
    /// Change order bid.
    #[gaeb(value = "SupplBid")]
    Bid,
    /// Agreement on the change order.
    #[gaeb(value = "SupplAgree")]
    Agreement,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Who initiated something.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Initiator {
    /// The client.
    #[gaeb(value = "Owner")]
    Owner,
    /// The contractor.
    #[gaeb(value = "Contractor")]
    Contractor,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Information about a maintenance award.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Maintenance {
    /// Kind of the maintenance.
    #[gaeb(path = "MaintType", required)]
    pub kind: Option<MaintenanceKind>,
    /// How the order is processed.
    #[gaeb(path = "ProcessType", required)]
    pub process: Option<MaintenanceProcess>,
    /// Date the order is handed over.
    #[gaeb(path = "ContrTransDate", format = "date")]
    pub handover_date: Option<String>,
    /// Time the order is handed over.
    #[gaeb(path = "ContrTransTime", format = "time", requires = "handover_date")]
    pub handover_time: Option<String>,
    /// Who orders for whom.
    #[gaeb(path = "ContrLaw")]
    pub law: Option<OrderLaw>,
    /// Urgency.
    #[gaeb(path = "Deadline")]
    pub urgency: Option<Urgency>,
}

/// Kind of a maintenance.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum MaintenanceKind {
    /// Maintenance.
    #[gaeb(value = "Maint")]
    Maintenance,
    /// Repair.
    #[gaeb(value = "Repair")]
    Repair,
    /// Modernisation.
    #[gaeb(value = "Modern")]
    Modernisation,
    /// Warranty.
    #[gaeb(value = "Warr")]
    Warranty,
    /// Cancellation of an order.
    #[gaeb(value = "Cancelorder")]
    Cancellation,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// How a maintenance order is processed.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum MaintenanceProcess {
    /// Standard contract.
    #[gaeb(value = "StandCon")]
    StandardContract,
    /// Insurance claim.
    #[gaeb(value = "InsurClaim")]
    InsuranceClaim,
    /// Inspection of a vacated flat.
    #[gaeb(value = "FinApartInsp")]
    FlatInspection,
    /// Invoice to the tenant.
    #[gaeb(value = "InvoicToTen")]
    InvoiceToTenant,
    /// Bill to a third party.
    #[gaeb(value = "ThirdPartyBill")]
    ThirdPartyBill,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Who orders maintenance for whom.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum OrderLaw {
    /// The owner for itself.
    #[gaeb(value = "OwnForOwn")]
    OwnerForOwner,
    /// The owner for a third party.
    #[gaeb(value = "OwnForThi")]
    OwnerForThirdParty,
    /// A third party for a third party.
    #[gaeb(value = "ThiForThi")]
    ThirdPartyForThirdParty,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Urgency of a maintenance order.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Urgency {
    /// Immediately.
    #[gaeb(value = "Imm")]
    Immediately,
    /// Rush.
    #[gaeb(value = "Rush")]
    Rush,
    /// As arranged.
    #[gaeb(value = "AsArr")]
    AsArranged,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A master agreement (Rahmenvertrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MasterAgreement {
    /// Bids above or below the prices are asked for (Auf- und
    /// Abgebotsverfahren).
    #[gaeb(path = "BidUpDown", values = "3.2..: Yes")]
    pub bidding_up_down: Option<YesNo>,
    /// Name of the work.
    #[gaeb(
        path = "MastAgrLbl",
        required = "3.1",
        plain = "3.1",
        max_len = "3.1: 60"
    )]
    pub label: Option<Text>,
    /// Number of the measure.
    #[gaeb(path = "MastAgrNo", since = "3.2", max_len = "60")]
    pub number: Option<String>,
    /// Description of the work categories and their expected yearly value.
    #[gaeb(path = "Descrip", since = "3.2", role = "formatted")]
    pub description: Option<Text>,
    /// Start.
    #[gaeb(path = "MastAgrBeg", required = "3.1", format = "date")]
    pub start: Option<String>,
    /// Duration in months.
    #[gaeb(
        path = "MastAgrDur",
        format = "integer",
        range = "1..99",
        excludes = "end",
        either = "3.1: end"
    )]
    pub duration: Option<String>,
    /// End.
    #[gaeb(path = "MastAgrEnd", format = "date")]
    pub end: Option<String>,
    /// Date of the agreement.
    #[gaeb(path = "MastAgrDate", format = "date")]
    pub date: Option<String>,
    /// Version of the agreement.
    #[gaeb(path = "MastAgrVers", max_len = "20")]
    pub version: Option<String>,
    /// Total value of the orders.
    #[gaeb(path = "TotContrVal", digits = "13,2")]
    pub total_value: Option<String>,
    /// Least value of an order, the limit for very small orders.
    #[gaeb(path = "MinContrVal", digits = "13,2")]
    pub minimum_value: Option<String>,
    /// Markup for very small orders, in percent.
    #[gaeb(path = "MinContrAwd", digits = "5,2")]
    pub minimum_markup: Option<String>,
    /// Greatest value of an order.
    #[gaeb(path = "MaxContrVal", digits = "13,2")]
    pub maximum_value: Option<String>,
    /// Share of the orders per master agreement, in percent.
    #[gaeb(
        path = "ContrValCode/Percent",
        digits = "3.1: 5,2 | 9,6",
        requires = "agreement_count"
    )]
    pub order_share: Option<String>,
    /// Number of master agreements.
    #[gaeb(
        path = "ContrValCode/Number",
        format = "integer",
        range = "1..99999",
        requires = "order_share"
    )]
    pub agreement_count: Option<String>,
    /// Address of the awarding agency.
    #[gaeb(path = "AwardAgencyAdr", since = "3.2")]
    pub awarding_agency: Option<Address>,
    /// The party that needs the work (Bedarfsträger).
    #[gaeb(path = "CostResponsible", since = "3.2")]
    pub requester: Option<Text>,
}

/// A cash discount (Skonto).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CashDiscount {
    /// Period of payment in days.
    #[gaeb(path = "CashDiscDays", excludes = "date", either = "date")]
    pub days: Option<PaymentDays>,
    /// Date of payment.
    #[gaeb(path = "CashDiscDate", format = "date")]
    pub date: Option<String>,
    /// Discount in percent.
    #[gaeb(path = "DiscountPcnt", required, digits = "3.1: 5,2 | 9,6")]
    pub percent: Option<String>,
}

/// A period of payment in days.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct PaymentDays {
    /// Number of days.
    #[gaeb(path = "@Days", format = "integer", range = "1..")]
    pub days: Option<String>,
    /// Which days count.
    #[gaeb(path = "@TypeOfDays")]
    pub kind: Option<DayKind>,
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
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Information about an individual order of a master agreement
/// (Einzelauftrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct IndividualOrder {
    /// Who gives information.
    #[gaeb(path = "InfoPerson", max_len = "80")]
    pub contact: Option<String>,
    /// Who signs the time sheets (Stundenlohnzettel).
    #[gaeb(path = "AttestPerson", max_len = "80")]
    pub attestor: Option<String>,
    /// Where the work is done.
    #[gaeb(path = "CnstSiteLoc")]
    pub location: Option<Text>,
}

/// A change of the wages (Lohnänderung) and the prices it applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct WageChange {
    /// Name of the relevant wage.
    #[gaeb(path = "LblRefWage", required, max_len = "120")]
    pub reference_wage: Option<String>,
    /// Reduction of the prices in percent.
    #[gaeb(path = "RedPriceComp", digits = "3.1: 5,2 | 9,6")]
    pub price_reduction: Option<String>,
    /// The parts of the bill and their factors.
    #[gaeb(path = ".", required)]
    pub groups: Vec<WageChangeGroup>,
}

/// Parts of a bill and the factor of the wage change for them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct WageChangeGroup {
    /// The parts.
    #[gaeb(children, required)]
    pub parts: Vec<WageChangePart>,
    /// Factor of the wage change.
    #[gaeb(path = "WgChangeRate", required = "3.1 84", digits = "6,4")]
    pub factor: Option<String>,
}

/// A part of a bill a wage change applies to.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum WageChangePart {
    /// A bill of quantities.
    #[gaeb(path = "RefBoQ/@IDRef", format = "idref", refers = "BillOfQuantities")]
    BillOfQuantities(String),
    /// A lot.
    #[gaeb(path = "RefLotNo/@IDRef", format = "idref", refers = "Category")]
    Lot(String),
    /// A lot group.
    #[gaeb(path = "RefLotGrNo/@IDRef", format = "idref", refers = "LotGroup")]
    LotGroup(String),
    /// An item.
    #[gaeb(path = "RefItem/@IDRef", format = "idref", refers = "Item")]
    Item(String),
}
