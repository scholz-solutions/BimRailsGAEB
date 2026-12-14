//! Core library for reading and writing GAEB data.

#![forbid(unsafe_code)]

/// Returns the version of this crate.
///
/// ```
/// assert!(!bimrails_gaeb::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_package() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
    }
}
