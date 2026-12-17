//! GAEB DA XML documents, read into the central model generated from the
//! official XSDs and written as Canonical XML 2.0.
//!
//! ```no_run
//! use bimrails_gaeb::{Document, Model};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let bytes = std::fs::read("tender.x83")?;
//! let document = Document::read(&bytes);
//! if let Model::Award(award) = document.model()? {
//!     let bill = award.model().boq.as_deref();
//!     println!("{:?}", bill.and_then(|b| b.boq_info.as_ref()?.name.as_deref()));
//!     println!("{} positions", award.lines()?.len());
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
pub use generated::central;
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
pub use cost::CostApproach;
mod decimal;
mod difference;
mod invoice;

/// Opaque location in one translated document.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Span(pub(crate) At);

/// Where a finding is: an element read from the source, or a child element
/// of it with simple content, which the central model holds as a value.
/// Findings sort in document order.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct At {
    pub(crate) offset: usize,
    pub(crate) child: Option<&'static str>,
}

impl At {
    /// The element itself.
    pub(crate) fn of(origin: model::Origin) -> Self {
        Self {
            offset: origin.offset().unwrap_or_default(),
            child: None,
        }
    }

    /// A child element of simple content, by its name.
    pub(crate) fn child(origin: model::Origin, name: &'static str) -> Self {
        Self {
            child: Some(name),
            ..Self::of(origin)
        }
    }
}

impl From<usize> for At {
    fn from(offset: usize) -> Self {
        Self {
            offset,
            child: None,
        }
    }
}
mod measurement;
pub use measurement::{Measurement, Takeoff};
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
pub use award::{BidRow, BidStatistics, Offer, bid_subtotal};
pub use bill::{ItemData, Line, PositionNumber};
pub use decimal::{Decimal, Number};
pub use difference::Difference;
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
    impl Family for crate::central::Award {}
    impl Family for crate::central::ElementalCosting {}
    impl Family for crate::central::Invoice {}
    impl Family for crate::central::QtyDetermination {}
}

/// Families which carry bill prices or cost elements. Sealed.
pub trait CostSource: sealed::Family {}
impl CostSource for central::Award {}
impl CostSource for central::ElementalCosting {}

/// Families that can supply an X31 from embedded takeoffs. Sealed.
pub trait TakeoffSource: sealed::Family {}
impl TakeoffSource for central::Award {}
impl TakeoffSource for central::Invoice {}

/// Families with REB calculations. Sealed.
pub trait Measured: sealed::Family {}
impl Measured for central::Award {}
impl Measured for central::Invoice {}
impl Measured for central::QtyDetermination {}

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
    /// The family model, such as [`central::Award`] or [`central::Invoice`], with its declared values.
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
    Award(Translated<'a, central::Award>),
    /// Invoice.
    Invoice(Translated<'a, central::Invoice>),
    /// Supplier exchange.
    Order(Translated<'a, central::Order>),
    /// Quantity determination.
    QtyDeterm(Translated<'a, central::QtyDetermination>),
    /// Elemental costing.
    ElementalCosting(Translated<'a, central::ElementalCosting>),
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

/// How grave a finding is. It follows from the source of the rule, never
/// from a decision about the single case.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Severity {
    /// The finding breaks the XSD or a rule the Fachdokumentation states as
    /// mandatory.
    #[default]
    Error,
    /// The finding departs from a recommendation, or is a tolerated case.
    Hint,
}

impl Severity {
    /// `error` or `hint`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Hint => "hint",
        }
    }
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A finding or failure, located in the document where a location exists.
///
/// A finding in a GAEB document names the element by its [`path`](Self::path)
/// and, inside a bill, the position number [`oz`](Self::oz). Only a file that
/// is not well-formed XML has no elements; its single diagnostic carries the
/// parser's [`line`](Self::line) and [`column`](Self::column) instead.
/// Operations on caller input (an unknown phase, an invalid issue date, an
/// unknown ID) and failures of the validator itself have no location at all.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Stable check identifier or XSD constraint.
    pub code: &'static str,
    /// Human-readable description.
    pub message: String,
    /// Error or hint, as the source of the rule determines.
    pub severity: Severity,
    /// GAEB or BVBS reference for a registered business rule.
    pub rule_source: Option<&'static str>,
    /// The element, such as `/GAEB/Award/BoQ/BoQBody/Itemlist/Item[3]/Qty`.
    pub path: Option<String>,
    /// The position number of the enclosing bill position, such as `01.02.0010`.
    pub oz: Option<String>,
    /// One-based line of a syntax error in a file that is not well-formed XML.
    pub line: Option<std::num::NonZeroU32>,
    /// One-based column of that syntax error, if the parser names one.
    pub column: Option<std::num::NonZeroU32>,
}

impl Diagnostic {
    /// Create a diagnostic for a file that is not well-formed XML, at the
    /// parser's one-based line and column.
    #[must_use]
    pub fn new(code: &'static str, message: impl Into<String>, line: u32, column: u32) -> Self {
        Self {
            line: std::num::NonZeroU32::new(line),
            column: std::num::NonZeroU32::new(column),
            ..Self::unlocated(code, message)
        }
    }

    /// Create a diagnostic at an element of the document.
    #[must_use]
    pub fn at(
        code: &'static str,
        message: impl Into<String>,
        path: impl Into<String>,
        oz: Option<String>,
    ) -> Self {
        Self {
            path: Some(path.into()),
            oz,
            ..Self::unlocated(code, message)
        }
    }

    /// Create a diagnostic without a location.
    #[must_use]
    pub fn unlocated(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            severity: Severity::Error,
            rule_source: None,
            path: None,
            oz: None,
            line: None,
            column: None,
        }
    }
}

impl std::fmt::Display for Diagnostic {
    /// Format as `code at path (OZ oz): message`, `code at line:column:
    /// message` or, without a location, `code: message`, followed by the rule
    /// source.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code)?;
        if let Some(path) = &self.path {
            write!(f, " at {path}")?;
        }
        if let Some(oz) = &self.oz {
            write!(f, " (OZ {oz})")?;
        }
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
        let element = Diagnostic::at(
            "item.total",
            "wrong total",
            "/GAEB/Award/BoQ/BoQBody/Itemlist/Item[2]/IT",
            Some("01.0020".to_owned()),
        );
        assert_eq!(
            element.to_string(),
            "item.total at /GAEB/Award/BoQ/BoQBody/Itemlist/Item[2]/IT (OZ 01.0020): wrong total"
        );
    }
}
