//! Exact XML decimals that keep their lexical form, and exact numbers computed from them.
//! Parsing accepts the `xs:decimal` lexical space of W3C XML
//! Schema Part 2 §3.2.3 and bounds its length.

use bigdecimal::BigDecimal;

/// Exact numeric result. Equality and ordering ignore trailing zeroes.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Number(pub(crate) BigDecimal);

impl Number {
    /// Base-ten notation without exponents or binary floating point.
    #[must_use]
    pub fn to_plain_string(&self) -> String {
        self.0.to_plain_string()
    }
}

impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_plain_string())
    }
}

/// An exact XML decimal retaining its lexical form, including trailing zeros.
///
/// Equality, hashing and ordering use the value and its spelling after
/// whitespace collapse: `xs:decimal` fixes `whiteSpace` to `collapse`
/// (W3C XML Schema Part 2 §§3.2.3, 4.3.6), so surrounding whitespace is not
/// part of the value. Equal numerical values are ordered by that spelling as a
/// tie-breaker. [`Self::lexical`] still returns the untouched character data.
#[derive(Clone)]
pub struct Decimal(Box<Parts>);

// Behind one pointer: a model holds many optional decimals, most of them
// absent, and an absent one then takes a single word.
#[derive(Clone)]
struct Parts {
    value: Number,
    lexical: String,
}

impl std::fmt::Debug for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decimal")
            .field("value", &self.0.value)
            .field("lexical", &self.0.lexical)
            .finish()
    }
}

// XML 1.0 §2.3 S; the only characters removed by whiteSpace collapse at the edges.
const XML_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// Longest accepted lexical form, after removing surrounding whitespace.
///
/// GAEB restricts its decimals to at most 16 total digits (`totalDigits` in the
/// GAEB DA XML 3.1–3.4 Lib schemas) and a minimally conforming XSD processor
/// must support 18 (W3C XML Schema Part 2 §3.2.3). Unrestricted `tgDecimal`
/// values and insignificant zeroes may be longer, so the bound is generous.
/// It exists because arbitrary-precision parsing is quadratic in the digit count.
pub(crate) const MAX_LEXICAL_LENGTH: usize = 1024;

impl Decimal {
    fn token(&self) -> &str {
        self.0.lexical.trim_matches(XML_SPACE)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.0.value == other.0.value && self.token() == other.token()
    }
}

impl Eq for Decimal {}

impl std::hash::Hash for Decimal {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.value.hash(state);
        self.token().hash(state);
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0
            .value
            .cmp(&other.0.value)
            .then_with(|| self.token().cmp(other.token()))
    }
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.lexical())
    }
}

impl Decimal {
    /// Longest accepted lexical form, after removing surrounding whitespace.
    pub const MAX_LENGTH: usize = MAX_LEXICAL_LENGTH;

    /// Build the plain notation of `(-1)^negative × digits × 10^exponent`.
    ///
    /// This is the sign, coefficient and exponent of an IEEE 754 decimal, as
    /// Python's `Decimal.as_tuple()` returns them. A zero coefficient with a
    /// positive exponent is written as a single `0`. The length is checked
    /// before any text is built, so a huge exponent costs nothing.
    ///
    /// Returns `None` without digits, for a digit above 9, and when the plain
    /// notation would exceed [`Self::MAX_LENGTH`] characters.
    #[must_use]
    pub fn from_parts(negative: bool, digits: &[u8], exponent: i64) -> Option<Self> {
        let coefficient = digits
            .iter()
            .map(|&d| char::from_digit(u32::from(d), 10))
            .collect::<Option<String>>()?;
        let zero = coefficient.bytes().all(|d| d == b'0');
        // Python writes 0E+2 as "0"; only a fraction keeps a zero's exponent.
        let exponent = if zero { exponent.min(0) } else { exponent };
        let coefficient = if zero {
            coefficient.get(..1)?
        } else {
            &coefficient
        };
        let positive = exponent >= 0;
        let shift = usize::try_from(exponent.unsigned_abs()).ok()?;
        // Integer digits (at least a leading zero), point and fraction.
        let width = if positive {
            coefficient.len().checked_add(shift)?
        } else {
            coefficient
                .len()
                .saturating_sub(shift)
                .max(1)
                .checked_add(shift)?
                .checked_add(1)?
        };
        if width.checked_add(usize::from(negative))? > MAX_LEXICAL_LENGTH {
            return None;
        }
        let mut text = String::with_capacity(MAX_LEXICAL_LENGTH);
        if negative {
            text.push('-');
        }
        if positive {
            text.push_str(coefficient);
            text.extend(std::iter::repeat_n('0', shift));
        } else if let Some(split) = coefficient.len().checked_sub(shift).filter(|&n| n > 0) {
            let (integer, fraction) = coefficient.split_at(split);
            text.push_str(integer);
            text.push('.');
            text.push_str(fraction);
        } else {
            text.push_str("0.");
            text.extend(std::iter::repeat_n(
                '0',
                shift.saturating_sub(coefficient.len()),
            ));
            text.push_str(coefficient);
        }
        Self::parse(&text)
    }

