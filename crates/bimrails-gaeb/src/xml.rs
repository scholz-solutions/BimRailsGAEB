//! Checks used by the generated version models, and the XML writer.
//!
//! Reading and writing XML is done by serde and quick-xml on the models that
//! `bimrails-gaeb-codegen` generates from the annotations of the model.

use std::cell::RefCell;
use std::collections::HashSet;

use serde::Serialize;

use crate::{Error, Version};

/// Version and phase code of the document being written, and the IDs and
/// references to IDs written so far.
pub(crate) struct Ctx {
    pub(crate) version: Version,
    pub(crate) phase: &'static str,
    pub(crate) ids: RefCell<HashSet<String>>,
    pub(crate) refs: RefCell<Vec<String>>,
}

/// Checks that every reference names an ID of the document.
pub(crate) fn check_refs(cx: &Ctx) -> Result<(), Error> {
    let ids = cx.ids.borrow();
    match cx.refs.borrow().iter().find(|r| !ids.contains(*r)) {
        Some(r) => Err(Error::invalid("", format!("reference {r:?} to no ID"))),
        None => Ok(()),
    }
}

/// Writes the root element `GAEB`; empty elements get an end tag.
pub(crate) fn serialize<T: Serialize>(root: &T) -> Result<String, Error> {
    let mut out = String::new();
    let mut serializer = quick_xml::se::Serializer::with_root(&mut out, Some("GAEB"))?;
    serializer.expand_empty_elements(true);
    root.serialize(serializer)?;
    Ok(out)
}

/// A field or variant that does not exist in the version.
pub(crate) const NOT_AVAILABLE: &str = "not available in this version";
/// A field or variant that the phase does not allow.
pub(crate) const NOT_ALLOWED: &str = "not allowed in this version and phase";

/// A value that the version or phase does not allow.
pub(crate) fn value_not_allowed(text: &str) -> String {
    format!("value {text:?} not allowed in this version or phase")
}

/// The rules of a field in the version and phase written.
pub(crate) struct Rules {
    pub(crate) available: bool,
    pub(crate) forbidden: bool,
    pub(crate) required: bool,
    pub(crate) min: Option<usize>,
    pub(crate) max: Option<usize>,
}

impl Rules {
    /// Checks the rules for a field present `count` times.
    pub(crate) fn check(&self, count: usize) -> Result<(), String> {
        if count > 0 && !self.available {
            Err(NOT_AVAILABLE.to_owned())
        } else if count > 0 && self.forbidden {
            Err(NOT_ALLOWED.to_owned())
        } else if count == 0 && self.required {
            Err("missing".to_owned())
        } else if let Some(min) = self.min.filter(|m| count < *m) {
            Err(format!("{count} present, at least {min} needed"))
        } else if let Some(max) = self.max.filter(|m| count > *m) {
            Err(format!("{count} present, at most {max} allowed"))
        } else {
            Ok(())
        }
    }
}

/// The formats of the annotation `format`, one per XSD base type or pattern.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    Date,
    Time,
    Integer,
    Decimal,
    Float,
    YearMonth,
    Id,
    /// An ID of the document.
    Idref,
    RnoPart,
    Numeric,
    Alphanumeric,
    Iban,
    TakeoffRow,
}

impl Format {
    pub(crate) fn check(self, text: &str, cx: &Ctx) -> Result<(), String> {
        match self {
            Self::Date => check_date(text),
            Self::Time => check_time(text),
            Self::Integer => check_integer(text),
            Self::Decimal => check_digits(text, None),
            Self::Float => check_float(text),
            Self::YearMonth => check_year_month(text),
            Self::Id => check_id(text, cx),
            Self::Idref => check_idref(text, cx),
            Self::RnoPart => check_rno_part(text),
            Self::Numeric => check_pattern(text, "digits", |c| c.is_ascii_digit()),
            Self::Alphanumeric => {
                check_pattern(text, "letters or digits", |c| c.is_ascii_alphanumeric())
            }
            Self::Iban => check_iban(text),
            Self::TakeoffRow => check_takeoff_row(text),
        }
    }
}

/// One of the allowed values, if restricted.
pub(crate) fn check_values(text: &str, values: Option<&[&str]>) -> Result<(), String> {
    match values {
        Some(values) if !values.contains(&collapse(text)) => Err(value_not_allowed(text)),
        _ => Ok(()),
    }
}

