use super::{
    Diagnostic, Document, parse,
    rewrite::{self, Edit},
    scalar,
    shapes::{Edition, Shape},
};
use roxmltree::Node;
use std::ops::Range;

/// Source bytes omitted by the target translator.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Loss {
    /// Element or attribute path in the source.
    pub path: String,
    /// Why the target cannot carry these bytes.
    pub reason: String,
    /// Offset in the original UTF-8 input.
    pub offset: usize,
    /// Exact fragment, including leading whitespace for attributes.
    pub original: Vec<u8>,
}

/// A translated document may still require input to satisfy its target XSD.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Conversion {
    /// Document in the requested edition.
    pub document: Document,
    /// Omitted fragments in source order.
    pub losses: Vec<Loss>,
    /// Required input and unmapped extensions, located in the source.
    pub open: Vec<Diagnostic>,
}

impl Document {
    /// Change version, choosing the most recent release of the original phase.
    ///
    /// # Errors
    /// The input must be identifiable and the target must support this phase.
    pub fn convert(&self, version: &str) -> Result<Conversion, Diagnostic> {
        self.change_edition(version, None)
    }

    /// Select a specific target `VersDate`, e.g. for returning to an older release.
    ///
    /// # Errors
    /// The input must be identifiable and the release must support this phase.
    pub fn convert_release(&self, version: &str, release: &str) -> Result<Conversion, Diagnostic> {
        self.change_edition(version, Some(release))
    }

    fn change_edition(
        &self,
        version: &str,
        release: Option<&str>,
    ) -> Result<Conversion, Diagnostic> {
        let profile = self.identified()?;
        let target = Edition::find(version, profile.phase, release).ok_or_else(|| {
            self.at(
                0,
                "gaeb.unsupported",
                format!(
                    "X{} is unavailable in GAEB {version} ({})",
                    profile.phase,
                    release.unwrap_or("latest")
                ),
            )
        })?;
        let xml = parse(self.as_bytes())?;
        let root = xml.root_element();
        let header = |node: Node<'_, '_>, name: &str| node.has_tag_name((profile.namespace, name));
        let info = root
            .children()
            .find(|&n| header(n, "GAEBInfo"))
            .ok_or_else(|| self.at(0, "gaeb.missing", "missing GAEBInfo".into()))?;
        let member = |name| {
            info.children().find(|&n| header(n, name)).ok_or_else(|| {
                self.at(
                    info.range().start,
                    "gaeb.missing",
                    format!("missing GAEBInfo/{name}"),
                )
            })
        };
        let date = member("VersDate")?;
        let original = scalar(date);
        let source = Edition::find(profile.version, profile.phase, original.as_deref())
            .or_else(|| Edition::find(profile.version, profile.phase, None))
            .ok_or_else(|| self.at(0, "gaeb.unsupported", "unknown source edition".into()))?;
        let mut plan = Plan {
            doc: self,
            target,
            additions: vec![],
            losses: vec![],
            open: vec![],
        };
        plan.project(root, source);
        plan.losses.sort_by_key(|loss| loss.offset);
        plan.open.sort_by_key(|d| (d.line, d.column));
        let mut edits = plan.additions;
        rewrite::namespaces(
            self,
            profile.namespace,
            target.profile.namespace,
            &plan.losses,
            &mut edits,
        )?;
        rewrite::scalar(self, member("Version")?, target.profile.version, &mut edits)?;
        rewrite::scalar(self, date, target.date, &mut edits)?;
        edits.extend(plan.losses.iter().map(|l| Edit {
            range: l.offset..l.offset + l.original.len(),
            value: "",
        }));
        Ok(Conversion {
            document: rewrite::write(self, edits)?,
            losses: plan.losses,
            open: plan.open,
        })
    }
}

struct Plan<'a> {
    doc: &'a Document,
    target: Edition,
    additions: Vec<Edit<'static>>,
    losses: Vec<Loss>,
    open: Vec<Diagnostic>,
}

fn path(node: Node<'_, '_>) -> String {
    let parts: Vec<_> = node
        .ancestors()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    parts.into_iter().rev().fold(String::new(), |mut p, name| {
        p.push('/');
        p.push_str(name);
        p
    })
}

