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
#[derive(Clone, Debug)]
pub struct Decimal {
    value: Number,
    lexical: String,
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
        self.lexical.trim_matches(XML_SPACE)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.token() == other.token()
    }
}

impl Eq for Decimal {}

impl std::hash::Hash for Decimal {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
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
        self.value
            .cmp(&other.value)
            .then_with(|| self.token().cmp(other.token()))
    }
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.lexical())
    }
}

impl Decimal {
    pub(crate) fn calculated(value: BigDecimal) -> Self {
        Self {
            lexical: value.to_plain_string(),
            value: Number(value),
        }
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
        Some(Self {
            lexical: text.into(),
            value: Number(token.parse().ok()?),
        })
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
        &self.lexical
    }

    /// Compare values independently of their XML spelling.
    #[must_use]
    pub fn number(&self) -> &Number {
        &self.value
    }

    pub(crate) fn value(&self) -> &BigDecimal {
        &self.value.0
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
}
