use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("bvbs-import");
    let cases = fs::read_to_string(out.join("probe.tsv"))?;
    assert_eq!(cases.lines().count(), 2);
    for (row, count) in cases.lines().zip([96, 40]) {
        let parts: Vec<_> = row.split('\t').collect();
        let &[xsd, exported, "3.3", phase, source, _] = parts.as_slice() else {
            return Err("invalid BVBS import case".into());
        };
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        let profile = doc.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), ("3.3", phase));
        assert_eq!(doc.diagnostics(), []);
        assert_eq!(doc.check_rules()?, []);
        assert_eq!(Schema::compile(xsd)?.validate(&doc), []);
        assert!(doc.to_bytes().as_ref() == raw && raw == fs::read(exported)?);
        let spans = fs::read_to_string(out.join(format!("{phase}.tsv")))?;
        assert_eq!(spans.lines().count(), count);
        let editor = doc.editor();
        for line in spans.lines() {
            let parts: Vec<_> = line.split('\t').collect();
            let &[id, start, end] = parts.as_slice() else {
                return Err("invalid BVBS element".into());
            };
            let range = start.parse::<usize>()?..end.parse::<usize>()?;
            assert!(editor.element(id)?.to_bytes()? == raw[range]);
        }
    }
    Ok(())
}
