//! Calculates quantities from the rows of a quantity takeoff (Aufmaß) by the
//! official rules REB 23.003 (Regelungen für die elektronische Bauabrechnung).
//! Nothing here depends on the model.
//!
//! A row has 80 characters in fixed columns:
//!
//! | Columns | Content |
//! |---|---|
//! | 1 to 11 | unused in GAEB files |
//! | 12 | index of a subtotal |
//! | 13 | mark, see [`Calculation::mark`] |
//! | 14 to 22 | explanation |
//! | 23 to 29 | minus sign and factor |
//! | 30 and 31 | number of the formula |
//! | 32 to 69 | five values with the signs between them, or a free expression |
//! | 70 to 75 | address, by which other rows refer to the result |
//! | 76 to 80 | free |
//!
//! Most numbers are written without a decimal point; the last three digits are
//! the decimals.
//!
//! A quantity is unknown if its rows do not follow the rules.

mod formula;
mod value;

use std::collections::HashMap;
use std::ops::Range;

use formula::{Cell, Cells, Formula, tokens};
use value::{Operand, Value};

use crate::calc::{Known, Quantity};

/// The columns of the five values, counted from 0. A sign follows each one.
const VALUES: [Range<usize>; 5] = [31..40, 41..47, 48..54, 55..61, 62..68];
const BODY: Range<usize> = 31..69;
const LENGTH: usize = 80;
/// Digits behind the decimal point of numbers that are written without one.
const DECIMALS: usize = 3;
/// The number of the formula for free expressions.
const FREE: u8 = 91;

/// The address of a row: sheet, letter and digit, e.g. `27L0`. The rows of an
/// item are processed in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Address(u16, u8, u8);

impl Address {
    fn parse(text: &str) -> Option<Self> {
        let (sheet, [letter, digit]) = text.as_bytes().split_last_chunk()?;
        let is_address = sheet.len() <= 4
            && sheet.iter().all(u8::is_ascii_digit)
            && letter.is_ascii_alphabetic()
            && digit.is_ascii_digit();
        if !is_address {
            return None;
        }
        let number = |sheet, digit: &u8| 10 * sheet + u16::from(digit - b'0');
        let sheet = sheet.iter().fold(0, number);
        Some(Self(sheet, letter.to_ascii_uppercase(), *digit))
    }
}

/// Calculates the quantity of each item from its rows. An item gets `None` if
/// its rows contain no calculation, only texts for example.
///
/// All items are needed at once, because a row can use the results of another
/// item.
pub(crate) fn quantities(items: &[Vec<String>]) -> Vec<Option<Known<Quantity>>> {
    let (mut all, mut ranges) = (Vec::new(), Vec::new());
    for rows in items {
        let start = all.len();
        all.extend(calculations(rows));
        ranges.push(start..all.len());
    }
    let results = Results::of(&all, &ranges);
    let quantity = |range: Range<usize>| {
        let is_calculated = all[range.clone()].iter().any(|it| it.formula.is_some());
        is_calculated.then(|| results.sum(range).rounded())
    };
    ranges.iter().cloned().map(quantity).collect()
}

/// A row, split into its columns.
struct Row {
    columns: Vec<char>,
    address: Option<Address>,
}

impl Row {
    fn parse(text: &str) -> Self {
        let mut columns: Vec<_> = text.chars().collect();
        columns.resize(LENGTH.max(columns.len()), ' ');
        let address = Address::parse(columns[69..75].iter().collect::<String>().trim_ascii());
        Self { columns, address }
    }

    fn text(&self, columns: Range<usize>) -> String {
        let text: String = self.columns[columns].iter().collect();
        text.trim_ascii().to_owned()
    }

    fn mark(&self) -> char {
        self.columns[12]
    }

    /// Whether the row belongs to a calculation. Rows with a text do not, nor do
    /// empty rows, unless they are marked as a sum.
    fn counts(&self) -> bool {
        self.mark() != '*' && (self.has_values() || matches!(self.mark(), 'Z' | 'P'))
    }

    fn has_values(&self) -> bool {
        !self.text(BODY).is_empty()
    }

    fn formula(&self) -> Option<u8> {
        self.text(29..31).parse().ok()
    }

    fn cells(&self) -> Cells {
        VALUES.map(|columns| {
            let sign = self.columns[columns.end];
            let text = self.text(columns);
            Cell {
                operand: (!text.is_empty()).then(|| Operand::parse(&text, DECIMALS)),
                sign,
            }
        })
    }

    /// The factor with the minus sign.
    fn factor(&self) -> Value {
        let text = self.text(23..29);
        let factor = if text.is_empty() {
            Value::ONE
        } else {
            Value::parse(&text, DECIMALS)
        };
        match self.columns[22] {
            ' ' | '+' => factor,
            '-' => -factor,
            _ => Value::UNKNOWN,
        }
    }

    /// Whether the calculation that starts with `first` ends in this row.
    fn is_last(&self, first: &Self) -> bool {
        match self.formula() {
            Some(FREE) => self.text(BODY).contains('='),
            Some(0) if std::ptr::eq(self, first) && self.is_single_value() => true,
            Some(0 | 21..=23 | 25 | 30..=32) => self.cells().iter().any(|cell| cell.sign == '='),
            _ => true,
        }
    }

    /// A single value needs no sign `=` behind it.
    fn is_single_value(&self) -> bool {
        let [first, others @ ..] = self.cells();
        let is_empty = |cell: &Cell| cell.operand.is_none() && cell.sign == ' ';
        first.operand.is_some() && first.sign == ' ' && others.iter().all(is_empty)
    }
}

