use crate::{
    Decimal, Diagnostic, Profile,
    profiles::{DECIMALS, PROFILES},
};
use roxmltree::{Document as Xml, Node};
use std::sync::Arc;

/// A decimal occurrence in a translated document, in source order.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Field {
    /// GAEB element name.
    pub name: &'static str,
    /// Byte offset of the opening tag.
    pub offset: usize,
    /// Exact value and lexical form.
    pub number: Decimal,
}

/// Lossless translation result. Even malformed input can be recovered with
/// [`Document::as_bytes`]. Identity checks are separate from XSD validation.
#[derive(Clone, Debug)]
pub struct Document {
    bytes: Arc<[u8]>,
    profile: Option<Profile>,
    diagnostics: Vec<Diagnostic>,
    decimals: Vec<Field>,
    pub(crate) well_formed: bool,
}

impl Document {
    /// Read UTF-8 XML in memory. DTDs are disabled, including internal subsets.
    /// No URI in an instance is ever dereferenced.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let mut doc = Self {
            bytes: bytes.into(),
            profile: None,
            diagnostics: vec![],
            decimals: vec![],
            well_formed: false,
        };
        match parse(bytes) {
            Err(error) => doc.diagnostics.push(error),
            Ok(xml) => {
                doc.well_formed = true;
                let root = xml.root_element();
                match detect(root) {
                    Ok(profile) => {
                        doc.profile = Some(profile);
                        doc.decimals = fields(root, profile).collect();
                    }
                    Err(errors) => doc.diagnostics = errors,
                }
            }
        }
        doc
    }

    /// Return the original bytes including BOM, comments and unknown markup.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Identity, only when all header and phase values agree.
    #[must_use]
    pub fn profile(&self) -> Option<Profile> {
        self.profile
    }

    /// Parsing and identity errors. Use [`crate::Schema::validate`] for XSD errors.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Numeric content of GAEB elements with decimal declarations in the XSD
    /// catalog. This lexical projection does not establish schema validity.
    #[must_use]
    pub fn decimals(&self) -> &[Field] {
        &self.decimals
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Xml<'_>, Diagnostic> {
    let source = std::str::from_utf8(bytes).map_err(|e| {
        let valid = &bytes[..e.valid_up_to()];
        Diagnostic {
            code: "xml.encoding",
            message: e.to_string(),
            line: valid.split(|&b| b == b'\n').count(),
            column: valid
                .rsplit(|&b| b == b'\n')
                .next()
                .and_then(|line| std::str::from_utf8(line).ok())
                .map_or(1, |s| s.chars().count() + 1),
        }
    })?;
    Xml::parse(source).map_err(|e| Diagnostic {
        code: "xml.syntax",
        message: e.to_string(),
        line: e.pos().row as usize,
        column: e.pos().col as usize,
    })
}

fn error(node: Node<'_, '_>, code: &'static str, message: &str) -> Diagnostic {
    let pos = node.document().text_pos_at(node.range().start);
    Diagnostic {
        code,
        message: message.into(),
        line: pos.row as usize,
        column: pos.col as usize,
    }
}

fn single(parent: Node<'_, '_>, name: &str, errors: &mut Vec<Diagnostic>) -> Option<String> {
    let mut nodes = parent
        .children()
        .filter(|n| n.has_tag_name((parent.tag_name().namespace().unwrap_or_default(), name)));
    let Some(node) = nodes.next() else {
        errors.push(error(parent, "gaeb.missing", &format!("missing {name}")));
        return None;
    };
    for extra in nodes {
        errors.push(error(extra, "gaeb.duplicate", &format!("duplicate {name}")));
    }
    scalar(node)
}

fn scalar(node: Node<'_, '_>) -> Option<String> {
    if node.children().any(|child| child.is_element()) {
        return None;
    }
    Some(
        node.children()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect(),
    )
}

// GAEB entry schemas: tgGAEB, tgGAEBQD and tgGAEB_Cost. Restrict lookup
// to the actual header and family. Embedded markup cannot spoof a DP.
fn detect(root: Node<'_, '_>) -> Result<Profile, Vec<Diagnostic>> {
    let ns = root.tag_name().namespace();
    let candidates: Vec<_> = PROFILES
        .iter()
        .filter(|p| Some(p.namespace) == ns)
        .collect();
    if root.tag_name().name() != "GAEB" || candidates.is_empty() {
        return Err(vec![error(
            root,
            "gaeb.namespace",
            "unknown GAEB root or namespace",
        )]);
    }
    let mut errors = Vec::new();
    let mut headers = root
        .children()
        .filter(|n| n.has_tag_name((ns.unwrap_or_default(), "GAEBInfo")));
    if let Some(header) = headers.next() {
        if single(header, "Version", &mut errors).as_deref() != Some(candidates[0].version) {
            errors.push(error(
                header,
                "gaeb.version",
                "GAEBInfo/Version disagrees with namespace",
            ));
        }
        for extra in headers {
            errors.push(error(extra, "gaeb.duplicate", "duplicate GAEBInfo"));
        }
    } else {
        errors.push(error(root, "gaeb.missing", "missing GAEBInfo"));
    }
    let mut selected = None;
    for family in root.children().filter(|n| {
        n.is_element()
            && n.tag_name().namespace() == ns
            && PROFILES.iter().any(|p| p.family == n.tag_name().name())
    }) {
        let dp = single(family, "DP", &mut errors);
        let matched = candidates.iter().copied().find(|p| {
            p.family == family.tag_name().name() && Some(p.phase) == dp.as_deref().map(str::trim)
        });
        match matched {
            Some(p) if selected.is_none() || selected == Some(*p) => selected = Some(*p),
            _ => errors.push(error(
                family,
                "gaeb.phase",
                "inconsistent DP, family or namespace",
            )),
        }
    }
    if selected.is_none() && errors.is_empty() {
        errors.push(error(root, "gaeb.missing", "missing GAEB document family"));
    }
    selected.filter(|_| errors.is_empty()).ok_or(errors)
}

