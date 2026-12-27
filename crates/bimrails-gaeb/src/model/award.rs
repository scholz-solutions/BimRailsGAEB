//! Information about the award: procedure, dates, change orders, maintenance,
//! master agreements and wage changes.

use bimrails_gaeb_derive::Gaeb;

use super::{Address, CashDiscount, CatalogueAssignment, Currency, PartyRole, Text, YesNo};

/// Information about the award.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "31: bill_id | 84: bill_id currency bid_date cash_discounts | 3.2.. 85: currency bid_date cash_discounts catalogue_assignments | 83Z: procedure currency opening_date opening_time award_period_end submission_place master_agreement catalogue_assignments | 84Z: bid_date | 86ZR: procedure currency bid_date master_agreement | 86ZE: construction_start construction_end contract_number contract_date"
)]
pub struct AwardInfo {
    /// Identifier of the bill of quantities, a GUID.
    #[gaeb(
        path = "31: BoQ/RefBoQID | BoQID",
        since = "3.2",
        forbidden = "86 87",
        format = "3.2: text 36"
    )]
    pub bill_id: Option<String>,
    /// Kind of the procedure (Vergabeart).
    #[gaeb(path = "Cat", forbidden = "3.2.. 86 87 !86ZR", required = "Z")]
    pub procedure: Option<Procedure>,
    /// Special kind of the award.
    #[gaeb(path = "SpecialType", forbidden = "3.2.. 86 87")]
    pub special: Option<SpecialAward>,
    /// Currency.
    #[gaeb(path = ".", required = "Z")]
    pub currency: Option<Currency>,
    /// Date of the bid.
    #[gaeb(path = "BidDate", format = "date", required = "84Z 86ZR")]
    pub bid_date: Option<String>,
    /// Date of the opening of the bids.
    #[gaeb(path = "OpenDate", forbidden = "3.2.. 86 87", format = "date")]
    pub opening_date: Option<String>,
    /// Time of the opening of the bids.
    #[gaeb(
        path = "OpenTime",
        forbidden = "3.2.. 86 87",
        requires = "opening_date",
        format = "time"
    )]
    pub opening_time: Option<String>,
    /// End of the period for the award (Zuschlagsfrist).
    #[gaeb(path = "EvalEnd", forbidden = "3.2.. 86 87", format = "date")]
    pub award_period_end: Option<String>,
    /// Place to submit the bids.
    #[gaeb(path = "SubmLoc", forbidden = "3.2.. 86 87", format = "text 60")]
    pub submission_place: Option<String>,
    /// Expected start of the construction.
    #[gaeb(path = "CnstStart", format = "date")]
    pub construction_start: Option<String>,
    /// Expected end of the construction.
    #[gaeb(path = "CnstEnd", format = "date")]
    pub construction_end: Option<String>,
    /// Number of the contract.
    #[gaeb(path = "ContrNo", format = "text 20", required = "86ZE")]
    pub contract_number: Option<String>,
    /// Date of the contract.
    #[gaeb(path = "ContrDate", format = "date", required = "86ZE")]
    pub contract_date: Option<String>,
    /// Kind of the acceptance of the work (Abnahme).
    #[gaeb(path = "AcceptType", format = "text 60")]
    pub acceptance_kind: Option<String>,
    /// Date of the acceptance of the work.
    #[gaeb(path = "AcceptDate", forbidden = "3.2.. 86 87", format = "date")]
    pub acceptance_date: Option<String>,
    /// Duration of the warranty.
    #[gaeb(path = "WarrDur", format = "range 0 99")]
    pub warranty_duration: Option<String>,
    /// Unit of the duration of the warranty.
    #[gaeb(path = "WarrUnit")]
    pub warranty_unit: Option<WarrantyUnit>,
    /// End of the warranty.
    #[gaeb(path = "WarrEnd", format = "date")]
    pub warranty_end: Option<String>,
    /// Performance bond, in percent of the contract sum with change orders.
    #[gaeb(path = "PerformPcnt", format = "3.1: decimal 5 2 | decimal 9 6")]
    pub performance_bond: Option<String>,
    /// Warranty bond, in percent of the final sum.
    #[gaeb(path = "WarrantPcnt", format = "3.1: decimal 5 2 | decimal 9 6")]
    pub warranty_bond: Option<String>,
    /// Change orders (Nachträge).
    #[gaeb(path = "COInfo")]
    pub change_orders: Vec<ChangeOrder>,
    /// Maintenance, only for maintenance awards.
    #[gaeb(path = "MaintInfo")]
    pub maintenance: Option<Maintenance>,
    /// Master agreement, only for master agreements (Rahmenvertrag).
    #[gaeb(path = "MastAgrInfo", forbidden = "80", required = "Z")]
    pub master_agreement: Option<MasterAgreement>,
    /// Cash discounts (Skonto).
    #[gaeb(path = "CashDiscount", forbidden = "3.2.. 83", most = "3")]
    pub cash_discounts: Vec<CashDiscount>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "87")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// Kind of the award procedure (Vergabeart).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Procedure {
    /// Open procedure (offenes Verfahren).
    #[gaeb(value = "OpenProc", only = "!Z")]
    OpenProcedure,
    /// Restricted procedure (nicht offenes Verfahren).
    #[gaeb(value = "ClosedProc", only = "!Z")]
    RestrictedProcedure,
    /// Negotiated procedure (Verhandlungsverfahren).
    #[gaeb(value = "NegProc", only = "!Z")]
    NegotiatedProcedure,
    /// Negotiated procedure after a public competition.
    #[gaeb(value = "NegProcOpen", only = "3.2.. !Z")]
    NegotiatedProcedureOpen,
    /// Competitive dialogue (wettbewerblicher Dialog).
    #[gaeb(value = "CompetDialog", only = "3.2.. !Z")]
    CompetitiveDialogue,
    /// Innovation partnership.
    #[gaeb(value = "InnovationPartnership", only = "3.3.. !Z")]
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
    #[gaeb(value = "IntNATO", only = "!Z")]
    InternationalNato,
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A change order (Nachtrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ChangeOrder {
    /// Number: 1 for the first change order (Nachtrag). 0 stands for the main contract
    /// (Hauptauftrag) and 999 for all work ordered so far.
    #[gaeb(path = "CONo", format = "range 0 999", required)]
    pub number: Option<String>,
    /// Step of the negotiation of the change order.
    #[gaeb(path = "COPhase")]
    pub phase: Option<ChangeOrderPhase>,
    /// Status.
    #[gaeb(path = "COStatus")]
    pub status: Option<ChangeOrderStatus>,
    /// Who initiated the change order.
    #[gaeb(path = "COInit", values = "Owner Contractor")]
    pub initiator: Option<PartyRole>,
    /// Reasons.
    #[gaeb(path = "COReas", role = "formatted")]
    pub reasons: Option<Text>,
    /// Name of the bill of quantities of the contract.
    #[gaeb(path = "RefBoQCOInfo", format = "text 60")]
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
    /// Accepted in principle; the price is still open (sachlich anerkannt).
    #[gaeb(value = "FormAckn")]
    AcceptedInPrinciple,
    /// Identified (erkannt).
    #[gaeb(value = "Recog")]
    Identified,
    /// Objection to the rejection (Widerspruch zur Ablehnung).
    #[gaeb(value = "ObjToRecj")]
    ObjectionToRejection,
    /// Approved (genehmigt).
    #[gaeb(value = "Approved")]
    Approved,
    /// Rejected (abgelehnt).
    #[gaeb(value = "Rejected")]
    Rejected,
    /// Withdrawn (zurückgezogen).
    #[gaeb(value = "Withdrawn")]
    Withdrawn,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// The change order (Nachtrag) a part of a bill belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ChangeOrderMark {
    /// Number of the change order. For 0 and 999, see [`ChangeOrder`].
    #[gaeb(
        path = "CONo",
        requires = "!<Remark> !<PerformanceDescription>: status",
        format = "range 0 999"
    )]
    pub number: Option<String>,
    /// Status of the change order. A remark and a performance description have only the
    /// number.
    #[gaeb(
        path = "COStatus",
        only = "!<Remark> !<PerformanceDescription>",
        requires = "number"
    )]
    pub status: Option<ChangeOrderStatus>,
}

