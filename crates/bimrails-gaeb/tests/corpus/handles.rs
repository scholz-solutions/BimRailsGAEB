use bimrails_gaeb::{Document, Editor, Element, Schema};
use std::{error::Error, fs, path::Path};

fn deleted(handle: &Element) -> bool {
    handle
        .to_bytes()
        .is_err_and(|error| error.code == "edit.deleted")
}

fn reinsert(
    editor: &Editor,
    schema: &Schema,
    anchor: &str,
    area: &[u8],
    raw: &[u8],
) -> Result<(), Box<dyn Error>> {
    let parent = editor.element("area0")?;
    let child = editor.element("area1")?;
    let content = child.to_bytes()?;
    assert!(editor.renumber(schema, "area0", "20", None).is_err());
    assert!(parent.to_bytes()? == area && child.to_bytes()? == content);
    editor.remove(schema, "area0")?;
    assert!(editor.document()?.as_bytes() == raw);
    assert!(deleted(&parent) && deleted(&child));
    editor.insert_before(schema, anchor, area)?;
    assert!(deleted(&parent) && deleted(&child));
    assert!(editor.element("area1")?.to_bytes()? == content);
    Ok(())
}

fn verify(row: &[&str], schema: &Schema, raw: &[u8]) -> Result<bool, Box<dyn Error>> {
    let &[_, _, op, key, arg, status, target] = row else {
        return Err("invalid tree edit case".into());
    };
    let editor = Document::read(raw).editor();
    let handle = editor.element(key)?;
    let alias = editor.element(&format!(" {key}\t"))?;
    let before = handle.to_bytes()?;
    let original = str::from_utf8(&before)?;
    assert!(
        original.contains(&format!(" ID=\"{key}\""))
            || original.contains(&format!(" ID=\" {key}&#x9;\""))
    );
    assert!(str::from_utf8(raw)?.contains(original));
    let fragment = if matches!(op, "insert_before" | "replace") {
        fs::read(arg)?
    } else {
        vec![]
    };
    let result = match op {
        "remove" => editor.remove(schema, key),
        "move_before" => editor.move_before(schema, key, arg),
        "replace" => editor.replace(schema, key, &fragment),
        "insert_before" => editor.insert_before(schema, key, &fragment),
        _ => return Err("unknown tree edit".into()),
    };
    if status != "ok" {
        assert!(result.is_err(), "{target}");
        assert!(editor.document()?.as_bytes() == raw);
        drop(editor);
        assert!(handle.to_bytes()? == before, "{target}");
        return Ok(false);
    }
    result?;
    let subtree = fragment.starts_with(b"<BoQCtgy ID=\"area0\"");
    if subtree {
        reinsert(&editor, schema, key, &fragment, raw)?;
    }
    assert!(
        editor.document()?.as_bytes() == fs::read(target)?,
        "{target}"
    );
    drop(editor);
    assert_eq!(alias.to_bytes(), handle.to_bytes(), "{target}");
    match op {
        "remove" => assert!(deleted(&handle), "{target}"),
        "replace" => assert!(handle.to_bytes()? == fragment, "{target}"),
        _ => assert!(handle.to_bytes()? == before, "{target}"),
    }
    Ok(subtree)
}

fn prefixed(out: &Path, schema: &Schema) -> Result<(), Box<dyn Error>> {
    let source = fs::read(out.join("prefix.X83"))?;
    let restored = fs::read(out.join("restored.X83"))?;
    let key = "position_1_0";
    let editor = Document::read(&source).editor();
    let item = editor.element(key)?;
    let part = item.to_bytes()?;
    assert!(part == fs::read(out.join("item.xml"))?);
    editor.replace(schema, key, &part)?;
    assert!(editor.document()?.as_bytes() == restored && item.to_bytes()? == part);
    editor.remove(schema, key)?;
    assert!(editor.document()?.as_bytes() == fs::read(out.join("removed.X83"))?);
    editor.insert_before(schema, "position_1_1", &part)?;
    assert!(editor.document()?.as_bytes() == restored && deleted(&item));
    assert!(editor.element(key)?.to_bytes()? == part);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("tree_edits/cases.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    let mut subtrees = 0;
    for batch in rows.chunk_by(|a, b| a.get(..2) == b.get(..2)) {
        let &[xsd, source, ..] = batch[0].as_slice() else {
            return Err("missing tree edit source".into());
        };
        let schema = Schema::compile(xsd)?;
        if Path::new(source).ends_with("sortsys.x83") {
            prefixed(&root.join("tree_edits"), &schema)?;
        }
        let raw = fs::read(source)?;
        for row in batch {
            subtrees += usize::from(verify(row, &schema, &raw)?);
        }
    }
    assert_eq!(subtrees, 4);
    Ok(())
}
