//! The parties and places of an award and their addresses.

use bimrails_gaeb_derive::Gaeb;

use super::{AdditionalText, CatalogueAssignment};

/// A party of the contract: the client (Auftraggeber), or the bidder or
/// contractor (Bieter, Auftragnehmer).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(fields = "Z <client>: address award_number account_number | Z <contractor>: address")]
pub struct ContractParty {
    /// Address.
    #[gaeb(
        path = "Address",
        forbidden = "84Z 86ZE <client>",
        required = "3.1 | 83Z 84 86 87"
    )]
    pub address: Option<Address>,
    /// Number for data processing (DV-Nummer).
    #[gaeb(path = "DPNo", format = "3.1-2007: text 8 | text 60")]
    pub data_processing_number: Option<String>,
    /// Number of the award (Vergabenummer).
    #[gaeb(
        path = "AwardNo",
        format = "3.1-2007: text 15 | text 60",
        required = "Z"
    )]
    pub award_number: Option<String>,
    /// Account number of the party in the books of the other one: the debtor
    /// number of the client (Debitorennummer) or the creditor number of the
    /// contractor (Kreditorennummer).
    #[gaeb(
        path = "<client>: AcctRecNo | AcctsPayNo",
        forbidden = "83Z 84Z",
        format = "text 20"
    )]
    pub account_number: Option<String>,
    /// Number of the bidder.
    #[gaeb(
        path = "BidderNo",
        only = "<contractor>",
        forbidden = "3.2.. 84",
        format = "text 8"
    )]
    pub bidder_number: Option<String>,
    /// Kind of the country.
    #[gaeb(path = "CntryType")]
    pub country_kind: Option<CountryKind>,
    /// Country, as its international vehicle registration code.
    #[gaeb(path = "CntryName", requires = "country_kind", format = "text 3")]
    pub country: Option<String>,
    /// Sector of the bidder.
    #[gaeb(path = "SectorType", only = "<contractor>")]
    pub sector: Option<Sector>,
    /// Why the bidder is preferred.
    #[gaeb(path = "PrefBidType", only = "<contractor>")]
    pub preference: Option<Preference>,
    /// Whether the work is done by the bidder or by subcontractors.
    #[gaeb(path = "SCType", only = "<contractor>")]
    pub subcontracting: Option<Subcontracting>,
    /// Membership of the bidder in the employers' liability insurance
    /// association (Berufsgenossenschaft).
    #[gaeb(path = "InsAs", only = "<contractor>")]
    pub insurance: Option<Insurance>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
}

/// The role of a party in an award.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum PartyRole {
    /// The client.
    #[gaeb(value = "Owner")]
    Client,
    /// The bidder.
    #[gaeb(value = "Bidder")]
    Bidder,
    /// The contractor.
    #[gaeb(value = "Contractor")]
    Contractor,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Membership in the employers' liability insurance association.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Insurance {
    /// Name of the association.
    #[gaeb(path = "InsAsName", format = "text 60", required)]
    pub name: Option<String>,
    /// Member since.
    #[gaeb(path = "InsAsDate", format = "date", required)]
    pub since: Option<String>,
    /// Number of the membership.
    #[gaeb(path = "InsAsNo", format = "text 20", required)]
    pub number: Option<String>,
}

/// A construction site and the place to notify about it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Site {
    /// The construction site (Ausführungsort).
    #[gaeb(path = "CnstSite")]
    pub construction: NamedAddress,
    /// The place to notify (Benachrichtigungsort).
    #[gaeb(path = "NotifSite", forbidden = "Z")]
    pub notification: Option<NamedAddress>,
}