/// How far the client has agreed to a change order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Approval {
    Given,
    Open,
    Refused,
}

impl ChangeOrderMark {
    /// `None` without a status.
    pub(crate) fn approval(&self) -> Option<Approval> {
        self.status.as_ref().map(|status| match status {
            ChangeOrderStatus::Approved => Approval::Given,
            ChangeOrderStatus::Rejected
            | ChangeOrderStatus::ObjectionToRejection
            | ChangeOrderStatus::Withdrawn => Approval::Refused,
            _ => Approval::Open,
        })
    }
}

/// Step of the negotiation of a change order.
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
    /// A value outside the schema.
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
    #[gaeb(path = "ContrTransTime", requires = "handover_date", format = "time")]
    pub handover_time: Option<String>,
    /// Who orders for whom.
    #[gaeb(path = "ContrLaw")]
    pub law: Option<OrderLaw>,
    /// Urgency.
    #[gaeb(path = "Deadline")]
    pub urgency: Option<Urgency>,
}

/// Kind of maintenance.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// A master agreement (Rahmenvertrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "Z: bidding_up_down name number description start end date minimum_value minimum_markup awarding_agency requester"
)]
pub struct MasterAgreement {
    /// Bidders offer a markup or markdown on given prices (Auf- und
    /// Abgebotsverfahren).
    #[gaeb(path = "BidUpDown", values = "3.2..: Yes", required = "Z")]
    pub bidding_up_down: Option<YesNo>,
    /// Name of the work.
    #[gaeb(
        path = "MastAgrLbl",
        plain = "3.1",
        required = "3.1 | Z",
        format = "3.1: text 60"
    )]
    pub name: Option<Text>,
    /// Number of the measure.
    #[gaeb(path = "MastAgrNo", since = "3.2", format = "text 60")]
    pub number: Option<String>,
    /// Description of the work categories and their expected yearly value.
    #[gaeb(path = "Descrip", since = "3.2", role = "formatted", required = "Z")]
    pub description: Option<Text>,
    /// Start.
    #[gaeb(path = "MastAgrBeg", format = "date", required = "3.1 | Z")]
    pub start: Option<String>,
    /// Duration in months.
    #[gaeb(
        path = "MastAgrDur",
        excludes = "end",
        format = "range 1 99",
        required = "3.1 !+end"
    )]
    pub duration: Option<String>,
    /// End.
    #[gaeb(path = "MastAgrEnd", format = "date", required = "Z")]
    pub end: Option<String>,
    /// Date of the agreement.
    #[gaeb(
        path = "MastAgrDate",
        forbidden = "83Z",
        format = "date",
        required = "86ZR"
    )]
    pub date: Option<String>,
    /// Version of the agreement.
    #[gaeb(path = "MastAgrVers", format = "text 20")]
    pub version: Option<String>,
    /// Total value of the orders.
    #[gaeb(path = "TotContrVal", format = "decimal 13 2")]
    pub total_value: Option<String>,
    /// Minimum value of an order. Smaller orders are charged `minimum_markup`.
    #[gaeb(path = "MinContrVal", format = "decimal 13 2")]
    pub minimum_value: Option<String>,
    /// Surcharge for very small orders (Kleinstauftragszuschlag), as an amount.
    #[gaeb(path = "MinContrAwd", format = "decimal 5 2")]
    pub minimum_markup: Option<String>,
    /// Maximum value of an order.
    #[gaeb(path = "MaxContrVal", format = "decimal 13 2")]
    pub maximum_value: Option<String>,
    /// Share of the orders per master agreement, in percent.
    #[gaeb(
        path = "ContrValCode/Percent",
        requires = "agreement_count",
        format = "3.1: decimal 5 2 | decimal 9 6"
    )]
    pub order_share: Option<String>,
    /// Number of master agreements.
    #[gaeb(
        path = "ContrValCode/Number",
        requires = "order_share",
        format = "range 1 99999"
    )]
    pub agreement_count: Option<String>,
    /// Address of the awarding agency.
    #[gaeb(path = "AwardAgencyAdr", since = "3.2")]
    pub awarding_agency: Option<Address>,
    /// The party for whom the work is done (Bedarfsträger).
    #[gaeb(path = "CostResponsible", since = "3.2")]
    pub requester: Option<Text>,
}