/// Only characters matching `allowed`, possibly none.
fn check_pattern(text: &str, what: &str, allowed: impl Fn(char) -> bool) -> Result<(), String> {
    if collapse(text).chars().all(allowed) {
        Ok(())
    } else {
        Err(format!("{text:?} has other characters than {what}"))
    }
}

/// IBAN: two capital letters, two digits and 1 to 30 capital letters or
/// digits.
fn check_iban(text: &str) -> Result<(), String> {
    let b = collapse(text).as_bytes();
    let valid = (5..=34).contains(&b.len())
        && b[..2].iter().all(u8::is_ascii_uppercase)
        && b[2..4].iter().all(u8::is_ascii_digit)
        && b[4..]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if valid {
        Ok(())
    } else {
        Err(format!("{text:?} is not an IBAN"))
    }
}

/// Row of a quantity takeoff: 80 characters, the first 11 spaces. The
/// schema replaces tabs and line breaks by spaces first (`normalizedString`).
fn check_takeoff_row(text: &str) -> Result<(), String> {
    let chars: Vec<char> = text
        .chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect();
    if chars.len() == 80 && chars[..11].iter().all(|c| *c == ' ') {
        Ok(())
    } else {
        Err(format!(
            "{text:?} is not 80 characters starting with 11 spaces"
        ))
    }
}

/// `xs:float`, e.g. `1.5E3`, `INF` or `NaN`.
fn check_float(text: &str) -> Result<(), String> {
    let value = collapse(text);
    if matches!(value, "INF" | "-INF" | "NaN") {
        return Ok(());
    }
    let (mantissa, exponent) = value.split_once(['e', 'E']).unwrap_or((value, "0"));
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    if check_digits(mantissa, None).is_ok() && all_digits(exponent) {
        Ok(())
    } else {
        Err(format!("{text:?} is not a floating point number"))
    }
}

/// `xs:gYearMonth`, e.g. `2026-12`.
fn check_year_month(text: &str) -> Result<(), String> {
    let error = || format!("{text:?} is not a year and month");
    let rest = strip_zone(collapse(text)).ok_or_else(error)?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let (y, m) = rest.split_once('-').ok_or_else(error)?;
    let valid = y.len() >= 4
        && all_digits(y)
        && y.bytes().any(|b| b != b'0')
        && !(y.len() > 4 && y.starts_with('0'))
        && m.len() == 2
        && all_digits(m)
        && ("01"..="12").contains(&m);
    if valid { Ok(()) } else { Err(error()) }
}

pub(crate) fn check_max_len(text: &str, max: Option<usize>) -> Result<(), String> {
    match max {
        Some(max) if text.chars().count() > max => Err(format!(
            "{} characters, at most {max} allowed",
            text.chars().count()
        )),
        _ => Ok(()),
    }
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// The value without the leading and trailing white space that the XSD
/// ignores for all types but strings (`whiteSpace` `collapse`).
fn collapse(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r'])
}

/// `xs:integer`.
fn check_integer(text: &str) -> Result<(), String> {
    let value = collapse(text);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if all_digits(digits) {
        Ok(())
    } else {
        Err(format!("{text:?} is not an integer"))
    }
}

/// Integer within `range`, both ends included; `None` is no upper end.
pub(crate) fn check_range(text: &str, range: Option<(i64, Option<i64>)>) -> Result<(), String> {
    check_integer(text)?;
    let value = collapse(text);
    // Integers beyond `i64` are below any lower end when negative, and above
    // any upper end else.
    let n = value.parse::<i64>().unwrap_or(if value.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    });
    match range {
        None => Ok(()),
        Some((min, None)) if n >= min => Ok(()),
        Some((min, None)) => Err(format!("{text:?} is less than {min}")),
        Some((min, Some(max))) if (min..=max).contains(&n) => Ok(()),
        Some((min, Some(max))) => Err(format!("{text:?} is not within {min}..{max}")),
    }
}

/// `xs:decimal` with at most `digits` total and fraction digits.
pub(crate) fn check_digits(text: &str, digits: Option<(usize, usize)>) -> Result<(), String> {
    let value = collapse(text);
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let valid = (whole.is_empty() || all_digits(whole))
        && (fraction.is_empty() || all_digits(fraction))
        && !(whole.is_empty() && fraction.is_empty());
    if !valid {
        return Err(format!("{text:?} is not a decimal number"));
    }
    let Some((total_max, fraction_max)) = digits else {
        return Ok(());
    };
    // The digit facets apply to the value: leading and trailing zeros do not count.
    let whole = whole.trim_start_matches('0');
    let fraction = fraction.trim_end_matches('0');
    let total = whole.len() + fraction.len();
    if fraction.len() > fraction_max {
        Err(format!(
            "{text:?} has more than {fraction_max} fraction digits"
        ))
    } else if total > total_max {
        Err(format!("{text:?} has more than {total_max} digits"))
    } else {
        Ok(())
    }
}

