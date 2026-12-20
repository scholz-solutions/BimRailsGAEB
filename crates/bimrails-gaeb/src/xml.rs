//! Checks used by the generated version models, and the XML writer.
//!
//! Reading and writing XML is done by serde and quick-xml on the models that
//! `bimrails-gaeb-codegen` generates from the annotations of the model.

use std::cell::RefCell;
use std::collections::HashSet;

use serde::Serialize;

use crate::{Error, Version};

/// Version and phase code of the document being written, and the IDs
/// written so far.
pub(crate) struct Ctx {
    pub(crate) version: Version,
    pub(crate) phase: &'static str,
    pub(crate) ids: RefCell<HashSet<String>>,
}

/// Writes the root element `GAEB`; empty elements get an end tag.
pub(crate) fn serialize<T: Serialize>(root: &T) -> Result<String, Error> {
    let mut out = String::new();
    let mut serializer = quick_xml::se::Serializer::with_root(&mut out, Some("GAEB"))?;
    serializer.expand_empty_elements(true);
    root.serialize(serializer)?;
    Ok(out)
}

/// Checks the rules of a field present `count` times: whether it exists in
/// the version, whether it is forbidden or required, and its minimum and
/// maximum count.
pub(crate) fn check_rules(
    count: usize,
    available: bool,
    forbidden: bool,
    required: bool,
    min: Option<usize>,
    max: Option<usize>,
) -> Result<(), String> {
    if count > 0 && !available {
        Err("not available in this version".to_owned())
    } else if count > 0 && forbidden {
        Err("not allowed in this version and phase".to_owned())
    } else if count == 0 && required {
        Err("missing".to_owned())
    } else if let Some(min) = min.filter(|m| count < *m) {
        Err(format!("{count} present, at least {min} needed"))
    } else if let Some(max) = max.filter(|m| count > *m) {
        Err(format!("{count} present, at most {max} allowed"))
    } else {
        Ok(())
    }
}

// Value checks, one per XSD base type.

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
pub(crate) fn check_integer(text: &str) -> Result<(), String> {
    let value = collapse(text);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if all_digits(digits) {
        Ok(())
    } else {
        Err(format!("{text:?} is not an integer"))
    }
}

/// Integer within `range`, both ends included.
pub(crate) fn check_range(text: &str, range: Option<(i64, i64)>) -> Result<(), String> {
    check_integer(text)?;
    match (range, collapse(text).parse::<i64>()) {
        (Some((min, max)), Ok(n)) if (min..=max).contains(&n) => Ok(()),
        (Some((min, max)), _) => Err(format!("{text:?} is not within {min}..{max}")),
        (None, _) => Ok(()),
    }
}

/// `xs:decimal` with at most `digits` total and fraction digits.
pub(crate) fn check_digits(text: &str, digits: Option<(i64, i64)>) -> Result<(), String> {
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
    if i64::try_from(fraction.len()).unwrap_or(i64::MAX) > fraction_max {
        Err(format!(
            "{text:?} has more than {fraction_max} fraction digits"
        ))
    } else if i64::try_from(total).unwrap_or(i64::MAX) > total_max {
        Err(format!("{text:?} has more than {total_max} digits"))
    } else {
        Ok(())
    }
}

/// `xs:decimal`.
pub(crate) fn check_decimal(text: &str) -> Result<(), String> {
    check_digits(text, None)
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
pub(crate) fn check_date(text: &str) -> Result<(), String> {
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
pub(crate) fn check_time(text: &str) -> Result<(), String> {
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

/// `xs:ID`: a name without colon, unique within the document.
pub(crate) fn check_id(text: &str, cx: &Ctx) -> Result<(), String> {
    let value = collapse(text);
    let mut chars = value.chars();
    if !(chars.next().is_some_and(is_name_start) && chars.all(is_name_char)) {
        Err(format!("{text:?} is not an XML name"))
    } else if !cx.ids.borrow_mut().insert(value.to_owned()) {
        Err(format!("ID {text:?} is used twice"))
    } else {
        Ok(())
    }
}

/// Part of a reference number: 1 to 14 letters, digits or underscores.
pub(crate) fn check_rno_part(text: &str) -> Result<(), String> {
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
