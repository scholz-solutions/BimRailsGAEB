//! The parties and places of an award and their addresses.

use bimrails_gaeb_derive::Gaeb;

use super::{AdditionalText, CatalogueAssignment};

/// The client (Auftraggeber).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Owner {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 86 87")]
    pub address: Option<Address>,
    /// Number for data processing (DV-Nummer).
    #[gaeb(path = "DPNo", max_len = "3.1-2007: 8 | 60")]
    pub data_processing_number: Option<String>,
    /// Number of the award (Vergabenummer).
    #[gaeb(path = "AwardNo", max_len = "3.1-2007: 15 | 60")]
    pub award_number: Option<String>,
    /// Number of the accounts receivable (Debitorennummer).
    #[gaeb(path = "AcctRecNo", max_len = "20")]
    pub accounts_receivable_number: Option<String>,
    /// Kind of the country.
    #[gaeb(path = "CntryType")]
    pub country_kind: Option<CountryKind>,
    /// Country, as international vehicle registration code.
    #[gaeb(path = "CntryName", max_len = "3", requires = "country_kind")]
    pub country: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// The bidder or contractor (Bieter, Auftragnehmer).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Contractor {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 84 86 87")]
    pub address: Option<Address>,
    /// Number for data processing (DV-Nummer).
    #[gaeb(path = "DPNo", max_len = "3.1-2007: 8 | 60")]
    pub data_processing_number: Option<String>,
    /// Number of the award (Vergabenummer).
    #[gaeb(path = "AwardNo", max_len = "3.1-2007: 15 | 60")]
    pub award_number: Option<String>,
    /// Number of the accounts payable (Kreditorennummer).
    #[gaeb(path = "AcctsPayNo", max_len = "20")]
    pub accounts_payable_number: Option<String>,
    /// Number of the bidder.
    #[gaeb(path = "BidderNo", forbidden = "3.2.. 84", max_len = "8")]
    pub bidder_number: Option<String>,
    /// Kind of the country.
    #[gaeb(path = "CntryType")]
    pub country_kind: Option<CountryKind>,
    /// Country, as international vehicle registration code.
    #[gaeb(path = "CntryName", max_len = "3", requires = "country_kind")]
    pub country: Option<String>,
    /// Sector.
    #[gaeb(path = "SectorType")]
    pub sector: Option<Sector>,
    /// Why the bidder is preferred.
    #[gaeb(path = "PrefBidType")]
    pub preference: Option<Preference>,
    /// Whether the work is done by the bidder or by subcontractors.
    #[gaeb(path = "SCType")]
    pub subcontracting: Option<Subcontracting>,
    /// Membership in the employers' liability insurance association
    /// (Berufsgenossenschaft).
    #[gaeb(path = "InsAs")]
    pub insurance: Option<Insurance>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// Kind of a country.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum CountryKind {
    /// A state of the European Economic Area.
    #[gaeb(value = "EEA")]
    EuropeanEconomicArea,
    /// Another state.
    #[gaeb(value = "Other")]
    OtherState,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Sector of a bidder.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Sector {
    /// Industry.
    #[gaeb(value = "Industry")]
    Industry,
    /// Crafts.
    #[gaeb(value = "Crafts")]
    Crafts,
    /// Dealer.
    #[gaeb(value = "Dealer")]
    Dealer,
    /// Utility company.
    #[gaeb(value = "UtilityComp")]
    Utility,
    /// Other sector.
    #[gaeb(value = "Other")]
    OtherSector,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Why a bidder is preferred.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Preference {
    /// Workshop for disabled people.
    #[gaeb(value = "WrkShopForDis")]
    WorkshopForDisabled,
    /// Workshop for blind people.
    #[gaeb(value = "WrkShopForBli")]
    WorkshopForBlind,
    /// Displaced person.
    #[gaeb(value = "DisplPers")]
    DisplacedPerson,
    /// Refugee.
    #[gaeb(value = "Refugee")]
    Refugee,
    /// Persecuted person.
    #[gaeb(value = "Persecutee")]
    Persecutee,
    /// Other reason.
    #[gaeb(value = "Other")]
    OtherReason,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Whether work is done by the bidder or by subcontractors.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Subcontracting {
    /// By the bidder.
    #[gaeb(value = "InHouseWrk")]
    InHouse,
    /// By subcontractors, for lack of own capacity.
    #[gaeb(value = "LackOfInHouseCap")]
    LackOfCapacity,
    /// By subcontractors, despite own capacity.
    #[gaeb(value = "DespInHouseCap")]
    DespiteCapacity,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Membership in the employers' liability insurance association.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Insurance {
    /// Name of the association.
    #[gaeb(path = "InsAsName", required, max_len = "60")]
    pub name: Option<String>,
    /// Member since.
    #[gaeb(path = "InsAsDate", required, format = "date")]
    pub since: Option<String>,
    /// Number of the membership.
    #[gaeb(path = "InsAsNo", required, max_len = "20")]
    pub number: Option<String>,
}

/// The party that needs the work (Bedarfsträger).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Requester {
    /// Address.
    #[gaeb(path = "Address", required = "3.1")]
    pub address: Option<Address>,
    /// Identifying number.
    #[gaeb(path = "RequestIDNo", max_len = "20")]
    pub number: Option<String>,
    /// Name.
    #[gaeb(path = "RequestName", max_len = "60")]
    pub name: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A construction site and the place to notify about it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Site {
    /// The construction site (Ausführungsort).
    #[gaeb(path = "CnstSite")]
    pub construction: ConstructionSite,
    /// The place to notify (Benachrichtigungsort).
    #[gaeb(path = "NotifSite")]
    pub notification: Option<NotificationSite>,
}

/// A construction site (Ausführungsort).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ConstructionSite {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 86 87")]
    pub address: Option<Address>,
    /// Identifying number.
    #[gaeb(path = "CnstSiteIDNo", max_len = "20")]
    pub number: Option<String>,
    /// Name, e.g. from the register of properties.
    #[gaeb(path = "CnstSiteName", max_len = "60")]
    pub name: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A place to notify about a construction site (Benachrichtigungsort).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct NotificationSite {
    /// Address.
    #[gaeb(path = "Address", required = "3.1")]
    pub address: Option<Address>,
    /// Identifying number.
    #[gaeb(path = "NotifSiteIDNo", max_len = "20")]
    pub number: Option<String>,
    /// Name.
    #[gaeb(path = "NotifSiteName", max_len = "60")]
    pub name: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A postal address with contact data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Address {
    /// Name, line 1.
    #[gaeb(path = "Name1", required, max_len = "40")]
    pub name: Option<String>,
    /// Name, line 2.
    #[gaeb(path = "Name2", max_len = "40")]
    pub name2: Option<String>,
    /// Name, line 3.
    #[gaeb(path = "Name3", max_len = "40")]
    pub name3: Option<String>,
    /// Name, line 4.
    #[gaeb(path = "Name4", max_len = "40")]
    pub name4: Option<String>,
    /// Street and number, or post office box.
    #[gaeb(path = "Street", required = "3.2..", max_len = "40")]
    pub street: Option<String>,
    /// Postal code.
    #[gaeb(path = "PCode", required, max_len = "20")]
    pub postal_code: Option<String>,
    /// City.
    #[gaeb(path = "City", required = "3.2..", max_len = "40")]
    pub city: Option<String>,
    /// Country.
    #[gaeb(path = "Country", max_len = "40")]
    pub country: Option<String>,
    /// International location number (ILN, GLN).
    #[gaeb(path = "ILN", max_len = "20", excludes = "catalogue_assignments")]
    pub location_number: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Contact person.
    #[gaeb(path = "Contact", max_len = "40")]
    pub contact: Option<String>,
    /// Phone number.
    #[gaeb(path = "Phone", max_len = "20")]
    pub phone: Option<String>,
    /// Fax number.
    #[gaeb(path = "Fax", max_len = "20")]
    pub fax: Option<String>,
    /// E-mail address.
    #[gaeb(path = "Email", max_len = "256")]
    pub email: Option<String>,
    /// VAT identification number.
    #[gaeb(path = "VATID", max_len = "80")]
    pub vat_id: Option<String>,
    /// Bank accounts.
    #[gaeb(path = "Bank")]
    pub banks: Vec<Bank>,
}

/// A bank account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Bank {
    /// Name of the bank.
    #[gaeb(path = "LblBank", required, max_len = "80")]
    pub name: Option<String>,
    /// National bank code (Bankleitzahl).
    #[gaeb(
        path = "BRNo",
        required = "..3.3",
        max_len = "30",
        requires = "account_number"
    )]
    pub bank_code: Option<String>,
    /// National account number.
    #[gaeb(
        path = "AcctNo",
        required = "..3.3",
        max_len = "20",
        requires = "bank_code"
    )]
    pub account_number: Option<String>,
    /// BIC.
    #[gaeb(
        path = "BIC",
        since = "3.2",
        max_len = "12",
        requires = "bank_code|iban"
    )]
    pub bic: Option<String>,
    /// IBAN.
    #[gaeb(
        path = "IBAN",
        since = "3.2",
        max_len = "34",
        format = "3.4: iban | alphanumeric"
    )]
    pub iban: Option<String>,
}