/// A calculation of one or more rows, or only a sum.
struct Calculation {
    /// Consecutive calculations with the same index have a common subtotal.
    index: char,
    /// - `H`: an auxiliary value, which is not part of any sum
    /// - `Z`: the row stands for the subtotal instead of its own result
    /// - `P`: the row stands for the sum of the item so far
    mark: char,
    factor: Value,
    /// `None` if there is only a mark for a sum.
    formula: Option<Formula>,
    address: Option<Address>,
}

/// Puts the rows of an item in order and combines them to calculations.
fn calculations(rows: &[String]) -> Vec<Calculation> {
    let rows = rows.iter().map(|text| Row::parse(text));
    let mut rows: Vec<_> = rows.filter(Row::counts).collect();
    if rows.iter().all(|row| row.address.is_some()) {
        rows.sort_by_key(|row| row.address);
    }
    let (mut calculations, mut rest) = (Vec::new(), &rows[..]);
    while let Some(first) = rest.first() {
        let mut count = 1;
        let mut is_complete = !first.has_values() || first.is_last(first);
        while !is_complete
            && let Some(row) = rest.get(count)
            && row.has_values()
            && row.formula() == first.formula()
        {
            count += 1;
            is_complete = row.is_last(first);
        }
        let (own, others) = rest.split_at(count);
        rest = others;
        let last = own.last().unwrap_or(first);
        calculations.push(Calculation {
            index: last.columns[11],
            mark: last.mark(),
            factor: first.factor(),
            formula: first.has_values().then(|| formula(own, is_complete)),
            address: last.address,
        });
    }
    calculations
}

fn formula(rows: &[Row], is_complete: bool) -> Formula {
    let number = rows.first().and_then(Row::formula);
    let found = match number.filter(|_| is_complete) {
        Some(FREE) => {
            // The end of a row separates tokens like a space.
            let texts: Vec<_> = rows.iter().map(|row| row.text(BODY)).collect();
            tokens(&texts.join(" ")).map(Formula::Free)
        }
        Some(number) => {
            let rows = rows.iter().map(Row::cells).collect();
            Some(Formula::Numbered(number, rows))
        }
        None => None,
    };
    found.unwrap_or(Formula::Unknown)
}

/// The results of all calculations.
struct Results<'a> {
    calculations: &'a [Calculation],
    values: Vec<State>,
}

#[derive(Clone, Copy)]
enum State {
    New,
    /// The results it needs are being calculated.
    Open,
    Done(Value),
}

impl<'a> Results<'a> {
    /// `items` are the ranges of the calculations of each item.
    fn of(calculations: &'a [Calculation], items: &[Range<usize>]) -> Self {
        // What each address stands for: a single result or a sum. If an address
        // occurs twice, it is unknown which one is meant.
        let mut meanings: HashMap<Address, Option<Range<usize>>> = HashMap::new();
        for item in items {
            for number in item.clone() {
                if let Some(address) = calculations[number].address {
                    let meaning = summands(calculations, item.start, number);
                    let meaning = meaning.unwrap_or(number..number + 1);
                    (meanings.entry(address))
                        .and_modify(|meaning| *meaning = None)
                        .or_insert(Some(meaning));
                }
            }
        }
        let mut results = Self {
            calculations,
            values: vec![State::New; calculations.len()],
        };
        for number in 0..calculations.len() {
            results.calculate(number, &meanings);
        }
        results
    }

    /// Calculates a result after all others that it depends on. This does not
    /// call itself, because long chains would need too much memory.
    fn calculate(&mut self, number: usize, meanings: &HashMap<Address, Option<Range<usize>>>) {
        let meaning = |address: &Address| meanings.get(address).cloned().flatten();
        let mut waiting = vec![number];
        while let Some(&number) = waiting.last() {
            let it = &self.calculations[number];
            let needed = || it.formula.iter().flat_map(Formula::addresses);
            match self.values[number] {
                State::New => {
                    self.values[number] = State::Open;
                    let others = needed().filter_map(|address| meaning(&address)).flatten();
                    waiting.extend(others.filter(|i| matches!(self.values[*i], State::New)));
                }
                State::Open => {
                    let result = |address: Address| {
                        meaning(&address).map_or(Value::UNKNOWN, |range| self.meant(range))
                    };
                    let formula = it.formula.as_ref();
                    let value = formula.map_or(Value::ZERO, |it| it.value(&result));
                    self.values[number] = State::Done(it.factor * value);
                    waiting.pop();
                }
                State::Done(_) => {
                    waiting.pop();
                }
            }
        }
    }

    /// The result of a calculation. It is unknown if the calculation is still
    /// open, because then it depends on itself.
    fn value(&self, number: usize) -> Value {
        match self.values[number] {
            State::Done(value) => value,
            State::New | State::Open => Value::UNKNOWN,
        }
    }

    /// The value behind an address. An auxiliary value counts only here.
    fn meant(&self, range: Range<usize>) -> Value {
        if range.len() == 1 {
            self.value(range.start)
        } else {
            self.sum(range)
        }
    }

    fn sum(&self, range: Range<usize>) -> Value {
        let summands = range.filter(|i| self.calculations[*i].mark != 'H');
        summands.fold(Value::ZERO, |sum, i| sum + self.value(i))
    }
}

/// The calculations whose sum the calculation `number` stands for, if it is
/// marked as a sum. `start` is the first calculation of its item.
fn summands(calculations: &[Calculation], start: usize, number: usize) -> Option<Range<usize>> {
    let it = &calculations[number];
    if !matches!(it.mark, 'Z' | 'P') {
        return None;
    }
    let ends = |above: &Calculation| match it.mark {
        'Z' => above.index != it.index || matches!(above.mark, 'Z' | 'P'),
        _ => above.mark == 'P',
    };
    let first = calculations[start..number].iter().rposition(ends);
    let first = first.map_or(start, |i| start + i + 1);
    Some(first..number + 1)
}
