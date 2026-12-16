//! Reading of 80-column REB takeoff rows into fields, formula blocks and their results.
//! Follows the row layout of REB-VB 23.003 (2009) §§2.1.2–3,
//! 2.2.2.2 and the 1979 restrictions of §4.1.

use super::{
    Edition, Takeoff, address,
    expression::{Expression, Value},
    formula,
};
use bigdecimal::{BigDecimal, One};

const FIELDS: [(usize, usize); 5] = [(0, 9), (10, 16), (17, 23), (24, 30), (31, 37)];

#[derive(Debug)]
pub(crate) enum FieldIssue {
    Sign,
    Operator,
}

fn formula_number(row: &[char]) -> Option<u8> {
    row.get(29..31)?
        .iter()
        .collect::<String>()
        .trim()
        .parse()
        .ok()
}

// REB-VB 23.003 (2009) §§2.1.2–3, 2.2.2.2, table 1 pp. 18–20.
#[expect(
    clippy::indexing_slicing,
    reason = "The length guard ensures 80 columns, and the last operator index is 37 in the 38-column data field"
)]
pub(crate) fn field_issues(row: &[char]) -> Vec<FieldIssue> {
    let mut issues = vec![];
    if row.len() != 80 || row[12] == '*' {
        return issues;
    }
    let Some(number @ 0..=90) = formula_number(row) else {
        return issues;
    };
    let data = &row[31..69];
    for (i, (start, end)) in FIELDS.into_iter().enumerate() {
        let coordinate = matches!((number, i), (21 | 22, 1..=4) | (23 | 25, 0));
        if !coordinate && data[start..end].iter().any(|c| matches!(c, '+' | '-')) {
            issues.push(FieldIssue::Sign);
        }
        if matches!(number, 0 | 30) && !matches!(data[end], ' ' | '+' | '-' | '*' | '/' | '=') {
            issues.push(FieldIssue::Operator);
        }
    }
    issues
}

// REB-VB 23.003 (2009) §§2.1.2, 2.2.2.2, REB-Allgemein §4.4.1–2.
// Outside the explanation, trailing blanks in fixed numeric fields stand for zeros.
fn fixed(text: &str) -> Option<BigDecimal> {
    let n = text.trim_start();
    if n.is_empty() || n.trim_end().contains(' ') {
        return None;
    }
    let integer = n.trim_end().parse::<i64>().ok()?;
    let scale = 3_i64.checked_sub(i64::try_from(n.len().checked_sub(n.trim_end().len())?).ok()?)?;
    Some(BigDecimal::new(integer.into(), scale))
}

pub(super) struct Line {
    pub offset: usize,
    pub takeoff: Takeoff,
    pub marker: char,
    pub index: char,
    pub number: Option<u8>,
    factor: Option<BigDecimal>,
    data: String,
}

impl Line {
    pub(crate) fn read(offset: usize, row: String, edition: Edition) -> Option<Self> {
        // GAEB DA XML 3.2–3.4 §7.2.2 specifies characters, not UTF-8 bytes.
        let chars: [char; 80] = row.chars().collect::<Vec<_>>().try_into().ok()?;
        if chars.get(..11)?.iter().any(|&c| c != ' ')
            || (edition == Edition::Reb2009 && !field_issues(&chars).is_empty())
        {
            return None;
        }
        let address = address(&chars.get(69..75)?.iter().collect::<String>())?;
        let marker = chars[12].to_ascii_uppercase();
        let comment = marker == '*';
        // REB-VB 23.003 (2009) §4.1 p. 29: V, storage and estimates.
        let (special, index) = match edition {
            Edition::Reb1979 => ('E', chars[11].is_ascii_digit()),
            Edition::Reb2009 => ('S', chars[11].is_ascii_alphanumeric()),
        };
        if (chars[11] != ' ' && !index)
            || (marker != special && !matches!(marker, ' ' | 'H' | 'P' | 'Z' | '*'))
        {
            return None;
        }
        let explanation = chars
            .get(13..if comment { 69 } else { 22 })?
            .iter()
            .collect::<String>()
            .trim()
            .to_owned();
        let image = (comment && edition == Edition::Reb2009)
            .then(|| explanation.strip_prefix("#Bild "))
            .flatten()
            .map(|s| s.trim().to_owned());
        let mut line = Self {
            offset,
            takeoff: Takeoff {
                row,
                address,
                explanation,
                image,
                value: None,
            },
            marker,
            index: chars[11],
            number: None,
            factor: None,
            data: String::new(),
        };
        if !comment {
            line.fields(&chars)?;
        }
        Some(line)
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Negation only flips the sign of the arbitrary precision factor"
    )]
    fn fields(&mut self, chars: &[char; 80]) -> Option<()> {
        if chars.get(29..31)?.iter().any(|c| !c.is_whitespace()) {
            self.number = Some(formula_number(chars)?);
        }
        self.data = chars.get(31..69)?.iter().collect();
        if !self.data.is_ascii() {
            return None;
        }
        let count = chars.get(23..29)?.iter().collect::<String>();
        if !count.trim().is_empty() {
            self.factor = Some(fixed(&count)?);
        }
        match chars[22] {
            '-' => self.factor = Some(-self.factor.take().unwrap_or_else(BigDecimal::one)),
            ' ' | '+' => {}
            _ => return None,
        }
        Some(())
    }

    pub(crate) fn last(&self) -> bool {
        match self.number {
            Some(91 | 21 | 22 | 23 | 25 | 31 | 32) => self.data.contains('='),
            Some(0 | 30) => {
                self.data.contains('=')
                    || self
                        .data
                        .get(9..)
                        .is_some_and(|tail| tail.trim().is_empty())
            }
            _ => true,
        }
    }
}