impl Plan<'_> {
    fn omit(&mut self, path: String, range: Range<usize>) {
        self.losses.push(Loss {
            path,
            reason: format!(
                "not representable in GAEB {} ({}) X{}",
                self.target.profile.version, self.target.date, self.target.profile.phase
            ),
            offset: range.start,
            original: self.doc.as_bytes()[range].to_vec(),
        });
    }

    fn attributes(&mut self, node: Node<'_, '_>, from: Shape, to: Shape) {
        for attr in node.attributes() {
            let name = match attr.namespace() {
                None => format!("@{}", attr.name()),
                Some("http://www.w3.org/XML/1998/namespace") => format!("@xml:{}", attr.name()),
                _ => continue,
            };
            let Some(old) = from.child(&name) else {
                continue;
            };
            if to
                .child(&name)
                .is_none_or(|new| new.incompatible(old, || Some(attr.value().to_owned())))
            {
                let mut range = attr.range();
                let data = self.doc.as_bytes();
                while range.start > 0 && data[range.start - 1].is_ascii_whitespace() {
                    range.start -= 1;
                }
                self.omit(format!("{}/{name}", path(node)), range);
            }
        }
    }

    fn required(&mut self, node: Node<'_, '_>, from: Shape, to: Shape, retained: &[&str]) {
        for name in to.required() {
            let found = match name.strip_prefix('@') {
                Some(attribute) => node.has_attribute(attribute),
                None => name.split('|').any(|n| retained.contains(&n)),
            };
            if !found
                && name == "@Type"
                && from.child(name).is_none()
                && matches!(
                    node.tag_name().name().strip_prefix("LblUPComp"),
                    Some("1" | "2" | "3" | "4" | "5" | "6")
                )
            {
                // GAEB 3.2–3.4 tgLblUpComp/tgUpCompType: a legacy
                // component label carries no classification.
                let range = node.range();
                let start = range.start
                    + self.doc.as_bytes()[range]
                        .iter()
                        .position(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
                        .unwrap_or_default();
                self.additions.push(Edit {
                    range: start..start,
                    value: r#" Type="Unknown""#,
                });
            } else if !found {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.required",
                    format!("missing {}/{name}", path(node)),
                ));
            }
        }
        // GAEB 3.1 tgSubDescr: choice. From 3.2 tgSubDescr requires
        // QtySpec before QtyTBD. Keep the decision visible to the caller.
        if node.tag_name().name() == "SubDescr"
            && self.target.profile.version != "3.1"
            && retained.contains(&"QtyTBD")
            && !retained.contains(&"QtySpec")
        {
            self.open.push(self.doc.at(
                node.range().start,
                "gaeb.required",
                format!("missing {}/QtySpec before QtyTBD", path(node)),
            ));
        }
    }

    fn keep(
        &self,
        node: Node<'_, '_>,
        child: Node<'_, '_>,
        old: Shape,
        to: Shape,
    ) -> Option<Shape> {
        let name = child.tag_name().name();
        let target = to.child(name)?;
        if node.tag_name().name() == "GAEBInfo" && matches!(name, "Version" | "VersDate") {
            return Some(target);
        }
        if name == "QtySpec"
            && node.tag_name().name() == "SubDescr"
            && self.target.profile.version == "3.1"
            && node.children().any(|n| {
                n.has_tag_name((node.tag_name().namespace().unwrap_or_default(), "QtyTBD"))
            })
        {
            return None;
        }
        (!target.incompatible(old, || scalar(child))).then_some(target)
    }

    fn project(&mut self, root: Node<'_, '_>, source: Edition) {
        let namespace = source.profile.namespace;
        let mut pending = vec![(root, source.root, self.target.root)];
        while let Some((node, from, to)) = pending.pop() {
            self.attributes(node, from, to);
            let mut retained = Vec::new();
            for child in node.children().filter(Node::is_element) {
                if child.tag_name().namespace() != Some(namespace) {
                    self.open.push(self.doc.at(
                        child.range().start,
                        "gaeb.extension",
                        format!(
                            "preserved extension {:?} at {}",
                            child.tag_name(),
                            path(child)
                        ),
                    ));
                    continue;
                }
                let name = child.tag_name().name();
                let Some(old) = from.child(name) else {
                    retained.push(name);
                    continue;
                };
                if let Some(new) = self.keep(node, child, old, to) {
                    pending.push((child, old, new));
                    retained.push(name);
                } else {
                    self.omit(path(child), child.range());
                }
            }
            self.required(node, from, to, &retained);
        }
    }
}
