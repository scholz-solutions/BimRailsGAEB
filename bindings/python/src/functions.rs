//! The functions of the library. They release the GIL, so that other Python
//! threads run in the meantime.

#![expect(clippy::doc_markdown, reason = "the documentation is for Python")]

use pyo3::prelude::*;

use crate::bridge::{Bridge, error};
use crate::model::{PyDocument, PyVersion};

/// Reads a GAEB XML document of any version.
///
/// Totals, VAT and all other amounts that follow from quantities, prices and
/// rates are not read but calculated, here and after every change of the
/// document.
///
/// White space around texts is dropped, except in formatted text, images,
/// style sheets and rows of quantity takeoffs.
///
/// Raises:
///     ValueError: The text is not well-formed XML or nested too deeply, or
///         its version or phase is missing or unknown.
#[pyfunction]
pub fn read_str(py: Python<'_>, text: &str) -> PyResult<PyDocument> {
    let document = py.detach(|| bimrails_gaeb::read_str(text));
    document.map(PyDocument).map_err(error)
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The library does not validate: it writes what is in the document, also if
/// something is still missing. So work can be saved at any time, and `read_str`
/// reads all of it again. `convert` leaves out what the version and phase have
/// no place for.
///
/// Raises:
///     ValueError: Content would get lost, because XML has no way to say it,
///         e.g. a control character.
#[pyfunction]
pub fn write_string(py: Python<'_>, document: &PyDocument) -> PyResult<String> {
    let text = py.detach(|| bimrails_gaeb::write_string(&document.0));
    text.map_err(error)
}

/// Returns the version of the library.
#[pyfunction]
pub fn version() -> &'static str {
    bimrails_gaeb::version()
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "PyO3 needs `&self`")]
#[pymethods]
impl PyVersion {
    /// The version number as written, e.g. `3.1`.
    fn number(&self) -> PyResult<&'static str> {
        Ok(bimrails_gaeb::Version::from_python(*self)?.number())
    }

    /// The edition written as `VersDate`.
    fn edition(&self) -> PyResult<&'static str> {
        Ok(bimrails_gaeb::Version::from_python(*self)?.edition())
    }
}
