//! The class `WorkPackage`. `build.rs` generates its methods `create_…` from those of the
//! library.

#![expect(clippy::doc_markdown, reason = "the documentation is for Python")]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bimrails_gaeb::{Document, Error, Notice, WorkPackage};
use pyo3::prelude::*;

use crate::bridge::{Bridge, Tuple, error};
use crate::document::PyNotice;
use crate::model::{PyDocument, PyPriceComparison};

/// A work package (Vergabeeinheit): all documents about one bill of quantities, from the
/// first description to the invoice.
///
/// Each document stays what it is, and a new one is made from it: `create_order` takes the
/// bid that the client accepts. The package looks up what else is needed, here the tender,
/// because a bid has prices but no texts. Entries belong together if they have the same
/// ordinal number::
///
///     package = WorkPackage([tender, bid, other_bid])
///     order, changes = package.create_order(bid)
///     package.add(order.__replace__(creation=creation))
///
/// The methods `create_…` only read the package. They return a draft, and what was left out
/// or replaced:
///
/// - The new document has the given version, or else that of the document it is made from. An
///   order made from a bid has the version of the tender.
/// - Nothing is made up. If something is missing, such as the tender, or the client of an
///   order, it is missing in the new document too, and `Document.notices` lists it.
/// - Content that the new kind does not allow is left out, e.g. the prices of a cost
///   estimate in a tender. Entries that are marked as dropped are left out if the kind does
///   not allow the mark.
/// - `Document.creation` keeps the date and the time but loses the names of the programs if the
///   version or kind changes. The caller sets all of it.
///
/// Each document can be made from any other one that contains the information.
///
/// The package trusts the caller that its documents belong together. If several documents of
/// a kind are possible, the one added last counts. A call order under a time contract has
/// invoices of its own, so it needs a package of its own, together with the time contract.
///
/// The orders that were added after an order are for changes (Nachträge). A quantity
/// determination, a call order and an invoice for the first one also contain their entries.
/// An entry with the same number replaces the old one. The first order has to be in the
/// package as it is: a changed copy is another document, without later orders.
///
/// - Entries of a change order whose status is not `Approved` are left out. Without a status
///   of its own, an entry has that of its category or bill.
/// - Each order has its own VAT rate, discounts and lump sums. The items therefore get the
///   rate, and the discounts and lump sums of bills and categories in percent.
///
/// Several threads can use a package at the same time.
#[pyclass(frozen, name = "WorkPackage", module = "bimrails_gaeb")]
pub struct PyWorkPackage(Mutex<WorkPackage>);

#[pymethods]
impl PyWorkPackage {
    #[new]
    #[pyo3(signature = (documents = Tuple(Vec::new())))]
    fn new(documents: Tuple<PyDocument>) -> Self {
        let documents = documents.0.into_iter().map(|it| it.0);
        Self(Mutex::new(documents.collect()))
    }

    /// The documents in the order in which they were added.
    #[getter]
    fn documents(&self) -> Tuple<PyDocument> {
        let package = self.lock();
        Tuple(
            package
                .documents()
                .iter()
                .cloned()
                .map(PyDocument)
                .collect(),
        )
    }

    /// Adds a document.
    fn add(&self, document: PyDocument) {
        self.lock().add(document.0);
    }

    /// Compares the prices of all bids in the package, and those of the last cost estimate,
    /// item by item.
    ///
    /// The tender in the package says which items count, because a bid does not. Bids for
    /// something else, such as a change order, belong in another package for this.
    fn compare_bids(&self, py: Python<'_>) -> PyPriceComparison {
        let package = self.lock().clone();
        py.detach(|| package.compare_bids()).to_python()
    }

    fn __repr__(&self) -> String {
        format!("WorkPackage(<{} documents>)", self.lock().documents().len())
    }

    fn __getnewargs__(&self) -> (Tuple<PyDocument>,) {
        (self.documents(),)
    }
}

impl PyWorkPackage {
    /// The package cannot be half changed, so it does not matter if another thread failed.
    fn lock(&self) -> MutexGuard<'_, WorkPackage> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Creates a document. Releases the GIL and the lock, because this can take long.
    pub fn create(
        &self,
        py: Python<'_>,
        create: impl FnOnce(&WorkPackage) -> Result<(Document, Vec<Notice>), Error> + Send,
    ) -> PyResult<(PyDocument, Tuple<PyNotice>)> {
        let package = self.lock().clone();
        let (document, changes) = py.detach(|| create(&package)).map_err(error)?;
        Ok((PyDocument(Arc::new(document)), PyNotice::all(changes)))
    }
}