/// Optional time zone at the end of a date or time.
fn strip_zone(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_suffix('Z') {
        return Some(rest);
    }
    // A split inside a character cannot be a time zone.
    if text.len() > 6 {
        let (rest, zone) = text.split_at_checked(text.len() - 6)?;
        let b = zone.as_bytes();
        if (b[0] == b'+' || b[0] == b'-') && b[3] == b':' {
            // At most 14 hours: -14:00 to +14:00.
            let (h, m) = (&zone[1..3], &zone[4..6]);
            let valid =
                all_digits(h) && all_digits(m) && (h < "14" && m <= "59" || zone[1..] == *"14:00");
            return valid.then_some(rest);
        }
    }
    Some(text)
}

/// `xs:date`, e.g. `2026-12-20`.
fn check_date(text: &str) -> Result<(), String> {
    let error = || format!("{text:?} is not a date");
    let rest = strip_zone(collapse(text)).ok_or_else(error)?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let mut parts = rest.splitn(3, '-');
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(error());
    };
    if y.len() < 4 || m.len() != 2 || d.len() != 2 || ![y, m, d].into_iter().all(all_digits) {
        return Err(error());
    }
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<u64>(), m.parse::<u32>(), d.parse::<u32>())
    else {
        return Err(error());
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(error()),
    };
    // There is no year 0000, and longer years have no leading zero.
    if (1..=days).contains(&day) && year != 0 && !(y.len() > 4 && y.starts_with('0')) {
        Ok(())
    } else {
        Err(error())
    }
}

/// `xs:time`, e.g. `14:00:00` or `14:00:00.5+01:00`.
fn check_time(text: &str) -> Result<(), String> {
    let error = || format!("{text:?} is not a time");
    let rest = strip_zone(collapse(text)).ok_or_else(error)?;
    let (main, fraction) = rest.split_once('.').unwrap_or((rest, "0"));
    let parts: Vec<&str> = main.split(':').collect();
    let [h, m, s] = parts.as_slice() else {
        return Err(error());
    };
    if [h, m, s].iter().any(|p| p.len() != 2 || !all_digits(p)) || !all_digits(fraction) {
        return Err(error());
    }
    let midnight = *h == "24" && *m == "00" && *s == "00" && fraction.bytes().all(|b| b == b'0');
    if (*h < "24" && *m < "60" && *s < "60") || midnight {
        Ok(())
    } else {
        Err(error())
    }
}

/// First character of an XML name without colon (`[\i-[:]]`): XML 1.0
/// 5th edition, without the characters above U+FFFF, which not every
/// validator accepts.
fn is_name_start(c: char) -> bool {
    matches!(c,
        'A'..='Z' | '_' | 'a'..='z' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}'
        | '\u{f8}'..='\u{2ff}' | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}'
        | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}'
        | '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}')
}

/// Further character of an XML name without colon (`[\c-[:]]`).
fn is_name_char(c: char) -> bool {
    is_name_start(c)
        || matches!(c,
            '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

/// An XML name without colon (`xs:NCName`), without white space around.
fn name(text: &str) -> Result<&str, String> {
    let value = collapse(text);
    let mut chars = value.chars();
    if chars.next().is_some_and(is_name_start) && chars.all(is_name_char) {
        Ok(value)
    } else {
        Err(format!("{text:?} is not an XML name"))
    }
}

/// `xs:ID`: a name without colon, unique within the document.
fn check_id(text: &str, cx: &Ctx) -> Result<(), String> {
    if cx.ids.borrow_mut().insert(name(text)?.to_owned()) {
        Ok(())
    } else {
        Err(format!("ID {text:?} is used twice"))
    }
}

/// `xs:IDREF`: a name without colon that has to name an ID of the document;
/// checked by [`check_refs`] when the document is written.
fn check_idref(text: &str, cx: &Ctx) -> Result<(), String> {
    cx.refs.borrow_mut().push(name(text)?.to_owned());
    Ok(())
}

/// Part of a reference number: 1 to 14 letters, digits or underscores.
fn check_rno_part(text: &str) -> Result<(), String> {
    let value = collapse(text);
    let valid = (1..=14).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{text:?} is not 1 to 14 letters, digits or underscores"
        ))
    }
}
