use super::{Document, Xml, detect, fields};
use std::{ops::Range, sync::Arc, thread};

fn joined<T>(worker: thread::ScopedJoinHandle<'_, T>) -> T {
    worker
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

pub(super) fn both<T: Send, U>(worker: impl Fn() -> T + Sync, local: impl FnOnce() -> U) -> (T, U) {
    if !cfg!(feature = "parallel") {
        return (worker(), local());
    }
    thread::scope(|scope| {
        let handle = thread::Builder::new().spawn_scoped(scope, &worker);
        let value = local();
        (handle.map_or_else(|_| worker(), joined), value)
    })
}

const OPEN: &str = "<Description>";
const CLOSE: &str = "</Description>";

fn descriptions(input: &str) -> Option<Vec<Range<usize>>> {
    let mut ranges = vec![];
    let mut offset = 0;
    while let Some(i) = input.get(offset..)?.find(OPEN) {
        let start = offset.checked_add(i)?;
        offset = start
            .checked_add(input.get(start..)?.find(CLOSE)?)?
            .checked_add(CLOSE.len())?;
        ranges.push(start..offset);
    }
    Some(ranges)
}

// A boundary found in character data, comments or CDATA cannot substitute
// for a whole element. Both parses must agree on every byte range.
fn plain<'a>(fragment: &'a str, literals: &mut Vec<&'a str>) -> Option<()> {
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
    literals.clear();
    let mut start = 0;
    for node in root.descendants().skip(1) {
        if node.is_text() {
            let r = node.range();
            let raw = fragment.get(r.clone())?;
            if !raw.trim().is_empty() && !raw.contains(['<', '&']) {
                literals.push(fragment.get(start..r.start)?);
                start = r.end;
            }
        }
        if !node.is_element() {
            continue;
        }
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
    literals.push(fragment.get(start..)?);
    Some(())
}

// XML 1.0 §2.2, §2.4. Only complete text tokens may differ. All markup
// stays byte-identical to the parsed fragment, including namespace bindings.
fn same_markup(mut fragment: &str, literals: &[&str]) -> Option<()> {
    let (&tail, parts) = literals.split_last()?;
    for &prefix in parts {
        let rest = fragment.strip_prefix(prefix)?;
        let (text, next) = rest.split_at(rest.find('<')?);
        if text.contains("]]>")
            || text.chars().any(|c| {
                matches!(c, '&' | '\u{fffe}' | '\u{ffff}')
                    || (c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
            })
        {
            return None;
        }
        fragment = next;
    }
    (fragment == tail).then_some(())
}

fn check_descriptions(input: &str, ranges: &[Range<usize>]) -> Option<()> {
    let mut previous = "";
    let mut literals = Vec::new();
    for range in ranges {
        let fragment = input.get(range.clone())?;
        if fragment != previous && same_markup(fragment, &literals).is_none() {
            plain(fragment, &mut literals)?;
        }
        previous = fragment;
    }
    Some(())
}

fn project(input: &str, ranges: &[Range<usize>]) -> Option<Document> {
    let mut masked = input.as_bytes().to_vec();
    for r in ranges {
        // Keep the byte offsets but avoid creating a large whitespace text node.
        let start = r.start.checked_add(OPEN.len().checked_sub(1)?)?;
        let end = r.end.checked_sub(2)?;
        masked.get_mut(start..end)?.fill(b' ');
        *masked.get_mut(end)? = b'/';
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
    let mut model = profile.version.translator().read(root, profile);
    // Diagnostics from roxmltree need the original line breaks.
    model.family.as_ref()?.as_ref().ok()?;
    model
        .contract
        .as_ref()
        .map(Result::as_ref)
        .transpose()
        .ok()?;
    Some(Document {
        view: None,
        encoded: None,
        bytes: input.as_bytes().into(),
        profile: Some(profile),
        diagnostics: vec![],
        decimals: fields(root, profile, &mut model.observations.widths),
        content: Arc::new(model),
        well_formed: true,
    })
}

pub(super) fn read(bytes: &[u8], order: Option<super::utf16::Order>) -> Option<Document> {
    let workers = thread::available_parallelism()
        .ok()?
        .get()
        .min(4)
        .saturating_sub(1);
    if u32::try_from(bytes.len()).is_err() {
        return None;
    }
    let input = super::source(bytes, order).ok()?;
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
            if worker.ok().and_then(joined).is_none() {
                doc = None;
            }
        }
        doc
    })
}