    pub(crate) fn calculated(value: BigDecimal) -> Self {
        Self(Box::new(Parts {
            lexical: value.to_plain_string(),
            value: Number(value),
        }))
    }

    /// Parse the lexical space of W3C XML Schema Part 2 §3.2.3.
    /// No exponents, binary floating point or locale-specific separators.
    ///
    /// Returns `None` for text that is not a decimal, and for decimals longer than
    /// 1024 characters without surrounding whitespace. GAEB permits at most 16
    /// digits; the bound keeps parsing time linear for hostile input.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let token = text.trim_matches(XML_SPACE);
        if token.len() > MAX_LEXICAL_LENGTH {
            return None;
        }
        let digits = token.strip_prefix(['+', '-']).unwrap_or(token);
        let mut point = false;
        let mut has_digit = false;
        for byte in digits.bytes() {
            match byte {
                b'0'..=b'9' => has_digit = true,
                b'.' if !point => point = true,
                _ => return None,
            }
        }
        if !has_digit {
            return None;
        }
        Some(Self(Box::new(Parts {
            lexical: text.into(),
            value: Number(token.parse().ok()?),
        })))
    }

    // XSD 1.0 §4.3.11–12. Insignificant zeroes are outside the digit budget.
    pub(crate) fn fits(&self, digits: usize, scale: usize) -> bool {
        let token = self.token().trim_start_matches(['+', '-']);
        let (integer, fraction) = token.split_once('.').unwrap_or((token, ""));
        let places = fraction.trim_end_matches('0').len();
        places <= scale && integer.trim_start_matches('0').len().saturating_add(places) <= digits
    }

    /// The original XML character data.
    #[must_use]
    pub fn lexical(&self) -> &str {
        &self.0.lexical
    }

    /// Compare values independently of their XML spelling.
    #[must_use]
    pub fn number(&self) -> &Number {
        &self.0.value
    }

    pub(crate) fn value(&self) -> &BigDecimal {
        &self.0.value.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Decimal, MAX_LEXICAL_LENGTH};
    use std::hash::{BuildHasher, RandomState};

    #[test]
    fn surrounding_whitespace_is_not_part_of_the_value() {
        let indented = Decimal::parse("\n\t 1.0 \r\n").unwrap();
        let plain = Decimal::parse("1.0").unwrap();
        assert_eq!(indented, plain);
        assert_eq!(indented.cmp(&plain), std::cmp::Ordering::Equal);
        let state = RandomState::new();
        assert_eq!(state.hash_one(&indented), state.hash_one(&plain));
        assert_eq!(indented.lexical(), "\n\t 1.0 \r\n");
        assert_ne!(plain, Decimal::parse("1.00").unwrap());
    }

    #[test]
    fn overlong_decimals_are_rejected_before_parsing() {
        let longest = "1".repeat(MAX_LEXICAL_LENGTH);
        assert!(Decimal::parse(&format!("  {longest}  ")).is_some());
        assert!(Decimal::parse(&format!("{longest}0")).is_none());
        assert!(Decimal::parse(&"9".repeat(2_000_000)).is_none());
    }

    #[test]
    fn parts_are_written_in_plain_notation() {
        let plain = |negative, digits: &[u8], exponent| {
            Decimal::from_parts(negative, digits, exponent).map(|d| d.lexical().to_owned())
        };
        assert_eq!(plain(false, &[1, 2, 0], -2).as_deref(), Some("1.20"));
        assert_eq!(plain(true, &[1], 2).as_deref(), Some("-100"));
        assert_eq!(plain(false, &[1], -3).as_deref(), Some("0.001"));
        assert_eq!(plain(false, &[0], -3).as_deref(), Some("0.000"));
        assert_eq!(plain(false, &[0], 5).as_deref(), Some("0"));
        assert_eq!(plain(true, &[0], 0).as_deref(), Some("-0"));
        assert_eq!(plain(false, &[1, 2], -2).as_deref(), Some("0.12"));
        assert_eq!(plain(false, &[], 0), None);
        assert_eq!(plain(false, &[10], 0), None);
    }

    #[test]
    fn parts_beyond_the_length_limit_are_rejected_before_writing() {
        let longest = MAX_LEXICAL_LENGTH - 1;
        let exponent = i64::try_from(longest).unwrap();
        assert!(Decimal::from_parts(false, &[1], exponent).is_some());
        assert!(Decimal::from_parts(true, &[1], exponent).is_none());
        assert!(Decimal::from_parts(false, &[1], -exponent).is_none());
        assert!(Decimal::from_parts(false, &[1], i64::MAX).is_none());
        assert!(Decimal::from_parts(false, &[1], i64::MIN).is_none());
    }
}