type Slots = Vec<Option<Value>>;

fn slots(line: &Line, n: u8, edition: Edition) -> Option<(Slots, [char; 5])> {
    let mut signs = [' '; 5];
    let mut entries = vec![];
    for (sign, (start, end)) in signs.iter_mut().zip(FIELDS) {
        let token = line.data.get(start..end)?;
        // REB-VB 23.003 (2009) §4.1 pp. 28–30: fixed fields in 1979.
        if edition == Edition::Reb1979 && token.contains(['+', '-', '.', ',']) {
            return None;
        }
        let value = if token.trim().is_empty() {
            None
        } else if let Some(key) = address(token.trim()) {
            if edition == Edition::Reb1979 && (matches!(n, 21 | 22) || token.ends_with(' ')) {
                return None;
            }
            Some(Value::Reference(key))
        } else if start == 0 && matches!(n, 23 | 25) && token.contains(['.', ',']) {
            Some(Value::free(token.trim())?)
        } else {
            Some(Value::Number(fixed(token)?))
        };
        entries.push(value);
        *sign = char::from(*line.data.as_bytes().get(end)?);
    }
    Some((entries, signs))
}

fn fixed_expression(cells: Vec<Slots>, signs: Vec<[char; 5]>) -> Option<Expression> {
    let mut pairs = vec![];
    let mut done = false;
    for (row, ops) in cells.into_iter().zip(signs) {
        for (cell, op) in row.into_iter().zip(ops) {
            match cell {
                Some(value) if !done => pairs.push((value, op)),
                None if op == ' ' => done = true,
                _ => return None,
            }
        }
    }
    Expression::fixed(pairs)
}

enum Calculation {
    Expression(Expression),
    Table(Vec<Slots>, Vec<[char; 5]>),
    Marker,
}

pub(super) struct Block {
    pub factor: BigDecimal,
    number: u8,
    operation: Calculation,
}

