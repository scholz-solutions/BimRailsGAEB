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
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let token = text.trim_matches(XML_SPACE);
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
    use super::Decimal;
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
}
