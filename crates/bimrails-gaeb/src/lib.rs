//! Lossless GAEB DA XML documents and their typed business models.
//!
//! ```no_run
//! use bimrails_gaeb::{Document, Model};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let bytes = std::fs::read("tender.x83")?;
//! let document = Document::read(&bytes);
//! if let Model::Award(bill) = document.model()? {
//!     println!("{} positions", bill.model().lines().len());
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Features
//!
//! - `parallel` (default): translate documents larger than 256 KiB and compare
//!   two large documents on a second thread.
//! - `libxml`: `Schema`, an XSD validator based on libxml2. Building it needs
//!   libxml2 headers, pkg-config and libclang. Without it, supply any
//!   [`SchemaValidator`] to the operations that validate.

#![forbid(unsafe_code)]

/// Returns the version of this crate.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

mod award;
// Generated code follows the XSD names and shapes, not the crate's style.
mod bill;
mod cost;
#[allow(
    dead_code,
    missing_docs,
    unreachable_pub,
    clippy::all,
    clippy::pedantic,
    clippy::restriction
)]
mod generated;
#[allow(
    dead_code,
    unreachable_pub,
    reason = "the document reads and writes through it from the next step on"
)]
mod model;
#[allow(
    dead_code,
    unreachable_pub,
    reason = "the document reads and writes through it from the next step on"
)]
mod xml;
pub use cost::{CostApproach, ElementalCosting};
mod decimal;
mod difference;
mod invoice;
mod location;
pub use location::Span;
mod measurement;
pub use measurement::{Measurement, QtyDeterm, Takeoff};
mod order;
mod pricing;
mod reconcile;
pub use reconcile::Reconciliation;
mod rules;
pub use rules::{BusinessRule, business_rules};
#[cfg(feature = "libxml")]
mod schema;
mod transition;
mod translator;
pub use transition::{IssueData, IssueDate};
pub use translator::transition::Derivation;

pub use award::alternative::AlternativeData;
pub use award::call_off::{CallOff, CallOffLine};
pub use award::contract::AwardData;
pub use award::estimate::EstimateData;
pub use award::framework::TimeAward;
pub use award::preparation::{BidData, Bidder, SubBid};
pub use award::sustainability::Indicator;
pub use award::time::TimeBid;
pub use award::totals::BillTotal;
pub use award::{Award, BidRow, BidStatistics, Offer, bid_subtotal};
pub use bill::{ItemData, Line, PositionNumber};
pub use decimal::{Decimal, Number};
pub use difference::Difference;
pub use invoice::Statement as Invoice;
pub use order::OrderDocument as Order;
pub use order::inquiry::Inquiry;
pub use order::purchase::Purchase;
pub use order::reply::{OrderPrice, OrderReply};
pub use pricing::{ItemAmount, LineAmounts, line_amounts};
/// Validate a document against a compiled XSD 1.0 entry schema.
///
/// Return an empty list only for valid input. Report malformed XML and
/// validator failures as diagnostics. Never resolve instance-supplied URIs.
pub trait SchemaValidator {
    /// Validate without altering the input or its original spelling.
    #[must_use]
    fn validate(&self, document: &Document) -> Vec<Diagnostic>;
}

#[cfg(feature = "libxml")]
pub use schema::Schema;
pub use translator::{
    BillEdit, BillEntry, Document, Editor, Element, Field,
    conversion::{Conversion, Loss},
};

// C-SEALED: the capability traits name fixed sets of this crate's families.
// The private supertrait lets them be named in bounds but not implemented
// elsewhere, so a family can gain a capability without a breaking change.
mod sealed {
    pub trait Family {}
    impl Family for crate::Award {}
    impl Family for crate::ElementalCosting {}
    impl Family for crate::Invoice {}
    impl Family for crate::QtyDeterm {}
}

/// Families which carry bill prices or cost elements. Sealed.
pub trait CostSource: sealed::Family {}
impl CostSource for Award {}
impl CostSource for ElementalCosting {}

/// Families that can supply an X31 from embedded takeoffs. Sealed.
pub trait TakeoffSource: sealed::Family {}
impl TakeoffSource for Award {}
impl TakeoffSource for Invoice {}

/// Families with REB calculations. Sealed.
pub trait Measured: sealed::Family {}
impl Measured for Award {}
impl Measured for Invoice {}
impl Measured for QtyDeterm {}

