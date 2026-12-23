//! The parties and places of an award and their addresses.

use bimrails_gaeb_derive::{Gaeb, python};

use super::{AdditionalText, CatalogueAssignment};

/// A party of the contract: the client (Auftraggeber), or the bidder or
/// contractor (Bieter, Auftragnehmer).
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ContractParty {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 84 86 87")]
    pub address: Option<Address>,
    /// Number for data processing (DV-Nummer).
    #[gaeb(path = "DPNo", max_len = "3.1-2007: 8 | 60")]
    pub data_processing_number: Option<String>,
    /// Number of the award (Vergabenummer).
    #[gaeb(path = "AwardNo", max_len = "3.1-2007: 15 | 60")]
    pub award_number: Option<String>,
    /// Number of the account of the party at the other: accounts receivable
    /// of the client (Debitorennummer), accounts payable of the contractor
    /// (Kreditorennummer).
    #[gaeb(path = "<OWN>: AcctRecNo | AcctsPayNo", max_len = "20")]
    pub account_number: Option<String>,
    /// Number of the bidder.
    #[gaeb(
        path = "BidderNo",
        only = "<CTR>",
        forbidden = "3.2.. 84",
        max_len = "8"
    )]
    pub bidder_number: Option<String>,
    /// Kind of the country.
    #[gaeb(path = "CntryType")]
    pub country_kind: Option<CountryKind>,
    /// Country, as international vehicle registration code.
    #[gaeb(path = "CntryName", max_len = "3", requires = "country_kind")]
    pub country: Option<String>,
    /// Sector of the bidder.
    #[gaeb(path = "SectorType", only = "<CTR>")]
    pub sector: Option<Sector>,
    /// Why the bidder is preferred.
    #[gaeb(path = "PrefBidType", only = "<CTR>")]
    pub preference: Option<Preference>,
    /// Whether the work is done by the bidder or by subcontractors.
    #[gaeb(path = "SCType", only = "<CTR>")]
    pub subcontracting: Option<Subcontracting>,
    /// Membership of the bidder in the employers' liability insurance
    /// association (Berufsgenossenschaft).
    #[gaeb(path = "InsAs", only = "<CTR>")]
    pub insurance: Option<Insurance>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// The part someone plays in an award.
#[python]
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PartyRole {
    /// The client.
    #[gaeb(value = "Owner")]
    Owner,
    /// The bidder.
    #[gaeb(value = "Bidder")]
    Bidder,
    /// The contractor.
    #[gaeb(value = "Contractor")]
    Contractor,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Kind of a country.
#[python]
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
#[python]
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
#[python]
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
#[python]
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
#[python]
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

/// A construction site and the place to notify about it.
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Site {
    /// The construction site (Ausführungsort).
    #[gaeb(path = "CnstSite")]
    pub construction: NamedAddress,
    /// The place to notify (Benachrichtigungsort).
    #[gaeb(path = "NotifSite")]
    pub notification: Option<NamedAddress>,
}

/// A named place or party with its address: a construction site
/// (Ausführungsort), a place to notify (Benachrichtigungsort) or a party that
/// needs the work (Bedarfsträger).
#[python]
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct NamedAddress {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 86 87 <CnstSite>")]
    pub address: Option<Address>,
    /// Identifying number.
    #[gaeb(
        path = "<Requester>: RequestIDNo | <CnstSite>: CnstSiteIDNo | NotifSiteIDNo",
        max_len = "20"
    )]
    pub number: Option<String>,
    /// Name, e.g. from the register of properties.
    #[gaeb(
        path = "<Requester>: RequestName | <CnstSite>: CnstSiteName | NotifSiteName",
        max_len = "60"
    )]
    pub name: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// A postal address with contact data.
#[python]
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
#[python]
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
