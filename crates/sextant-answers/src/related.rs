//! The same quantity in a few other units of its kind, for the preview pane:
//! `5 miles in km` also reads as meters, feet and yards.

use std::time::{Duration, Instant};

use crate::calc::{Calculator, Eval};

/// Units of one kind, most familiar first, as fend reads them.
const FAMILIES: &[&[&str]] = &[
    &["km", "m", "mi", "ft", "yd", "in", "cm", "nmi"],
    &["kg", "lb", "g", "oz", "stone", "tonnes"],
    &["celsius", "fahrenheit", "kelvin"],
    &["L", "gallons", "mL", "quarts", "cups"],
    &["km/h", "mph", "m/s", "knots"],
    &["GB", "MB", "kB", "GiB", "MiB", "TB"],
    &["hours", "minutes", "seconds", "days", "weeks"],
    &["m^2", "acres", "hectares", "ft^2", "km^2"],
    &["USD", "EUR", "GBP", "JPY", "CAD"],
];

/// Where a conversion's question ends: " in ", " to " or " as ".
pub fn connector(query: &str) -> Option<usize> {
    let lower = query.to_ascii_lowercase();
    [" in ", " to ", " as "]
        .iter()
        .filter_map(|c| lower.find(c))
        .min()
}

/// The number a quantity starts with: `8046.72` in `8046.72 m`, `5` in `5mi`,
/// `26400` in `approx. 26400 ft`.
fn number(text: &str) -> &str {
    let text = text.trim().strip_prefix("approx. ").unwrap_or(text.trim());
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-')))
        .unwrap_or(text.len());
    &text[..end]
}

impl Calculator {
    /// Up to `max` other units for a conversion query whose answer is
    /// `answer`, each as fend prints it. Empty for anything but a conversion,
    /// and for kinds not in the table. Stops when `budget` runs out.
    pub fn related(&self, query: &str, answer: &str, max: usize, budget: Duration) -> Vec<String> {
        let deadline = Instant::now() + budget;
        self.related_in(query, answer, max, || {
            deadline.checked_duration_since(Instant::now())
        })
    }

    /// [`Calculator::related`] with the time left given by `time_left`, asked
    /// before each evaluation; None stops.
    fn related_in(
        &self,
        query: &str,
        answer: &str,
        max: usize,
        mut time_left: impl FnMut() -> Option<Duration>,
    ) -> Vec<String> {
        let Some(at) = connector(query) else {
            return Vec::new();
        };
        let left = query[..at].trim();
        let given = number(left);
        let mut convert = |unit: &str| -> Option<String> {
            let budget = time_left()?;
            match self.evaluate_within(&format!("{left} to {unit}"), budget) {
                Eval::Answer(a) => Some(a.value),
                Eval::NotAnswer | Eval::NoRates | Eval::OutOfTime => None,
            }
        };
        // The family is the first one whose lead unit the quantity converts to.
        let Some((family, lead)) = FAMILIES.iter().find_map(|f| convert(f[0]).map(|v| (*f, v)))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, unit) in family.iter().enumerate() {
            if out.len() == max {
                break;
            }
            let Some(value) = (if i == 0 {
                Some(lead.clone())
            } else {
                convert(unit)
            }) else {
                continue;
            };
            // Leave out the answer itself and the quantity as typed.
            if value == answer || (!given.is_empty() && number(&value) == given) {
                continue;
            }
            out.push(value);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generous, so a loaded machine cannot fail a correctness test.
    const BUDGET: Duration = Duration::from_secs(5);

    #[test]
    fn a_temperature_gives_the_third_scale() {
        let c = Calculator::new();
        let query = "100 fahrenheit to celsius";
        let Eval::Answer(answer) = c.evaluate_within(query, BUDGET) else {
            panic!("{query:?} gave no answer");
        };
        let answer = answer.value;
        assert_eq!(answer, "37.78 celsius");
        assert_eq!(c.related(query, &answer, 3, BUDGET), ["310.93 kelvin"]);
    }

    #[test]
    fn a_currency_reads_in_the_other_currencies_with_rates() {
        let mut c = Calculator::new();
        // Per EUR: USD 1.10, GBP 0.85, JPY 160; no CAD rate.
        c.set_rates(crate::Rates::from_pairs(
            "2026-12-17",
            &[("USD", 1.10), ("GBP", 0.85), ("JPY", 160.0)],
        ));
        let query = "110 usd in eur";
        let Eval::Answer(answer) = c.evaluate_within(query, BUDGET) else {
            panic!("{query:?} gave no answer");
        };
        let answer = answer.value;
        assert_eq!(answer, "100 EUR");
        // 110 USD = 100 EUR = 85 GBP = 16000 JPY; the typed USD and the answer are left out.
        assert_eq!(
            c.related(query, &answer, 3, BUDGET),
            ["85 GBP", "16000 JPY"]
        );
    }
}