/// A borrowed family model with access to the original spelling for writing.
#[derive(Debug)]
pub struct Translated<'a, T> {
    pub(crate) source: &'a Document,
    pub(crate) data: &'a T,
}

impl<T> Copy for Translated<'_, T> {}
impl<T> Clone for Translated<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T> Translated<'a, T> {
    /// The family model, such as [`Award`] or [`Invoice`], with its declared values.
    ///
    /// The view does not dereference to the model, so a method on the view
    /// never shadows a method of the same name on the model.
    #[must_use]
    pub const fn model(&self) -> &'a T {
        self.data
    }
}

/// The version-independent model borrowed from a [`Document`].
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Model<'a> {
    /// Tender, offer or contract.
    Award(Translated<'a, Award>),
    /// Invoice.
    Invoice(Translated<'a, Invoice>),
    /// Supplier exchange.
    Order(Translated<'a, Order>),
    /// Quantity determination.
    QtyDeterm(Translated<'a, QtyDeterm>),
    /// Elemental costing.
    ElementalCosting(Translated<'a, ElementalCosting>),
}

/// A GAEB DA XML version. The release date and exchange phase select its XSD.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[non_exhaustive]
pub enum Version {
    /// DA XML 3.1.
    V31,
    /// DA XML 3.2.
    V32,
    /// DA XML 3.3.
    V33,
    /// DA XML 3.4.
    V34,
}

impl Version {
    pub(crate) const ALL: [Self; 4] = [Self::V31, Self::V32, Self::V33, Self::V34];
}

mod profile;
pub use profile::{Family, Phase, Profile};

/// Returns the distinct phase identities supported by the translators.
#[must_use]
pub fn profiles() -> &'static [Profile] {
    translator::profiles()
}

/// A finding or failure, located in the source where a location exists.
///
/// Operations on caller input (an unknown phase, an invalid issue date, an
/// unknown ID) and failures of the validator itself have no source location;
/// their [`line`](Self::line) and [`column`](Self::column) are `None`. Some
/// validator messages carry only a line, so [`column`](Self::column) is `None`
/// while [`line`](Self::line) is set. A column is never set without a line.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Stable check identifier or XSD constraint.
    pub code: &'static str,
    /// Human-readable description.
    pub message: String,
    /// GAEB or BVBS reference for a registered business rule.
    pub rule_source: Option<&'static str>,
    /// One-based source line, if the diagnostic has a location.
    pub line: Option<usize>,
    /// One-based source column, if known.
    pub column: Option<usize>,
}

impl Diagnostic {
    /// Create a diagnostic at one-based source coordinates.
    #[must_use]
    pub fn new(code: &'static str, message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            line: Some(line),
            column: Some(column),
            ..Self::unlocated(code, message)
        }
    }

    /// Create a diagnostic without a source location.
    #[must_use]
    pub fn unlocated(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            rule_source: None,
            line: None,
            column: None,
        }
    }
}

impl std::fmt::Display for Diagnostic {
    /// Format as `code at line:column: message`, `code at line N: message`
    /// or, without a location, `code: message`, followed by the rule source.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code)?;
        match (self.line, self.column) {
            (Some(line), Some(column)) => write!(f, " at {line}:{column}")?,
            (Some(line), None) => write!(f, " at line {line}")?,
            (None, _) => {}
        }
        write!(f, ": {}", self.message)?;
        if let Some(source) = self.rule_source {
            write!(f, " ({source})")?;
        }
        Ok(())
    }
}

/// Failure to complete a document operation. Validation findings are returned separately.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Error {
    /// The condition that stopped the operation.
    pub diagnostic: Diagnostic,
}

impl From<Diagnostic> for Error {
    fn from(diagnostic: Diagnostic) -> Self {
        Self { diagnostic }
    }
}

impl From<Error> for Diagnostic {
    fn from(error: Error) -> Self {
        error.diagnostic
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.diagnostic.fmt(f)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Diagnostic;

    #[test]
    fn display_omits_an_unknown_location() {
        assert_eq!(
            Diagnostic::unlocated("gaeb.phase", "expected X83").to_string(),
            "gaeb.phase: expected X83"
        );
        assert_eq!(
            Diagnostic::new("xml.syntax", "unexpected end", 3, 7).to_string(),
            "xml.syntax at 3:7: unexpected end"
        );
        let line_only = Diagnostic {
            line: Some(4),
            ..Diagnostic::unlocated("xsd.validation", "invalid")
        };
        assert_eq!(line_only.to_string(), "xsd.validation at line 4: invalid");
    }
}