/// A place or party with its address, e.g. a construction site (Ausführungsort),
/// a party for whom the work is done (Bedarfsträger) or a supplier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "@trade: address number tax_number registration_number | @invoice: address tax_number | Z: address number name | 86ZE: address"
)]
pub struct NamedAddress {
    /// Address.
    #[gaeb(
        path = "Address",
        required = "3.1 | @trade | @invoice | 83Z 86 87 <construction>"
    )]
    pub address: Option<Address>,
    /// Identifying number.
    #[gaeb(
        path = "@trade: IDNo | <requesters>: RequestIDNo | <construction>: CnstSiteIDNo | NotifSiteIDNo",
        before = "@trade: Address",
        format = "text 20"
    )]
    pub number: Option<String>,
    /// Name, e.g. from the register of properties.
    #[gaeb(
        path = "<requesters>: RequestName | <construction>: CnstSiteName | NotifSiteName",
        format = "text 60"
    )]
    pub name: Option<String>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
    /// Tax number (Steuernummer) of a supplier, or of a party of an invoice.
    #[gaeb(
        path = "TaxNo",
        only = "3.2.. <supplier> | @invoice",
        format = "text 80",
        required = "<supplier> <issuer>"
    )]
    pub tax_number: Option<String>,
    /// Registration number of a supplier, e.g. for electrical waste (WEEE).
    #[gaeb(path = "RegNo", only = "3.2.. <supplier>", required)]
    pub registration_number: Option<String>,
}

/// A postal address with contact data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Address {
    /// Name, line 1.
    #[gaeb(path = "Name1", format = "text 40", required)]
    pub name: Option<String>,
    /// Name, line 2.
    #[gaeb(path = "Name2", format = "text 40")]
    pub name2: Option<String>,
    /// Name, line 3.
    #[gaeb(path = "Name3", format = "text 40")]
    pub name3: Option<String>,
    /// Name, line 4.
    #[gaeb(path = "Name4", format = "text 40")]
    pub name4: Option<String>,
    /// Street and number, or post office box.
    #[gaeb(path = "Street", format = "text 40", required = "3.2..")]
    pub street: Option<String>,
    /// Postal code.
    #[gaeb(path = "PCode", format = "text 20", required)]
    pub postal_code: Option<String>,
    /// City.
    #[gaeb(path = "City", format = "text 40", required = "3.2..")]
    pub city: Option<String>,
    /// Country.
    #[gaeb(path = "Country", format = "text 40")]
    pub country: Option<String>,
    /// International location number (ILN, GLN).
    #[gaeb(path = "ILN", excludes = "catalogue_assignments", format = "text 20")]
    pub location_number: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Contact person.
    #[gaeb(path = "Contact", format = "text 40")]
    pub contact: Option<String>,
    /// Phone number.
    #[gaeb(path = "Phone", format = "text 20")]
    pub phone: Option<String>,
    /// Fax number.
    #[gaeb(path = "Fax", format = "text 20")]
    pub fax: Option<String>,
    /// E-mail address.
    #[gaeb(path = "Email", format = "text 256")]
    pub email: Option<String>,
    /// VAT identification number.
    #[gaeb(path = "VATID", format = "text 80")]
    pub vat_id: Option<String>,
    /// Bank accounts.
    #[gaeb(path = "Bank")]
    pub banks: Vec<Bank>,
}

/// A bank account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Bank {
    /// Name of the bank.
    #[gaeb(path = "LblBank", format = "text 80", required)]
    pub name: Option<String>,
    /// National bank code (Bankleitzahl).
    #[gaeb(
        path = "BRNo",
        requires = "account_number",
        format = "text 30",
        required = "..3.3"
    )]
    pub bank_code: Option<String>,
    /// National account number.
    #[gaeb(
        path = "AcctNo",
        requires = "bank_code",
        format = "text 20",
        required = "..3.3"
    )]
    pub account_number: Option<String>,
    /// BIC.
    #[gaeb(
        path = "BIC",
        since = "3.2",
        requires = "bank_code|iban",
        format = "text 12"
    )]
    pub bic: Option<String>,
    /// IBAN.
    #[gaeb(path = "IBAN", since = "3.2", format = "3.4: iban | account")]
    pub iban: Option<String>,
}
