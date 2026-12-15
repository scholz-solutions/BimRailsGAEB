use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn exact(doc: &Document, schema: &Schema, path: &Path) -> Result<()> {
    assert!(doc.as_bytes() == fs::read(path)?, "{}", path.display());
    assert!(doc.diagnostics().is_empty(), "{}", path.display());
    assert!(schema.validate(doc).is_empty(), "{}", path.display());
    assert!(doc.check_rules()?.is_empty(), "{}", path.display());
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let cases = fs::read_to_string(root.join("encoding_edits/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 4);
    for line in cases.lines() {
        let [xsd, old_xsd, folder, start, end]: [&str; 5] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid UTF-16 case")?;
        let (schema, old) = (Schema::compile(xsd)?, Schema::compile(old_xsd)?);
        let base = Path::new(folder);
        let raw = fs::read(base.join("source"))?;
        let doc = Document::read(&raw);
        exact(&doc, &schema, &base.join("source"))?;
        let invalid = Document::read(&fs::read(base.join("invalid"))?);
        assert!(!old.validate(&invalid).is_empty(), "{folder}");
        let result = doc.convert("3.2")?;
        exact(&result.document, &old, &base.join("converted"))?;
        let [loss] = result.losses.as_slice() else {
            return Err("expected one PrjID loss".into());
        };
        let offset = start.parse::<usize>()?;
        assert!(result.open.is_empty() && !loss.reason.is_empty());
        assert_eq!(loss.path, "/GAEB/PrjInfo/PrjID");
        assert_eq!(loss.offset, offset);
        assert_eq!(loss.original, raw[offset..end.parse::<usize>()?]);
        let back = result.document.convert_release("3.3", "2021-05")?;
        assert!(back.open.is_empty() && back.losses.is_empty());
        exact(&back.document, &schema, &base.join("back"))?;
        let duplicate = Document::read(&fs::read(base.join("duplicate"))?);
        assert!(schema.validate(&duplicate).is_empty(), "{folder}");
        assert!(
            duplicate
                .check_rules()?
                .iter()
                .any(|e| e.code == "oz.duplicate")
        );
        let error = doc
            .renumber(&schema, "position_1_10", "10", None)
            .err()
            .ok_or("duplicate OZ accepted")?;
        assert_eq!(error.code, "oz.duplicate");
        let numbered = doc.renumber(&schema, "position_1_10", "120", None)?;
        let removed = numbered.remove(&schema, "position_1_9")?;
        exact(&removed, &schema, &base.join("removed"))?;
        exact(&numbered, &schema, &base.join("numbered"))?;
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
