//! The registry of business rules.
use super::value::{self, Cache, Value};
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyTuple},
};

/// A registered business rule: diagnostic code, GAEB or BVBS reference
/// (``source``, reported as ``Diagnostic.rule_source``), description,
/// severity and the versions and exchange phases it applies to. Several
/// rules may share a code when their scope or reference differs.
///
/// An immutable value: compares equal by content, hashes, and pickles.
///
/// Raises ValueError if ``severity`` is neither ``"error"`` nor ``"hint"``.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct BusinessRule {
    /// Diagnostic code of a violation.
    #[pyo3(get)]
    code: String,
    /// GAEB or BVBS reference.
    #[pyo3(get)]
    source: String,
    /// Description of a violation.
    #[pyo3(get)]
    message: String,
    /// ``"error"`` for a mandatory rule, ``"hint"`` for a recommendation.
    #[pyo3(get)]
    severity: &'static str,
    versions: Vec<String>,
    phases: Vec<String>,
    // The tuples handed to Python, built on first access.
    shown: (Cache, Cache),
}

#[pymethods]
impl BusinessRule {
    #[new]
    #[pyo3(signature = (*, code, source, message, severity, versions, phases))]
    fn new(
        code: String,
        source: String,
        message: String,
        severity: &str,
        versions: Vec<String>,
        phases: Vec<String>,
    ) -> PyResult<Self> {
        let severity = match severity {
            "error" => "error",
            "hint" => "hint",
            _ => {
                return Err(PyValueError::new_err("severity must be 'error' or 'hint'"));
            }
        };
        Ok(Self {
            code,
            source,
            message,
            severity,
            versions,
            phases,
            shown: Default::default(),
        })
    }

    /// DA XML versions, such as ``('3.2', '3.3')``.
    #[getter]
    fn versions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.shown
            .0
            .get(py, || Ok(PyTuple::new(py, &self.versions)?.unbind()))
    }

    /// Exchange phases without the X prefix, such as ``('83', '86ZR')``.
    #[getter]
    fn phases<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.shown
            .1
            .get(py, || Ok(PyTuple::new(py, &self.phases)?.unbind()))
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for BusinessRule {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("code", &self.code)?;
        fields.set_item("source", &self.source)?;
        fields.set_item("message", &self.message)?;
        fields.set_item("severity", self.severity)?;
        fields.set_item("versions", &self.versions)?;
        fields.set_item("phases", &self.phases)?;
        Ok(fields)
    }
}

/// Return every registered business rule.
#[pyfunction]
pub(crate) fn business_rules() -> Vec<BusinessRule> {
    gaeb::business_rules()
        .iter()
        .map(|rule| BusinessRule {
            code: rule.code().to_owned(),
            source: rule.source().to_owned(),
            message: rule.message().to_owned(),
            severity: rule.severity().as_str(),
            versions: rule
                .versions()
                .iter()
                .map(|v| v.as_str().to_owned())
                .collect(),
            phases: rule.phases().map(|p| p.as_str().to_owned()).collect(),
            shown: Default::default(),
        })
        .collect()
}
