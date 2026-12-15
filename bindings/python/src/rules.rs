//! The registry of business rules.
use bimrails_gaeb as gaeb;
use pyo3::prelude::*;

/// A registered business rule: diagnostic code, GAEB or BVBS reference
/// (``source``, reported as ``Diagnostic.rule_source``), description and the
/// versions and exchange phases it applies to. Several rules may share a code
/// when their scope or reference differs.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct BusinessRule {
    /// Diagnostic code of a violation.
    code: &'static str,
    /// GAEB or BVBS reference.
    source: &'static str,
    /// Description of a violation.
    message: &'static str,
    /// DA XML versions, such as ``['3.2', '3.3']``.
    versions: Vec<&'static str>,
    /// Exchange phases without the X prefix, such as ``['83', '86ZR']``.
    phases: Vec<&'static str>,
}

#[pymethods]
impl BusinessRule {
    fn __repr__(&self) -> String {
        format!(
            "<BusinessRule {} ({}) versions={:?} phases={:?}>",
            self.code, self.source, self.versions, self.phases
        )
    }
}

/// Return every registered business rule.
#[pyfunction]
pub(crate) fn business_rules() -> Vec<BusinessRule> {
    gaeb::business_rules()
        .iter()
        .map(|rule| BusinessRule {
            code: rule.code(),
            source: rule.source(),
            message: rule.message(),
            versions: rule.versions().iter().map(|v| v.as_str()).collect(),
            phases: rule.phases().map(gaeb::Phase::as_str).collect(),
        })
        .collect()
}