/// Information about a call order (Einzelauftrag).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CallOrder {
    /// Contact person.
    #[gaeb(path = "InfoPerson", format = "text 80")]
    pub contact: Option<String>,
    /// Who signs the time sheets (Stundenlohnzettel).
    #[gaeb(path = "AttestPerson", format = "text 80")]
    pub attestor: Option<String>,
    /// Where the work is done.
    #[gaeb(path = "CnstSiteLoc")]
    pub location: Option<Text>,
}

/// A change of the wages (Lohnänderung) and the prices it applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct WageChange {
    /// Name of the relevant wage.
    #[gaeb(path = "LblRefWage", format = "text 120", required)]
    pub reference_wage: Option<String>,
    /// Reduction of the prices in percent.
    #[gaeb(path = "RedPriceComp", format = "3.1: decimal 5 2 | decimal 9 6")]
    pub price_reduction: Option<String>,
    /// The parts of the bill and their factors.
    #[gaeb(path = ".", required, essential)]
    pub groups: Vec<WageChangeGroup>,
}

/// Parts of a bill and the factor of the wage change for them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct WageChangeGroup {
    /// The parts.
    #[gaeb(path = "*", required, essential)]
    pub parts: Vec<WageChangePart>,
    /// Factor of the wage change.
    #[gaeb(path = "WgChangeRate", format = "decimal 6 4", required = "3.1 84")]
    pub factor: Option<String>,
}

/// A part of a bill a wage change applies to.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum WageChangePart {
    /// A bill of quantities.
    #[gaeb(path = "RefBoQ/@IDRef", format = "reference")]
    BillOfQuantities(String),
    /// A lot.
    #[gaeb(path = "RefLotNo/@IDRef", format = "reference")]
    Lot(String),
    /// A lot group.
    #[gaeb(path = "RefLotGrNo/@IDRef", format = "reference")]
    LotGroup(String),
    /// An item.
    #[gaeb(path = "RefItem/@IDRef", format = "reference")]
    Item(String),
}
