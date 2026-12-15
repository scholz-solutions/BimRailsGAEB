use super::{Document, Projection, Xml, detect, fields};
use std::{ops::Range, sync::Arc, thread};

const OPEN: &str = "<Description>";
const CLOSE: &str = "</Description>";

fn descriptions(input: &str) -> Option<Vec<Range<usize>>> {
    let mut ranges = vec![];
    let mut offset = 0;
    while let Some(i) = input[offset..].find(OPEN) {
        let start = offset + i;
        offset = start + input[start..].find(CLOSE)? + CLOSE.len();
        ranges.push(start..offset);
    }
    Some(ranges)
}

// A boundary found in character data, comments or CDATA cannot substitute
// for a whole element. Both parses must agree on every byte range.
fn plain(fragment: &str) -> Option<()> {
    if fragment.contains("xmlns") {
        return None;
    }
    let xml = Xml::parse(fragment).ok()?;
    let root = xml.root_element();
    if !root.has_tag_name("Description") || root.range() != (0..fragment.len()) {
        return None;
    }
    // GAEB Lib tgCompleteText/tgOutlTxt. Keep extensions and semantic
    // elements (e.g. TextComplement) in the full projection.
    for node in root
        .descendants()
        .skip(1)
        .filter(roxmltree::Node::is_element)
    {
        if !matches!(
            node.tag_name().name(),
            "Description"
                | "CompleteText"
                | "DetailTxt"
                | "Text"
                | "OutlineText"
                | "OutlTxt"
                | "TextOutlTxt"
                | "p"
                | "span"
                | "div"
                | "br"
                | "ol"
                | "ul"
                | "li"
                | "table"
                | "tr"
                | "td"
        ) {
            return None;
        }
    }
    Some(())
}

fn check_descriptions(input: &str, ranges: &[Range<usize>]) -> Option<()> {
    let mut previous = "";
    for range in ranges {
        let fragment = &input[range.clone()];
        if fragment != previous {
            plain(fragment)?;
            previous = fragment;
        }
    }
    Some(())
}

fn project(input: &str, ranges: &[Range<usize>]) -> Option<Document> {
    let mut masked = input.as_bytes().to_vec();
    for r in ranges {
        // Keep the byte offsets but avoid creating a large whitespace text node.
        masked[r.start + OPEN.len() - 1..r.end - 2].fill(b' ');
        masked[r.end - 2] = b'/';
    }
    let xml = Xml::parse(std::str::from_utf8(&masked).ok()?).ok()?;
    let root = xml.root_element();
    let profile = detect(root).ok()?;
    let mut nodes = root.descendants().filter(|n| n.has_tag_name("Description"));
    for r in ranges {
        let node = nodes.next()?;
        if node.range() != *r
            || !node
                .parent_element()?
                .has_tag_name((profile.namespace, "Item"))
        {
            return None;
        }
    }
    let model = Projection::read(root, profile);
    // Diagnostics from roxmltree need the original line breaks.
    if matches!(model.bid, Some(Err(_))) {
        return None;
    }
    Some(Document {
        bytes: input.as_bytes().into(),
        profile: Some(profile),
        diagnostics: vec![],
        decimals: fields(root, profile).collect(),
        content: Arc::new(model),
        well_formed: true,
    })
}

pub(super) fn read(bytes: &[u8]) -> Option<Document> {
    let workers = thread::available_parallelism().ok()?.get().min(4) - 1;
    if u32::try_from(bytes.len()).is_err() {
        return None;
    }
    let input = std::str::from_utf8(bytes).ok()?;
    let ranges = descriptions(input)?;
    if ranges.len() < workers || ranges.iter().map(Range::len).sum::<usize>() < input.len() / 2 {
        return None;
    }
    if workers == 0 {
        check_descriptions(input, &ranges)?;
        return project(input, &ranges);
    }
    thread::scope(|scope| {
        let mut handles = vec![];
        for group in ranges.chunks(ranges.len().div_ceil(workers)) {
            handles.push(
                thread::Builder::new()
                    .spawn_scoped(scope, move || check_descriptions(input, group)),
            );
        }
        let mut doc = project(input, &ranges);
        // Join all workers even if a previous chunk needs the full parser.
        for worker in handles {
            if worker.ok().and_then(|h| h.join().ok()).flatten().is_none() {
                doc = None;
            }
        }
        doc
    })
}
