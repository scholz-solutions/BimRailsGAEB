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
/// Equal numerical values are ordered by their original spelling as a tie-breaker.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Decimal {
    value: Number,
    lexical: String,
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
        let token = text.trim_matches([' ', '\t', '\r', '\n']);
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
        let token = self.lexical.trim().trim_start_matches(['+', '-']);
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
