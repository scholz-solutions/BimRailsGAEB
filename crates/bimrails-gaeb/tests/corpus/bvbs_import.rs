use bimrails_gaeb::{Document, Editor, Schema};
use std::{error::Error, fs, path::Path};

fn field<'a>(node: roxmltree::Node<'a, '_>, tag: &str) -> &'a str {
    node.children()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .unwrap_or_default()
}

// BVBS AVA §1.10, X81 archive 47, positions 1.10.25.10/20/30.
fn catalogue(xml: &roxmltree::Document<'_>) {
    let catalogs = xml
        .descendants()
        .filter(|n| n.has_tag_name("Ctlg") && field(*n, "CtlgID") == "CANKDEDI");
    assert!(
        catalogs
            .map(|n| (field(n, "CtlgType"), field(n, "CtlgName")))
            .eq([("cost group DIN 276-06", "DIN276_06")])
    );
    for (id, code) in [
        ("CBAFPKAA", "331"),
        ("CBHMAAAA", "332"),
        ("CBHMAGNA", "334"),
    ] {
        let links = xml
            .descendants()
            .filter(|n| n.has_tag_name("Item") && n.attribute("ID") == Some(id))
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name("CtlgAssign"));
        assert!(
            links
                .map(|n| (field(n, "CtlgID"), field(n, "CtlgCode")))
                .eq([("CANKDEDI", code)])
        );
    }
}

// BVBS Bauausführung §1.15, PDF 51 p. 6, X83 archive 52: 002.001.0040.
fn plaster(editor: &Editor, printed: &str) -> Result<(), Box<dyn Error>> {
    let bytes = editor.element("ID0F980048")?.to_bytes()?;
    let xml = roxmltree::Document::parse(str::from_utf8(&bytes)?)?;
    let lines: Vec<_> = printed.lines().collect();
    assert_eq!(lines.len(), 12);
    for (tag, expected) in [("OutlineText", &lines[..9]), ("DetailTxt", &lines[9..])] {
        let block = xml
            .descendants()
            .find(|n| n.has_tag_name(tag))
            .ok_or("missing plaster description")?;
        let mut actual = Vec::new();
        for p in block.descendants().filter(|n| n.has_tag_name("p")) {
            let text: String = p
                .children()
                .filter(roxmltree::Node::is_element)
                .map(|n| {
                    if n.has_tag_name("br") {
                        "\n"
                    } else {
                        n.text().unwrap_or_default()
                    }
                })
                .collect();
            actual.extend(text.split('\n').map(|s| s.trim().to_owned()));
        }
        assert_eq!(actual, expected);
    }
    Ok(())
}

// BVBS §1.17, offer 51 p. 7, X83 archive 52: 002.003.0010.
fn lead(editor: &Editor) -> Result<(), Box<dyn Error>> {
    let bytes = editor.element("ID0F9802D8")?.to_bytes()?;
    let xml = roxmltree::Document::parse(str::from_utf8(&bytes)?)?;
    let item = xml.root_element();
    assert_eq!(field(item, "SumDescr"), "Yes");
    assert_eq!((field(item, "Qty"), field(item, "QU")), ("1.000", "Stck"));
    let parts: Vec<_> = item
        .children()
        .filter(|node| node.has_tag_name("SubDescr"))
        .map(|node| ["SubDNo", "QtySpec", "Qty", "QU"].map(|tag| field(node, tag)))
        .collect();
    assert_eq!(
        parts,
        [
            ["01", "Yes", "2.000", "Stck"],
            ["02", "Yes", "3.000", "Stck"]
        ]
    );
    Ok(())
}

// BVBS AVA §1.2, PDF 46 pp. 5, 7, 9, 10 and 46.
pub(super) fn printed_notes(xml: &roxmltree::Document<'_>) {
    let extra: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("AddText"))
        .collect();
    assert_eq!(extra.len(), 9);
    let text = |i: usize| {
        extra[i]
            .descendants()
            .filter(roxmltree::Node::is_text)
            .filter_map(|n| n.text())
            .collect::<String>()
    };
    let numbers = text(3);
    for (value, count) in [("10.765", 15), ("10.75", 1), ("10.7", 3)] {
        assert_eq!(
            numbers
                .matches(&format!("1,45\u{a0}{value}\u{a0}cm"))
                .count(),
            count
        );
    }
    let colors = extra[4].descendants().filter_map(|n| {
        let (_, value) = n.attribute("style")?.split_once("color:rgb(")?;
        let (rgb, _) = value.split_once(')')?;
        (rgb != "0,0,0").then_some(rgb)
    });
    let palette = "128,0,0 0,128,0 128,128,0 0,0,128 128,0,128 0,128,128 128,128,128 \
                   192,192,192 255,0,0 0,255,0 255,255,0 0,0,255 255,0,255 0,255,255";
    assert!(colors.eq(palette.split_whitespace()));
    let grid = text(6);
    for entry in [
        "K9816/05",
        "K9816/06",
        "K9816/07",
        "9.9.98I876",
        "9.9.98I45678",
        "9.9.98I2345",
    ] {
        assert!(grid.contains(entry));
    }
    let images = extra[7].descendants().filter(|n| n.has_tag_name("image"));
    assert!(
        images
            .map(|n| n.attribute("width"))
            .eq([Some("320"), Some("395")])
    );
    assert!(text(8).ends_with("Er garantiert mit seiner Unterschrift die Einhaltung der Termine."));
}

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
        if phase == "83" {
            plaster(&editor, &fs::read_to_string(out.join("0040.txt"))?)?;
            lead(&editor)?;
        } else {
            let tree = roxmltree::Document::parse(str::from_utf8(doc.as_bytes())?)?;
            printed_notes(&tree);
            catalogue(&tree);
        }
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
