//! How a text has to look, by the simple types of the GAEB schemas.

/// The form of a text, from the annotation `format`.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    /// Up to this number of characters.
    Text(usize),
    /// A number with up to this many digits, of which so many are decimals.
    Decimal(usize, usize),
    /// Any number.
    Number,
    /// Any number, also with an exponent such as `1.5E3`.
    Float,
    /// A `Float` above zero.
    Factor,
    /// Any integer.
    Integer,
    /// An integer above zero.
    Positive,
    /// An integer from the first to the second number.
    Range(i64, i64),
    /// A date such as `2026-12-31`.
    Date,
    /// A month such as `2026-12`.
    Month,
    /// A time such as `09:30:00`.
    Time,
    /// Identifier of a part of the document, which others can refer to.
    Id,
    /// The identifier of another part of the document.
    Reference,
    /// Part of an ordinal number with up to this many characters.
    Part(usize),
    /// Up to this many digits.
    Digits(usize),
    /// Numbers with dots between them, up to this many characters.
    Ordinal(usize),
    /// Up to 34 letters and digits, as the older versions define an IBAN.
    Account,
    /// An IBAN without spaces.
    Iban,
    /// A row of a quantity takeoff.
    Takeoff,
}

/// Why a text does not have the form, for a person.
pub(crate) enum Fault {
    /// It is longer than this, e.g. `more than 8 digits`.
    TooLong(String),
    /// What it should have been, e.g. `a date such as 2026-12-31`.
    Malformed(String),
}

impl Format {
    pub(crate) fn check(self, text: &str) -> Result<(), Fault> {
        // The schemas ignore white space around numbers, dates and identifiers, but not
        // around texts.
        let trimmed = text.trim_ascii();
        let is_right = match self {
            Self::Text(most) => return length(text, most),
            Self::Part(most) => {
                length(trimmed, most)?;
                let is_allowed = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
                !trimmed.is_empty() && trimmed.bytes().all(is_allowed)
            }
            Self::Digits(most) => {
                length(text, most)?;
                text.bytes().all(|c| c.is_ascii_digit())
            }
            Self::Decimal(digits, decimals) => match parts(trimmed) {
                Some((whole, fraction)) => {
                    let (whole, fraction) = (whole.len(), fraction.len());
                    if fraction <= decimals && whole + fraction <= digits {
                        return Ok(());
                    }
                    let whole = digits - decimals;
                    return Err(Fault::TooLong(match decimals {
                        0 => format!("more than {whole} digits"),
                        _ => format!("more than {whole} digits or {decimals} decimals"),
                    }));
                }
                None => false,
            },
            Self::Number => parts(trimmed).is_some(),
            Self::Float => {
                let mut halves = trimmed.splitn(2, ['e', 'E']);
                let is_number = halves.next().is_some_and(|it| parts(it).is_some());
                is_number && halves.next().is_none_or(|it| integer(it).is_some())
                    || matches!(trimmed, "INF" | "-INF" | "NaN")
            }
            Self::Factor => {
                Self::Float.check(text).is_ok() && trimmed.parse().is_ok_and(|it: f32| it > 0.0)
            }
            Self::Integer => integer(trimmed).is_some(),
            Self::Positive => integer(trimmed).is_some_and(|number| number > 0),
            Self::Range(from, to) => {
                integer(trimmed).is_some_and(|number| (from..=to).contains(&number))
            }
            Self::Date => date(without_zone(trimmed)).is_some(),
            Self::Month => month(without_zone(trimmed)).is_some(),
            Self::Time => time(without_zone(trimmed)).is_some(),
            Self::Id | Self::Reference => is_name(trimmed),
            Self::Ordinal(most) => {
                length(text, most)?;
                let is_number = |it: &str| !it.is_empty() && it.bytes().all(|c| c.is_ascii_digit());
                text.split('.').all(is_number)
            }
            Self::Account => {
                length(text, 34)?;
                text.bytes().all(|c| c.is_ascii_alphanumeric())
            }
            Self::Iban => {
                let is_allowed = |(i, c): (usize, u8)| match i {
                    0 | 1 => c.is_ascii_uppercase(),
                    2 | 3 => c.is_ascii_digit(),
                    _ => c.is_ascii_uppercase() || c.is_ascii_digit(),
                };
                (5..=34).contains(&text.len()) && text.bytes().enumerate().all(is_allowed)
            }
            Self::Takeoff => {
                let blank = text.strip_prefix("           ");
                blank.is_some_and(|rest| rest.chars().count() == 69 && !rest.contains(['\r', '\n']))
            }
        };
        is_right
            .then_some(())
            .ok_or_else(|| Fault::Malformed(self.name()))
    }

