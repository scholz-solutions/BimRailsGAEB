//! Python bindings for `bimrails-gaeb`.

use pyo3::prelude::*;

/// Native extension module `bimrails_gaeb._core`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    /// Returns the version of the underlying Rust crate.
    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}