impl Block {
    pub(crate) fn read(lines: &[Line], edition: Edition) -> Option<Self> {
        let first = lines.first()?;
        if !consistent(lines) {
            return None;
        }
        let number = first.number.unwrap_or_default();
        // REB-VB 23.003 (2009) §4.1 pp. 28, 30; 1979 formula sheet
        // reproduced by MWM, Das Freie REB Buch (2019) pp. 12–13.
        if edition == Edition::Reb1979
            && (number == 25 || (matches!(number, 0 | 91) && lines.len() > 6))
        {
            return None;
        }
        let operation = match first.number {
            None if matches!(first.marker, 'Z' | 'P') && first.data.trim().is_empty() => {
                Calculation::Marker
            }
            None => return None,
            Some(91) => {
                if lines.len() > 20 {
                    return None;
                }
                let expression = lines
                    .iter()
                    .map(|line| line.data.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                Calculation::Expression(Expression::free(&expression, edition)?)
            }
            Some(n) => table(lines, n, edition)?,
        };
        Some(Self {
            factor: first.factor.clone().unwrap_or_else(BigDecimal::one),
            number,
            operation,
        })
    }

    pub(crate) fn targets(&self) -> Vec<&str> {
        match &self.operation {
            Calculation::Expression(e) => e.targets().collect(),
            Calculation::Table(rows, _) => rows
                .iter()
                .flatten()
                .flatten()
                .filter_map(Value::target)
                .collect(),
            Calculation::Marker => vec![],
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "The fixed-width factor has bounded scale and multiplies a bounded expression result"
    )]
    pub(crate) fn result(&self, lookup: impl Fn(&str) -> Option<BigDecimal>) -> Option<BigDecimal> {
        let value = match &self.operation {
            Calculation::Marker => BigDecimal::from(0),
            Calculation::Expression(e) => {
                let result = e.result(&lookup)?;
                if self.number == 30 {
                    result.sqrt()?
                } else {
                    result
                }
            }
            Calculation::Table(rows, signs) => {
                let mut values = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut output = Vec::with_capacity(5);
                    for cell in row {
                        output.push(match cell {
                            Some(value) => Some(value.resolve(&lookup)?),
                            None => None,
                        });
                    }
                    values.push(output);
                }
                evaluate(self.number, &values, signs)?
            }
        };
        Some(&self.factor * value)
    }
}

// REB-VB 23.003 (2009) §§2.2.4, 2.2.8. Only the first row supplies a
// factor, and only the final row can request a subtotal or helper result.
fn consistent(lines: &[Line]) -> bool {
    let Some((first, rest)) = lines.split_first() else {
        return false;
    };
    rest.iter()
        .all(|r| r.number == first.number && r.index == first.index && r.factor.is_none())
        && lines.iter().rev().skip(1).all(|r| r.marker == ' ')
}

fn table(lines: &[Line], number: u8, edition: Edition) -> Option<Calculation> {
    if matches!(number, 0 | 30 | 31 | 32) && lines.len() > 20 {
        return None;
    }
    let mut values = vec![];
    let mut signs = vec![];
    for line in lines {
        let (row, ops) = slots(line, number, edition)?;
        // REB-VB 23.003 (2009) §4.1 p. 30. The final unpaired
        // point closes a profile (1979 sample, MWM §2.8 p. 22).
        if edition == Edition::Reb1979
            && matches!(number, 21 | 22)
            && !line.last()
            && row.get(3)?.is_none()
        {
            return None;
        }
        values.push(row);
        signs.push(ops);
    }
    // 1979 formula sheet, FN 30–32 (MWM, Das Freie REB Buch, p. 13).
    if edition == Edition::Reb1979
        && matches!(number, 30..=32)
        && values.iter().flatten().flatten().count() > 30
    {
        return None;
    }
    if matches!(number, 0 | 30) {
        return Some(Calculation::Expression(fixed_expression(values, signs)?));
    }
    if !valid_signs(number, &values, &signs) {
        return None;
    }
    Some(Calculation::Table(values, signs))
}

fn valid_signs(number: u8, rows: &[Slots], signs: &[[char; 5]]) -> bool {
    let mut end = false;
    for (row, ops) in rows.iter().zip(signs) {
        for (i, (&op, cell)) in ops.iter().zip(row).enumerate() {
            if end && cell.is_some() {
                return false;
            }
            match (number, i, op) {
                (_, _, ' ') | (20, 0, '+' | '-') | (21, 2 | 4, '-') => {}
                (21..=23 | 25 | 31 | 32, _, '=') if !end && cell.is_some() => end = true,
                _ => return false,
            }
        }
    }
    true
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Squares of fixed-width decimal fields have bounded scale and arbitrary precision coefficients"
)]
fn evaluate(n: u8, rows: &[Vec<Option<BigDecimal>>], ops: &[[char; 5]]) -> Option<BigDecimal> {
    match n {
        20 => {
            let [Some(a), Some(b), None, None, None] = rows.first()?.as_slice() else {
                return None;
            };
            match ops.first()?[0] {
                '+' => (a.square() + b.square()).sqrt(),
                '-' => (a.square() - b.square()).sqrt(),
                _ => None,
            }
        }
        21 | 22 => formula::points(n, rows, ops),
        _ => formula::calculate(n, rows),
    }
}
