use super::{Edit, Node, Plan, scalar};

fn source<'a>(node: Node<'_, 'a>) -> &'a str {
    &node.document().input_text()[node.range()]
}

fn prefix<'a>(node: Node<'_, 'a>) -> &'a str {
    let name = source(node)
        .trim_start_matches('<')
        .split([' ', '\n', '\r', '\t', '/', '>'])
        .next()
        .unwrap_or_default();
    name.strip_suffix(node.tag_name().name())
        .unwrap_or_default()
}

// 3.1 Order tgPriceModification permits an empty Multiplicator.
// From 3.2 the optional block must carry a numeric modification.
pub(super) fn empty_modifier(node: Node<'_, '_>) -> bool {
    let Some(factor) = node.first_element_child() else {
        return false;
    };
    let ns = node.tag_name().namespace().unwrap_or_default();
    factor.has_tag_name((ns, "Multiplicator"))
        && !source(node).contains("xmlns")
        && node.attributes().len() == 0
        && factor.attributes().len() == 0
        && node.children().all(|n| n == factor || blank(n))
        && factor.children().all(blank)
}

fn blank(node: Node<'_, '_>) -> bool {
    node.is_text() && node.text().is_some_and(|s| s.trim().is_empty())
}

impl Plan<'_> {
    // 3.1 tgDescription requires a text choice. AllTxt selects
    // tgCompleteText, whose DetailTxt accepts empty tgBoQText.
    pub(super) fn empty_description(&mut self, node: Node<'_, '_>) -> bool {
        let ns = node.tag_name().namespace().unwrap_or_default();
        if self.target.profile.version != "3.1"
            || node.tag_name().name() != "Description"
            || !node
                .children()
                .all(|n| n.is_comment() || n.is_pi() || blank(n))
            || node
                .ancestors()
                .find(|n| n.has_tag_name((ns, "BoQ")))
                .and_then(|n| n.children().find(|n| n.has_tag_name((ns, "BoQInfo"))))
                .and_then(|n| n.children().find(|n| n.has_tag_name((ns, "OutlCompl"))))
                .and_then(scalar)
                .as_deref()
                != Some("AllTxt")
        {
            return false;
        }
        let p = prefix(node);
        let mut contents = format!("<{p}CompleteText><{p}DetailTxt/></{p}CompleteText>");
        let range = node.range();
        let replacement = if source(node).ends_with("/>") {
            contents = format!(">{contents}</{p}Description>");
            range.end - 2..range.end
        } else if let Some(i) = source(node).rfind("</") {
            let at = range.start + i;
            at..at
        } else {
            return false;
        };
        self.fragments.push((replacement, contents));
        true
    }

    // 3.1 tgMastAgrInfo/MastAgrLbl is a scalar of at most 60 characters.
    // From 3.2 tgMLText permits a plain span but no direct text.
    pub(super) fn agreement_label(&mut self, node: Node<'_, '_>, version: &str) {
        let Some(first) = node.first_child() else {
            return;
        };
        let p = prefix(node);
        if version == "3.1"
            && node.first_element_child().is_none()
            && let Some(i) = source(node).rfind("</")
        {
            let start = first.range().start;
            let end = node.range().start + i;
            self.fragments.push((start..start, format!("<{p}span>")));
            self.fragments.push((end..end, format!("</{p}span>")));
        } else if self.target.profile.version == "3.1"
            && let Some(span) = node.first_element_child()
        {
            let ns = node.tag_name().namespace().unwrap_or_default();
            let open = format!("<{p}span>");
            let close = format!("</{p}span>");
            if node.children().count() == 1
                && span.has_tag_name((ns, "span"))
                && source(span).starts_with(&open)
                && source(span).ends_with(&close)
                && scalar(span).is_some_and(|s| s.chars().count() <= 60)
            {
                let r = span.range();
                self.edits.push(Edit {
                    range: r.start..r.start + open.len(),
                    value: "",
                });
                self.edits.push(Edit {
                    range: r.end - close.len()..r.end,
                    value: "",
                });
            } else {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.required",
                    "MastAgrLbl requires plain text of at most 60 characters".into(),
                ));
            }
        }
    }
}
