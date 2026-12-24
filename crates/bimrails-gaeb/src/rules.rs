//! The rules of the `gaeb` annotations: what the XML schema of a version and
//! phase allows, and the conditions under which a rule holds.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::datatypes::{Format, check_digits, check_range};
use crate::xml::{Element, trim};
use crate::{Error, Version};

/// Where a value is read or written; conditions depend on it.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub(crate) version: Version,
    /// Code of the phase; empty when reading, where no rule applies.
    pub(crate) phase: &'a str,
    /// Name of the element the value belongs to.
    pub(crate) within: &'a str,
    /// Role of the element, from the annotation `role`.
    pub(crate) role: &'static str,
    /// Whether white space around a text is kept when reading.
    pub(crate) raw: bool,
    pub(crate) ids: &'a Ids,
}

impl<'a> Cx<'a> {
    /// The context of a whole document.
    pub(crate) fn new(version: Version, phase: &'a str, ids: &'a Ids) -> Self {
        Self {
            version,
            phase,
            within: "",
            role: "",
            raw: false,
            ids,
        }
    }

    /// The context of the fields of the element `within`.
    pub(crate) fn at<'b>(&self, within: &'b str) -> Cx<'b>
    where
        'a: 'b,
    {
        Cx { within, ..*self }
    }
}

/// The IDs of the document written so far, and the references to IDs.
#[derive(Default)]
pub(crate) struct Ids {
    used: RefCell<HashSet<String>>,
    referred: RefCell<Vec<String>>,
}

impl Ids {
    /// Adds an ID; each may be there once.
    fn define(&self, id: &str) -> Result<(), String> {
        if self.used.borrow_mut().insert(trim(id).to_owned()) {
            Ok(())
        } else {
            Err(format!("ID {id:?} is used twice"))
        }
    }

    fn refer(&self, id: &str) {
        self.referred.borrow_mut().push(trim(id).to_owned());
    }

    /// Checks that every reference in the document names an ID of it.
    pub(crate) fn check(&self, root: &Element) -> Result<(), Error> {
        let used = self.used.borrow();
        match self.referred.borrow().iter().find(|r| !used.contains(*r)) {
            Some(r) => {
                let path = path_to(root, r).unwrap_or_default();
                Err(Error::invalid(&path, format!("reference {r:?} to no ID")))
            }
            None => Ok(()),
        }
    }
}

/// The path to the first reference to `id`, with the numbers of elements that
/// are there several times.
fn path_to(element: &Element, id: &str) -> Option<String> {
    let children = &element.children;
    children.iter().enumerate().find_map(|(i, child)| {
        if child.name == "@IDRef" && trim(&child.text) == id {
            return Some(child.name.to_string());
        }
        let rest = path_to(child, id)?;
        let same = |others: &[Element]| others.iter().filter(|c| c.name == child.name).count();
        Some(match same(children) {
            1 => format!("{}/{rest}", child.name),
            _ => format!("{}[{}]/{rest}", child.name, same(&children[..=i])),
        })
    })
}

/// The alternatives of a condition; it holds if one of them does.
pub(crate) type Cond = &'static [Clause];

/// Tests that all have to hold; an empty list tests nothing.
pub(crate) struct Clause {
    /// Ranges of versions, both ends included.
    pub(crate) versions: &'static [(Version, Version)],
    pub(crate) phases: Names,
    pub(crate) within: Names,
    pub(crate) roles: Names,
    /// Child elements that are present.
    pub(crate) present: &'static [&'static str],
}

/// Names of which one has to match, and names of which none may match.
pub(crate) struct Names {
    pub(crate) any: &'static [&'static str],
    pub(crate) none: &'static [&'static str],
}

impl Names {
    pub(crate) const ANY: Self = Self {
        any: &[],
        none: &[],
    };

    fn hold(&self, name: &str) -> bool {
        (self.any.is_empty() || self.any.contains(&name)) && !self.none.contains(&name)
    }
}

impl Clause {
    pub(crate) const ALWAYS: Self = Self {
        versions: &[],
        phases: Names::ANY,
        within: Names::ANY,
        roles: Names::ANY,
        present: &[],
    };

    pub(crate) fn holds(&self, element: &Element, cx: &Cx<'_>) -> bool {
        let version = |(from, to): &(Version, Version)| (*from..=*to).contains(&cx.version);
        (self.versions.is_empty() || self.versions.iter().any(version))
            && self.phases.hold(cx.phase)
            && self.within.hold(cx.within)
            && self.roles.hold(cx.role)
            && (self.present.iter()).all(|name| element.elements().any(|c| c.name == *name))
    }
}

/// Whether the condition holds for `element`.
pub(crate) fn holds(cond: Cond, element: &Element, cx: &Cx<'_>) -> bool {
    cond.iter().any(|clause| clause.holds(element, cx))
}

/// Values with their conditions; the first that holds applies.
pub(crate) type Valued<T> = &'static [(Clause, T)];

/// The value that applies to `element`, if any.
pub(crate) fn value<T: Copy>(rule: Valued<T>, element: &Element, cx: &Cx<'_>) -> Option<T> {
    rule.iter()
        .find(|(clause, _)| clause.holds(element, cx))
        .map(|(_, value)| *value)
}

