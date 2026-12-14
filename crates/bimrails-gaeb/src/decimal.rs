use bigdecimal::BigDecimal;

/// An exact XML decimal retaining its lexical form, including trailing zeros.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decimal {
    lexical: String,
    value: BigDecimal,
}

impl Decimal {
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
            value: token.parse().ok()?,
        })
    }

    /// The original XML character data.
    #[must_use]
    pub fn lexical(&self) -> &str {
        &self.lexical
    }

    /// The exact base-10 value for arithmetic.
    #[must_use]
    pub fn value(&self) -> &BigDecimal {
        &self.value
    }
}
