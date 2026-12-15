use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let dir = root.join("conversion_headers");
    let manifest = fs::read_to_string(dir.join("probe.tsv"))?;
    let rows: Vec<_> = manifest.lines().collect();
    assert_eq!(rows.len(), 15);
    let current = Schema::compile(rows[0].split('\t').next().ok_or("missing 3.3 XSD")?)?;
    let old = Schema::compile(rows[6].split('\t').next().ok_or("missing 3.2 XSD")?)?;
    for row in &rows[..6] {
        let name = row.rsplit('\t').next().ok_or("missing X83 variant")?;
        let source = fs::read(dir.join(format!("{name}-3.3.X83")))?;
        let mapped = fs::read(dir.join(format!("{name}-3.2.X83")))?;
        let doc = Document::read(&source);
        assert_eq!(current.validate(&doc), [], "{name}");
        let change = doc.convert("3.2")?;
        assert!(change.losses.is_empty() && change.open.is_empty(), "{name}");
        assert_eq!(change.document.as_bytes(), mapped, "{name}");
        assert_eq!(old.validate(&change.document), [], "{name}");
        let restored = change.document.convert_release("3.3", "2021-05")?;
        assert!(
            restored.losses.is_empty() && restored.open.is_empty(),
            "{name}"
        );
        assert_eq!(restored.document.as_bytes(), source, "{name}");
        assert_eq!(doc.as_bytes(), source, "{name}");
        assert_eq!(current.validate(&restored.document), [], "{name}");
    }
    let legacy = Schema::compile(rows[12].split('\t').next().ok_or("missing 3.1 XSD")?)?;
    flexible(&dir, &legacy, &old)
}

fn flexible(dir: &Path, legacy: &Schema, old: &Schema) -> Result<(), Box<dyn Error>> {
    let raw = fs::read(dir.join("flexible.X83"))?;
    let doc = Document::read(&raw);
    assert_eq!(legacy.validate(&doc), []);
    let result = doc.convert("3.2")?;
    assert_eq!(
        result.document.as_bytes(),
        fs::read(dir.join("mapped.X83"))?
    );
    assert_eq!(result.open, []);
    assert_eq!(old.validate(&result.document), []);
    let [loss] = result.losses.as_slice() else {
        return Err("expected one date change".into());
    };
    assert_eq!(loss.path, "/GAEB/GAEBInfo/VersDate");
    assert_eq!(loss.original, b"<VersDate>2008-05</VersDate>");
    assert_eq!(
        raw[loss.offset..loss.offset + loss.original.len()],
        loss.original
    );
    let restored = result.document.convert_release("3.1", "2007-06")?;
    assert_eq!(legacy.validate(&restored.document), []);
    assert_eq!(restored.open, []);
    assert_eq!(restored.losses, []);
    assert_eq!(
        restored.document.as_bytes(),
        fs::read(dir.join("restored.X83"))?
    );
    assert_eq!(doc.as_bytes(), raw);
    Ok(())
}
