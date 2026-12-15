use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let table = fs::read_to_string(root.join("measurements/sortsys.expected"))?;
    let cases = fs::read_to_string(root.join("embedded/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 35);
    for line in cases.lines() {
        let [xsd, path, version, phase, _, mode]: [&str; 6] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid embedded measurement case")?;
        let raw = fs::read(path)?;
        let doc = Document::read(&raw);
        let profile = doc.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), (version, phase));
        assert_eq!(
            Schema::compile(xsd)?.validate(&doc).is_empty(),
            mode != "method",
            "{path}"
        );
        if mode == "ok" {
            let mut rows = table.lines();
            let values = doc.measurements()?;
            assert_eq!(values.len(), 6);
            for item in &values {
                super::measurements::verify(&mut rows, item)?;
            }
            assert!(rows.next().is_none());
        } else {
            let error = doc
                .measurements()
                .err()
                .ok_or("accepted malformed measurement")?;
            assert_eq!(error.code, format!("measurement.{mode}"), "{path}");
            assert!(error.line > 0 && error.column > 0);
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