/// A value that the version or phase does not allow.
pub(crate) fn value_not_allowed(text: &str) -> String {
    format!("value {text:?} not allowed in this version or phase")
}

/// What the schema demands of a field, or of a variant of a choice.
pub(crate) struct Rules {
    /// Where the field exists.
    pub(crate) only: Cond,
    pub(crate) required: Cond,
    pub(crate) forbidden: Cond,
    pub(crate) min: Valued<usize>,
    pub(crate) max: Valued<usize>,
    pub(crate) max_len: Valued<usize>,
    pub(crate) format: Valued<Format>,
    pub(crate) digits: Valued<(usize, usize)>,
    pub(crate) range: Valued<(i64, Option<i64>)>,
    pub(crate) values: Valued<&'static [&'static str]>,
    pub(crate) links: &'static [Link],
}

/// How a field depends on other fields of its struct.
pub(crate) struct Link {
    pub(crate) kind: LinkKind,
    pub(crate) when: Cond,
    pub(crate) others: &'static [usize],
}

#[derive(PartialEq, Eq)]
pub(crate) enum LinkKind {
    /// One of the others is present too.
    Requires,
    /// This or one of the others is present.
    Either,
    /// None of the others is present too.
    Excludes,
}

impl Rules {
    pub(crate) const NONE: Self = Self {
        only: &[Clause::ALWAYS],
        required: &[],
        forbidden: &[],
        min: &[],
        max: &[],
        max_len: &[],
        format: &[],
        digits: &[],
        range: &[],
        values: &[],
        links: &[],
    };

    /// Whether the field may have a value at all.
    pub(crate) fn check_place(&self, element: &Element, cx: &Cx<'_>) -> Result<(), String> {
        if !holds(self.only, element, cx) {
            return Err("not available in this version or element".to_owned());
        }
        if holds(self.forbidden, element, cx) {
            return Err("not allowed in this version and phase".to_owned());
        }
        Ok(())
    }

    /// Checks how many values there are.
    pub(crate) fn check_count(
        &self,
        count: usize,
        element: &Element,
        cx: &Cx<'_>,
    ) -> Result<(), String> {
        if count > 0 {
            self.check_place(element, cx)?;
        }
        if count == 0 && holds(self.required, element, cx) {
            return Err("missing".to_owned());
        }
        if let Some(min) = value(self.min, element, cx).filter(|min| count < *min) {
            return Err(format!("{count} present, at least {min} needed"));
        }
        if let Some(max) = value(self.max, element, cx).filter(|max| count > *max) {
            return Err(format!("{count} present, at most {max} allowed"));
        }
        Ok(())
    }

    /// Checks the links of the field `own` to others of its struct; all are
    /// given by their number. What other fields a field needs does not matter
    /// where it is not allowed itself.
    pub(crate) fn check_links(
        &self,
        own: usize,
        present: impl Fn(usize) -> bool,
        name: impl Fn(usize) -> String,
        element: &Element,
        cx: &Cx<'_>,
    ) -> Result<(), String> {
        if present(own) && self.check_place(element, cx).is_err() {
            return Ok(());
        }
        for link in self.links.iter().filter(|l| holds(l.when, element, cx)) {
            let names = || {
                let names = link.others.iter().map(|other| name(*other));
                names.collect::<Vec<_>>().join(" or ")
            };
            let other = link.others.iter().any(|other| present(*other));
            match (&link.kind, present(own), other) {
                (LinkKind::Requires, true, false) => return Err(format!("requires {}", names())),
                (LinkKind::Either, false, false) => return Err(format!("missing, or {}", names())),
                (LinkKind::Excludes, true, true) => {
                    return Err(format!("not together with {}", names()));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Whether a text is one of the `values`, if there are any. Like all texts
    /// it keeps the white space around it.
    pub(crate) fn lists(&self, text: &str, element: &Element, cx: &Cx<'_>) -> bool {
        value(self.values, element, cx).is_none_or(|values| values.contains(&text))
    }

    /// Checks the text of a value and notes IDs and references to them.
    pub(crate) fn check_text(&self, written: &Element, cx: &Cx<'_>) -> Result<(), String> {
        let text = &written.text;
        let format = value(self.format, written, cx);
        if let Some(max) = value(self.max_len, written, cx) {
            // White space around a part of a reference number does not count.
            let counted = match format {
                Some(Format::RnoPart) => trim(text),
                _ => text,
            };
            let count = counted.chars().count();
            if count > max {
                return Err(format!("{count} characters, at most {max} allowed"));
            }
        }
        if let Some(format) = format {
            format.check(text)?;
            match format {
                Format::Id => cx.ids.define(text)?,
                Format::Idref => cx.ids.refer(text),
                _ => {}
            }
        }
        if !self.lists(text, written, cx) {
            return Err(value_not_allowed(text));
        }
        if let Some(digits) = value(self.digits, written, cx) {
            check_digits(text, digits)?;
        }
        if let Some(range) = value(self.range, written, cx) {
            check_range(text, range)?;
        }
        Ok(())
    }
}
