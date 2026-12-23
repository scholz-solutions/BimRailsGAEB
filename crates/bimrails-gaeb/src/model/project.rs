//! The project.

use bimrails_gaeb_derive::Gaeb;

use super::{AdditionalText, CatalogueAssignment, FormattedText, Yes, YesNo};

/// A project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Project {
    /// Short name.
    #[gaeb(path = "NamePrj", required = "3.1 | 84", max_len = "3.1-2007: 20 | 60")]
    pub name: Option<String>,
    /// Identifier.
    #[gaeb(path = "PrjID", since = "3.3")]
    pub id: Option<String>,
    /// Title.
    #[gaeb(path = "LblPrj", max_len = "3.1-2007: 60 | 100")]
    pub title: Option<String>,
    /// Short description.
    #[gaeb(path = "Descrip", forbidden = "84")]
    pub description: Option<FormattedText>,
    /// ISO 4217 currency code.
    #[gaeb(path = "Cur", forbidden = "84", max_len = "4")]
    pub currency: Option<String>,
    /// Name of the currency.
    #[gaeb(
        path = "CurLbl",
        forbidden = "84",
        max_len = "50",
        requires = "currency"
    )]
    pub currency_label: Option<String>,
    /// Bidders may comment.
    #[gaeb(path = "BidCommPerm", forbidden = "84")]
    pub bid_comments_allowed: Option<YesNo>,
    /// Alternative bids are allowed.
    #[gaeb(path = "AlterBidPerm", forbidden = "84 | 3.2.. 85")]
    pub alternative_bids_allowed: Option<Yes>,
    /// Questions and answers of the parties.
    #[gaeb(path = "Communication", until = "3.1")]
    pub communication: Vec<Communication>,
    /// Additional texts.
    #[gaeb(path = "AddText", forbidden = "84")]
    pub additional_texts: Vec<AdditionalText>,
    /// Unit prices are given with 2 or 3 decimals.
    #[gaeb(
        path = "UPFracDig",
        forbidden = "84 | 3.2.. 85",
        format = "integer",
        range = "2..3"
    )]
    pub unit_price_decimals: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A question of one party and the answer of the other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Communication {
    /// The question.
    #[gaeb(path = "Question", required, max_len = "80")]
    pub question: Option<String>,
    /// The answer.
    #[gaeb(path = "Response", max_len = "80")]
    pub response: Option<String>,
}
