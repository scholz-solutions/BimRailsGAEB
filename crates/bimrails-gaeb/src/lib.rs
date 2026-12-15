//! Core library for reading and writing GAEB data.

#![forbid(unsafe_code)]

/// Returns the version of this crate.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

mod award;
mod bill;
mod cost;
pub use cost::{CostApproach, ElementalCosting};
mod decimal;
mod difference;
mod invoice;
mod location;
mod measurement;
pub use measurement::{Measurement, QtyDeterm, Takeoff};
mod order;
mod pricing;
mod reconcile;
pub use reconcile::Reconciliation;
mod rules;
#[cfg(feature = "libxml")]
mod schema;
mod transition;
mod translator;
pub use transition::IssueData;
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
pub use bill::PositionNumber;
pub use decimal::Decimal;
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
    Document, Editor, Element, Field, Version,
    conversion::{Conversion, Loss},
};

/// The version-independent model borrowed from a [`Document`].
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Model<'a> {
    /// Tender, offer or contract.
    Award(&'a Award),
    /// Invoice.
    Invoice(&'a Invoice),
    /// Supplier exchange.
    Order(&'a Order),
    /// Quantity determination.
    QtyDeterm(&'a QtyDeterm),
    /// Elemental costing.
    ElementalCosting(&'a ElementalCosting),
}

/// An identity from the GAEB entry schemas (targetNamespace, tgGAEB and DP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Profile {
    /// DA XML version, such as "3.3".
    pub version: Version,
    /// Exchange phase without the X prefix, e.g. "86ZR".
    pub phase: &'static str,
    /// Exact namespace URI, including legacy shared namespaces.
    pub namespace: &'static str,
    /// Direct child of GAEB containing the phase.
    pub family: &'static str,
}

/// Returns the distinct phase identities supported by the translators.
#[must_use]
pub fn profiles() -> &'static [Profile] {
    translator::profiles()
}

/// A diagnostic with one-based source coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Stable check identifier or XSD constraint.
    pub code: &'static str,
    /// Human-readable description.
    pub message: String,
    /// Source line.
    pub line: usize,
    /// Source column.
    pub column: usize,
}

impl Diagnostic {
    /// Create a diagnostic at one-based source coordinates.
    #[must_use]
    pub fn new(code: &'static str, message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            code,
            message: message.into(),
            line,
            column,
        }
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at {}:{}: {}",
            self.code, self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Diagnostic {}
