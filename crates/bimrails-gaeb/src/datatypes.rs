//! The datatypes of the XML schemas: whether a text is a value of a type.
//!
//! White space around numbers, dates and names does not count, as XML Schema
//! defines it.

use crate::xml::trim;

/// The formats of the annotation `format`, one per XSD base type or pattern.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// `xs:date`, e.g. `2026-12-20`.
    Date,
    /// `xs:time`, e.g. `14:00:00` or `14:00:00.5+01:00`.
    Time,
    /// `xs:gYearMonth`, e.g. `2026-12`.
    YearMonth,
    /// `xs:integer`.
    Integer,
    /// `xs:decimal`.
    Decimal,
    /// `xs:float`, e.g. `1.5E3`, `INF` or `NaN`.
    Float,
    /// `xs:float` above 0.
    PositiveFloat,
    /// `xs:ID`: a name that is unique within the document.
    Id,
    /// `xs:IDREF`: the ID of another element of the document.
    Idref,
    /// Part of a reference number.
    RnoPart,
    /// Only digits, possibly none.
    Numeric,
    /// Only letters and digits, possibly none.
    Alphanumeric,
    /// Two capital letters, two digits and 1 to 30 capital letters or digits.
    Iban,
    /// Row of a quantity takeoff. The schema replaces tabs and line breaks by
    /// spaces first (`normalizedString`).
    TakeoffRow,
}

impl Format {
    /// Checks the text alone; whether an ID is unique and a reference has a
    /// target is known to [`crate::rules::Ids`].
    pub(crate) fn check(self, text: &str) -> Result<(), String> {
        let value = trim(text);
        let (valid, problem) = match self {
            Self::Date => (is_date(value), "is not a date"),
            Self::Time => (is_time(value), "is not a time"),
            Self::YearMonth => (is_year_month(value), "is not a year and month"),
            Self::Integer => (is_integer(value), "is not an integer"),
            Self::Decimal => (decimal(value).is_some(), "is not a decimal number"),
            Self::PositiveFloat if is_float(value) => (
                value.parse::<f32>().is_ok_and(|n| n > 0.0),
                "is not above 0",
            ),
            Self::Float | Self::PositiveFloat => {
                (is_float(value), "is not a floating point number")
            }
            Self::Id | Self::Idref => (is_name(value), "is not an XML name"),
            Self::RnoPart => (
                (1..=14).contains(&value.len())
                    && value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "is not 1 to 14 letters, digits or underscores",
            ),
            Self::Numeric => (
                text.bytes().all(|b| b.is_ascii_digit()),
                "has other characters than digits",
            ),
            Self::Alphanumeric => (
                text.bytes().all(|b| b.is_ascii_alphanumeric()),
                "has other characters than letters or digits",
            ),
            Self::Iban => (is_iban(text), "is not an IBAN"),
            Self::TakeoffRow => (
                text.chars().count() == 80
                    && (text.chars().take(11)).all(|c| matches!(c, ' ' | '\t' | '\n' | '\r')),
                "is not 80 characters starting with 11 spaces",
            ),
        };
        if valid {
            Ok(())
        } else {
            Err(format!("{text:?} {problem}"))
        }
    }
}

/// `xs:decimal` with at most this many total and fraction digits. Leading and
/// trailing zeros do not count.
pub(crate) fn check_digits(
    text: &str,
    (total_max, fraction_max): (usize, usize),
) -> Result<(), String> {
    let Some((whole, fraction)) = decimal(trim(text)) else {
        return Format::Decimal.check(text);
    };
    let fraction = fraction.trim_end_matches('0').len();
    let total = whole.trim_start_matches('0').len() + fraction;
    if fraction > fraction_max {
        Err(format!(
            "{text:?} has more than {fraction_max} fraction digits"
        ))
    } else if total > total_max {
        Err(format!("{text:?} has more than {total_max} digits"))
    } else {
        Ok(())
    }
}

/// Integer within a range, both ends included; `None` is no upper end.
pub(crate) fn check_range(text: &str, (min, max): (i64, Option<i64>)) -> Result<(), String> {
    Format::Integer.check(text)?;
    let value = trim(text);
    // Integers beyond `i64` are below any lower end when negative, and above
    // any upper end else.
    let n = value.parse::<i64>().unwrap_or(if value.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    });
    match max {
        None if n < min => Err(format!("{text:?} is less than {min}")),
        Some(max) if n < min || n > max => Err(format!("{text:?} is not within {min}..{max}")),
        _ => Ok(()),
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn unsigned(text: &str) -> &str {
    text.strip_prefix(['+', '-']).unwrap_or(text)
}

fn is_integer(text: &str) -> bool {
    all_digits(unsigned(text))
}

/// The digits of a decimal number before and after the point; one of both may
/// be empty.
fn decimal(text: &str) -> Option<(&str, &str)> {
    let text = unsigned(text);
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let valid = (whole.is_empty() || all_digits(whole))
        && (fraction.is_empty() || all_digits(fraction))
        && !(whole.is_empty() && fraction.is_empty());
    valid.then_some((whole, fraction))
}

fn is_float(text: &str) -> bool {
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    matches!(text, "INF" | "-INF" | "NaN") || (decimal(mantissa).is_some() && is_integer(exponent))
}

fn is_iban(text: &str) -> bool {
    let b = text.as_bytes();
    (5..=34).contains(&b.len())
        && b[..2].iter().all(u8::is_ascii_uppercase)
        && b[2..4].iter().all(u8::is_ascii_digit)
        && (b[4..].iter()).all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// The text without the optional time zone at its end; none if the zone is
/// invalid.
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

/// The parts of a date without time zone: a year of at least four digits, and
/// two digits for each of the others. There is no year 0000, and longer years
/// have no leading zero.
fn date_parts<const N: usize>(text: &str) -> Option<[&str; N]> {
    let text = strip_zone(text)?;
    let parts = text.strip_prefix('-').unwrap_or(text).split('-');
    let parts: [&str; N] = parts.collect::<Vec<_>>().try_into().ok()?;
    let (year, others) = parts.split_first()?;
    let valid = year.len() >= 4
        && all_digits(year)
        && year.bytes().any(|b| b != b'0')
        && !(year.len() > 4 && year.starts_with('0'))
        && others.iter().all(|p| p.len() == 2 && all_digits(p));
    valid.then_some(parts)
}

fn is_year_month(text: &str) -> bool {
    date_parts(text).is_some_and(|[_, month]| ("01"..="12").contains(&month))
}

fn is_date(text: &str) -> bool {
    let Some([year, month, day]) = date_parts(text) else {
        return false;
    };
    let Ok(year) = year.parse::<u64>() else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => "31",
        "04" | "06" | "09" | "11" => "30",
        "02" if leap => "29",
        "02" => "28",
        _ => return false,
    };
    ("01"..=last).contains(&day)
}

fn is_time(text: &str) -> bool {
    let Some(text) = strip_zone(text) else {
        return false;
    };
    let (main, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let parts: Vec<&str> = main.split(':').collect();
    let [h, m, s] = parts[..] else {
        return false;
    };
    let midnight = main == "24:00:00" && fraction.bytes().all(|b| b == b'0');
    [h, m, s].iter().all(|p| p.len() == 2 && all_digits(p))
        && all_digits(fraction)
        && ((h < "24" && m < "60" && s < "60") || midnight)
}

/// An XML name without colon (`xs:NCName`).
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(is_name_start) && chars.all(is_name_char)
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
