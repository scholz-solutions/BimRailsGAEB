//! The parties of an award.

use bimrails_gaeb_derive::Gaeb;

/// The client or the bidder of an award.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Party {
    /// Address.
    #[gaeb(path = "Address", required = "3.1 | 84 86 87")]
    pub address: Option<Address>,
}

/// A postal address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Address {
    /// Name, line 1.
    #[gaeb(path = "Name1", required, max_len = "40")]
    pub name: Option<String>,
    /// Street and number, or post office box.
    #[gaeb(path = "Street", required = "3.2..", max_len = "40")]
    pub street: Option<String>,
    /// Postal code.
    #[gaeb(path = "PCode", required, max_len = "20")]
    pub postal_code: Option<String>,
    /// City.
    #[gaeb(path = "City", required = "3.2..", max_len = "40")]
    pub city: Option<String>,
}
