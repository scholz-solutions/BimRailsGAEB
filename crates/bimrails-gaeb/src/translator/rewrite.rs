use super::{Diagnostic, Document, edits::append::at_end};
use quick_xml::escape::escape;
use quick_xml::{Reader, XmlVersion, events::Event};
use roxmltree::Node;
use std::ops::Range;

pub(super) type Changes = Vec<(Range<usize>, String)>;

pub(super) fn apply(doc: &Document, changes: &Changes) -> Result<Document, Diagnostic> {
    let edits = changes.iter().map(|(range, value)| Edit {
        range: range.clone(),
        value,
    });
    write(doc, edits.collect())
}

pub(super) fn replace(
    doc: &Document,
    node: Node<'_, '_>,
    value: &str,
    changes: &mut Changes,
) -> Result<(), Diagnostic> {
    if super::scalar(node).as_deref() == Some(value) {
        return Ok(());
    }
    let mut clear = Vec::new();
    scalar(doc, node, "", &mut clear)?;
    let mut spans = clear.into_iter();
    if let Some(first) = spans.next() {
        // rewrite::scalar reports only the contents of a CDATA section.
        let text = if doc.xml_bytes()[..first.range.start].ends_with(b"<![CDATA[") {
            value.replace("]]>", "]]]]><![CDATA[>")
        } else {
            escape(value).into_owned()
        };
        changes.push((first.range, text));
        changes.extend(spans.map(|e| (e.range, String::new())));
    } else {
        changes.push(at_end(node, escape(value).into_owned())?);
    }
    Ok(())
}

pub(super) fn whitespace<'a>(node: Node<'a, 'a>) -> &'a str {
    node.prev_sibling()
        .filter(Node::is_text)
        .map(|n| &n.document().input_text()[n.range()])
        .filter(|s| s.bytes().all(|b| b.is_ascii_whitespace()))
        .unwrap_or_default()
}

pub(super) struct Edit<'a> {
    pub range: Range<usize>,
    pub value: &'a str,
}

pub(super) fn write(doc: &Document, mut edits: Vec<Edit<'_>>) -> Result<Document, Diagnostic> {
    edits.sort_unstable_by_key(|e| (e.range.start, e.range.end));
    let bytes = doc.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    for edit in edits {
        if edit.range.end > doc.xml_bytes().len() || edit.range.start > edit.range.end {
            return Err(doc.at(0, "gaeb.rewrite", "invalid source range".into()));
        }
        let Some(unchanged) = bytes.get(offset..doc.original_offset(edit.range.start)) else {
            return Err(doc.at(
                edit.range.start,
                "gaeb.rewrite",
                "overlapping changes".into(),
            ));
        };
        output.extend_from_slice(unchanged);
        if let Some(source) = &doc.encoded {
            source.order.append(edit.value, &mut output);
        } else {
            output.extend_from_slice(edit.value.as_bytes());
        }
        offset = doc.original_offset(edit.range.end);
    }
    output.extend_from_slice(
        bytes
            .get(offset..)
            .ok_or_else(|| doc.at(0, "gaeb.rewrite", "invalid source range".into()))?,
    );
    let result = Document::read(&output);
    result.identified()?;
    Ok(result)
}

// roxmltree exposes in-scope namespaces without source ranges. A second,
// borrowed token stream locates the actual declarations, including redeclarations.
pub(super) fn namespaces(
    doc: &Document,
    old: &str,
    new: &'static str,
    removed: &[super::conversion::Loss],
    edits: &mut Vec<Edit<'_>>,
) -> Result<(), Diagnostic> {
    if old == new {
        return Ok(());
    }
    let bytes = doc.xml_bytes();
    let mut reader = Reader::from_reader(bytes);
    loop {
        let event = reader
            .read_event()
            .map_err(|e| doc.at(0, "xml.namespace", e.to_string()))?;
        let tag = match event {
            Event::Start(tag) | Event::Empty(tag) => tag,
            Event::Eof => break,
            _ => continue,
        };
        for attr in tag.attributes().with_checks(false) {
            let attr = attr.map_err(|e| doc.at(0, "xml.namespace", e.to_string()))?;
            if attr.key.as_namespace_binding().is_none() {
                continue;
            }
            let uri = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| doc.at(0, "xml.namespace", e.to_string()))?;
            if uri == old {
                let range = bytes
                    .subslice_range(attr.value.as_bytes())
                    .ok_or_else(|| doc.at(0, "xml.namespace", "namespace outside source".into()))?;
                let index = removed.partition_point(|loss| loss.offset <= range.start);
                if index == 0
                    || range.start >= removed[index - 1].offset + removed[index - 1].original.len()
                {
                    edits.push(Edit {
                        range: range.into(),
                        value: new,
                    });
                }
            }
        }
    }
    Ok(())
}

pub(super) fn scalar(
    doc: &Document,
    node: Node<'_, '_>,
    value: &'static str,
    edits: &mut Vec<Edit<'_>>,
) -> Result<(), Diagnostic> {
    if super::scalar(node).as_deref() == Some(value) {
        return Ok(());
    }
    let start = node.range().start;
    let bytes = &doc.xml_bytes()[node.range()];
    let mut reader = Reader::from_reader(bytes);
    let mut replacement = value;
    loop {
        let pos = bytes.len() - reader.get_ref().len();
        let event = reader
            .read_event()
            .map_err(|e| doc.at(start, "xml.scalar", e.to_string()))?;
        let end = bytes.len() - reader.get_ref().len();
        let range = match event {
            Event::Eof => break,
            Event::Text(_) | Event::GeneralRef(_) => pos..end,
            Event::CData(_) => pos + 9..end - 3,
            _ => continue,
        };
        edits.push(Edit {
            range: start + range.start..start + range.end,
            value: replacement,
        });
        replacement = "";
    }
    if !replacement.is_empty() {
        return Err(doc.at(
            start,
            "gaeb.missing",
            format!("missing text for {}", node.tag_name().name()),
        ));
    }
    Ok(())
}
