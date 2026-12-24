//! An amount as the parts that belong to different tax rates.

use super::number::{Amount, Known, Number, Unknown};

/// The parts of an amount, each with its tax rate if that is known, in the
/// order in which the rates occur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Parts(Vec<(Option<Number>, Amount)>);

impl Parts {
    pub(crate) fn of(rate: Option<Number>, amount: Amount) -> Self {
        Self(vec![(rate, amount)])
    }

    pub(crate) fn add(&mut self, other: &Self) -> Known<()> {
        for (rate, amount) in &other.0 {
            match self.0.iter_mut().find(|(own, _)| own == rate) {
                Some((_, own)) => *own = own.plus(*amount)?,
                None => self.0.push((*rate, *amount)),
            }
        }
        Ok(())
    }

    pub(crate) fn sum(&self) -> Known<Amount> {
        let mut amounts = self.0.iter().map(|(_, amount)| *amount);
        amounts.try_fold(Amount::ZERO, Amount::plus)
    }

    /// The parts of another amount in the same proportions, to the cent: the
    /// cents that rounding leaves over go to the parts with the largest
    /// remainders. If there is nothing to split by, all is of this `rate`.
    pub(crate) fn split(&self, amount: Amount, rate: Option<Number>) -> Known<Self> {
        let total = self.sum()?;
        if total == amount && !self.0.is_empty() {
            return Ok(self.clone());
        }
        if total == Amount::ZERO {
            return Ok(Self::of(rate, amount));
        }
        let shares: Vec<_> = (self.0.iter())
            .map(|(_, part)| amount.share(*part, total))
            .collect();
        let given: i128 = shares.iter().map(|(cents, _)| cents).sum();
        let left = usize::try_from(i128::from(amount.cents()) - given).unwrap_or_default();
        let mut order: Vec<_> = (0..shares.len()).collect();
        order.sort_by_key(|i| std::cmp::Reverse(shares[*i].1));
        let mut parts = Vec::new();
        for (i, (rate, _)) in self.0.iter().enumerate() {
            let is_raised = order[..left].contains(&i);
            let cents = shares[i].0 + i128::from(is_raised);
            parts.push((*rate, Amount::from_cents(cents)?));
        }
        Ok(Self(parts))
    }

    /// The taxes, unless the rate of something is unknown. Each is rounded once,
    /// for the sum of its rate.
    pub(crate) fn taxes(&self) -> Known<Vec<Tax>> {
        let counts =
            |(rate, net): &&(Option<Number>, Amount)| rate.is_some() || *net != Amount::ZERO;
        let parts = self.0.iter().filter(counts);
        let taxes = parts.map(|(rate, net)| {
            let rate = rate.ok_or(Unknown)?;
            let amount = net.percent(rate)?;
            Ok(Tax {
                rate,
                net: *net,
                amount,
            })
        });
        taxes.collect()
    }
}

/// The tax for one rate.
pub(crate) struct Tax {
    pub(crate) rate: Number,
    pub(crate) net: Amount,
    pub(crate) amount: Amount,
}