    /// What the text should have been.
    fn name(self) -> String {
        let name = match self {
            Self::Range(from, to) => return format!("an integer from {from} to {to}"),
            Self::Text(_) => "a text",
            Self::Decimal(..) | Self::Number | Self::Float => "a number such as 12.5",
            Self::Factor => "a number above zero such as 12.5",
            Self::Integer => "an integer",
            Self::Positive => "an integer above zero",
            Self::Date => "a date such as 2026-12-31",
            Self::Month => "a month such as 2026-12",
            Self::Time => "a time such as 09:30:00",
            Self::Id | Self::Reference => {
                "an identifier: a letter or `_`, then letters, digits, `.`, `-` and `_`"
            }
            Self::Part(_) => "letters without accents, digits and `_`",
            Self::Digits(_) => "digits",
            Self::Ordinal(_) => "numbers with dots between them",
            Self::Account => "letters and digits without spaces",
            Self::Iban => "an IBAN without spaces",
            Self::Takeoff => "a row of 80 characters, the first eleven blank",
        };
        name.to_owned()
    }
}

/// Whether XML allows the character at all, even escaped.
pub(crate) fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

fn length(text: &str, most: usize) -> Result<(), Fault> {
    // A character has at least one byte.
    if text.len() <= most || text.chars().count() <= most {
        return Ok(());
    }
    Err(Fault::TooLong(format!("longer than {most} characters")))
}

/// The digits before and after the decimal point, without zeros that do not count.
pub(crate) fn parts(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let mut digits = whole.bytes().chain(fraction.bytes());
    let is_number = whole.len() + fraction.len() > 0 && digits.all(|c| c.is_ascii_digit());
    let short = (
        whole.trim_start_matches('0'),
        fraction.trim_end_matches('0'),
    );
    is_number.then_some(short)
}

/// A part of an ordinal number without leading zeros, which some programs leave out. In a
/// part with letters, they count.
pub(crate) fn without_zeros(part: &str) -> &str {
    match part.trim_start_matches('0') {
        _ if !part.bytes().all(|c| c.is_ascii_digit()) => part,
        "" if !part.is_empty() => "0",
        digits => digits,
    }
}

/// An integer. One that is too large for the type becomes the largest one.
fn integer(text: &str) -> Option<i64> {
    let (whole, _) = parts(text).filter(|_| !text.contains('.'))?;
    let number = match whole {
        "" => 0,
        _ => whole.parse().unwrap_or(i64::MAX),
    };
    Some(if text.starts_with('-') {
        -number
    } else {
        number
    })
}

/// The text without the time zone at its end, `Z` or for example `+01:00`.
fn without_zone(text: &str) -> &str {
    let is_zone = |zone: &str| {
        let (hours, minutes) = zone.split_once(':')?;
        let (hours, minutes) = (two_digits(hours)?, two_digits(minutes)?);
        Some(minutes < 60 && hours * 60 + minutes <= 14 * 60)
    };
    if let Some(rest) = text.strip_suffix('Z') {
        return rest;
    }
    match text.rsplit_once(['+', '-']) {
        Some((rest, zone)) if is_zone(zone) == Some(true) => rest,
        _ => text,
    }
}

fn two_digits(text: &str) -> Option<u32> {
    let is_right = text.len() == 2 && text.bytes().all(|c| c.is_ascii_digit());
    is_right.then(|| text.parse().ok())?
}

/// The year and month.
fn month(text: &str) -> Option<(i64, u32)> {
    let (year, month) = text.rsplit_once('-')?;
    let digits = year.strip_prefix('-').unwrap_or(year);
    let is_year = digits.bytes().all(|c| c.is_ascii_digit())
        && (digits.len() == 4 || digits.len() > 4 && !digits.starts_with('0'));
    let month = two_digits(month).filter(|month| (1..=12).contains(month))?;
    let year = integer(year).filter(|year| is_year && *year != 0)?;
    Some((year, month))
}

fn date(text: &str) -> Option<()> {
    let (above, day) = text.rsplit_once('-')?;
    let (year, month) = month(above)?;
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=days).contains(&two_digits(day)?).then_some(())
}

fn time(text: &str) -> Option<()> {
    let (time, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let mut parts = time.split(':').map(two_digits);
    let (hours, minutes, seconds) = (parts.next()??, parts.next()??, parts.next()??);
    let is_end = hours == 24 && minutes + seconds == 0 && fraction.trim_matches('0').is_empty();
    let is_fraction = !fraction.is_empty() && fraction.bytes().all(|c| c.is_ascii_digit());
    let is_right = (hours < 24 || is_end) && minutes < 60 && seconds < 60;
    (is_right && is_fraction && parts.next().is_none()).then_some(())
}

/// Whether the text is a name without a colon (`NCName`) of XML.
fn is_name(text: &str) -> bool {
    let is_start = |c| {
        matches!(c, 'A'..='Z' | '_' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}'
            | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}'
            | '\u{200C}'..='\u{200D}' | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}'
            | '\u{3001}'..='\u{D7FF}' | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}'
            | '\u{10000}'..='\u{EFFFF}')
    };
    let is_other = |c| {
        matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}'
            | '\u{203F}'..='\u{2040}')
    };
    text.starts_with(is_start) && text.chars().all(|c| is_start(c) || is_other(c))
}