fn fields<'a>(root: Node<'a, 'a>, profile: Profile) -> impl Iterator<Item = Field> + 'a {
    root.descendants()
        .filter(move |n| n.is_element() && n.tag_name().namespace() == Some(profile.namespace))
        .filter_map(move |node| {
            let index = DECIMALS.binary_search(&node.tag_name().name()).ok()?;
            // GAEB Lib: tgDimension/Length vs tgBoQBkdn and tgECBkdn;
            // tgCostApproach/Value vs the string in tgUserValue.
            let parent = node.parent_element()?;
            let context = match DECIMALS[index] {
                "Length" => "Dimension",
                "Value" => "CostApproach",
                _ => "",
            };
            if !context.is_empty() && !parent.has_tag_name((profile.namespace, context)) {
                return None;
            }
            Some(Field {
                name: DECIMALS[index],
                offset: node.range().start,
                number: Decimal::parse(&scalar(node)?)?,
            })
        })
}

impl Document {
    /// Compute unit-price totals for ordinary Item elements in source order.
    /// This does not sum categories or include `MarkupItem` elements.
    ///
    /// # Errors
    /// Returns an error if the identity is ambiguous or an item lacks its ID.
    pub fn item_amounts(&self) -> Result<Vec<crate::ItemAmount>, Diagnostic> {
        let xml = parse(self.as_bytes())?;
        let root = xml.root_element();
        let profile = self
            .profile
            .ok_or_else(|| error(root, "gaeb.identity", "no unambiguous phase"))?;
        items(root, profile.namespace)
            .map(|node| {
                let id = node
                    .attribute("ID")
                    .ok_or_else(|| error(node, "gaeb.missing", "missing Item ID"))?;
                let facts = item_facts(node, profile.namespace);
                Ok(crate::ItemAmount {
                    id: id.to_owned(),
                    total: crate::pricing::item_total(&facts),
                })
            })
            .collect()
    }

    /// Apply registered business rules to the original document.
    ///
    /// # Errors
    /// Invalid or conflicting identities prevent selection of a rule set.
    pub fn check_rules(&self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let xml = parse(self.as_bytes())?;
        let root = xml.root_element();
        let profile = self
            .profile
            .ok_or_else(|| error(root, "gaeb.identity", "no unambiguous phase"))?;
        let mut errors = vec![];
        let ns = profile.namespace;
        for node in items(root, ns) {
            let item = item_facts(node, ns);
            for rule in crate::rules::violations(profile, &item) {
                errors.push(error(
                    node,
                    rule.code,
                    &format!("{} ({})", rule.message, rule.source),
                ));
            }
        }
        Ok(errors)
    }
}

fn items<'a>(root: Node<'a, 'a>, ns: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    root.descendants().filter(move |n| {
        n.has_tag_name((ns, "Item"))
            && n.parent_element()
                .is_some_and(|p| p.has_tag_name((ns, "Itemlist")))
    })
}

// GAEB Lib tgItem. Only direct children are price components of this item.
// SubDescr has its own fields which must not be added to the main price.
fn item_facts(node: Node<'_, '_>, ns: &str) -> crate::rules::ItemFacts {
    let mut facts = crate::rules::ItemFacts::default();
    for child in node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == Some(ns))
    {
        let number = || scalar(child).as_deref().and_then(Decimal::parse);
        match child.tag_name().name() {
            "Qty" => facts.quantity = number(),
            "QtyTBD" => facts.free_quantity = scalar(child).as_deref() == Some("Yes"),
            "QtySplit" => facts.split_count += 1,
            "NotOffered" => facts.status.not_offered = scalar(child).as_deref() == Some("Yes"),
            "NotAppl" => facts.status.cancelled = scalar(child).as_deref() == Some("Yes"),
            "DiscountPcnt" => {
                facts.discount = number();
                facts.invalid_discount = facts.discount.is_none();
            }
            "UP" => facts.unit_price = number(),
            "UPComp1" | "UPComp2" | "UPComp3" | "UPComp4" | "UPComp5" | "UPComp6" => {
                facts.components.extend(number());
            }
            _ => {}
        }
    }
    facts
}
mod award;
