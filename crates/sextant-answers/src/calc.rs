//! Math, unit conversion and currency, on top of calc-engine.

use std::time::Duration;

use calc_engine::{Context, ErrorKind, Kind, Locale, Options, Rates, evaluate};

use crate::Answer;
use crate::Detail;
use crate::related::connector;

/// Longest a single evaluation may run. Evaluation happens on the UI thread per keystroke.
const EVAL_BUDGET: Duration = Duration::from_millis(2);
/// Longest result text kept; anything longer is not a quick answer.
const MAX_RESULT_LEN: usize = 200;
/// Significant digits of an approximate result. A large one keeps every digit before the point.
const SIGNIFICANT_DIGITS: usize = 6;

/// Significant digits of an exchange rate.
const RATE_DIGITS: usize = 5;

/// The outcome of one evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Eval {
    Answer(Answer),
    /// The query is not math, units or currency (or has no usable result).
    NotAnswer,
    /// A currency conversion, and no exchange rates have been loaded.
    NoRates,
    /// Evaluation hit the budget before finishing; the query may still be math.
    OutOfTime,
}

/// Evaluates math, unit and currency queries.
#[derive(Clone)]
pub struct Calculator {
    context: Context,
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

impl Calculator {
    pub fn new() -> Calculator {
        Calculator {
            context: Context::with_options(Options {
                digits: SIGNIFICANT_DIGITS,
                // Period decimal point and no grouping: the answer is copied as shown.
                locale: Locale::plain(),
                ..Options::default()
            }),
        }
    }

    /// Replaces the rates used for currency conversion.
    pub fn set_rates(&mut self, rates: Rates) {
        self.context.set_rates(rates);
    }

    /// The answer for a math, unit or currency query; None for anything else,
    /// or when it takes longer than `EVAL_BUDGET`.
    pub fn evaluate(&mut self, query: &str) -> Option<Answer> {
        match self.evaluate_within(query, EVAL_BUDGET) {
            Eval::Answer(a) => Some(a),
            Eval::NotAnswer | Eval::NoRates | Eval::OutOfTime => None,
        }
    }

    /// Evaluates `query`, giving up after `budget`.
    pub fn evaluate_within(&self, query: &str, budget: Duration) -> Eval {
        let trimmed = query.trim();
        if let Some((from, to)) = currency_pair(trimmed) {
            return self.rate(from, to, budget);
        }
        // Every other query has a digit; this rejects words like "e" or "pi" cheaply.
        if trimmed.is_empty() || trimmed.len() > 200 || !trimmed.bytes().any(|b| b.is_ascii_digit())
        {
            return Eval::NotAnswer;
        }
        let temperature = temperature_query(trimmed);
        let lone = temperature.as_ref().is_some_and(|t| t.1);
        let input = temperature.map_or_else(|| self.give_a_target(trimmed), |t| t.0);
        let mut context = self.context.clone();
        let mut options = context.options().clone();
        options.time_limit = Some(budget);
        context.set_options(options.clone());
        let mut result = evaluate(&input, &context);
        // The engine writes an approximate number with more digits before the point than it keeps as
        // 3.33333e6; show it in full.
        if let Ok(a) = &result
            && a.approximate
            && a.kind != Kind::Other
            && let Some(v) = a.value
            && v.abs() >= 1e6
            && v.abs() < 1e15
        {
            options.digits = v.abs().log10().floor() as usize + 1;
            context.set_options(options);
            result = evaluate(&input, &context);
        }
        let answer = match result {
            Ok(a) => a,
            Err(e) if e.kind == ErrorKind::Timeout => return Eval::OutOfTime,
            Err(e) if e.kind == ErrorKind::NoRates => return Eval::NoRates,
            Err(_) => return Eval::NotAnswer,
        };
        let value = if answer.kind == Kind::Quantity && connector(&input).is_some() {
            two_decimals(&answer.text)
        } else {
            answer.text
        };
        if value.is_empty()
            || value.len() > MAX_RESULT_LEN
            || value.eq_ignore_ascii_case(&input)
            || value.eq_ignore_ascii_case(trimmed)
        {
            return Eval::NotAnswer;
        }
        let detail = answer
            .rates_date
            .map(|d| Detail::Rates(d.to_string()))
            .or_else(|| lone.then_some(Detail::Conversion));
        Eval::Answer(Answer { value, detail })
    }

    /// What one `from` is in `to`, with the digits of a rate, not those of an amount of money.
    fn rate(&self, from: &str, to: &str, budget: Duration) -> Eval {
        let Some(rates) = self.context.rates() else {
            return Eval::NoRates;
        };
        let mut context = self.context.clone();
        let mut options = context.options().clone();
        options.digits = RATE_DIGITS;
        options.time_limit = Some(budget);
        context.set_options(options);
        match evaluate(&format!("(1 {from}) / (1 {to})"), &context) {
            Ok(a) => Eval::Answer(Answer {
                value: format!("{} {to}", a.text.trim_start_matches("approx. ")),
                detail: Some(Detail::Rates(rates.date().to_string())),
            }),
            Err(e) if e.kind == ErrorKind::Timeout => Eval::OutOfTime,
            Err(_) => Eval::NotAnswer,
        }
    }

    /// Gives a bare amount of money a target: USD, or EUR when it is already USD. Without
    /// rates anything that could be money gets one, so the missing rates show.
    fn give_a_target(&self, query: &str) -> String {
        let rewritten = rewrite_currency_words(query);
        match bare_amount(&rewritten) {
            Some(code) if self.context.rates().is_none_or(|r| r.has(&code)) => {
                let target = if code == "USD" { "EUR" } else { "USD" };
                format!("{rewritten} to {target}")
            }
            _ => query.to_string(),
        }
    }
}

/// A temperature's number and scale: `-5` and "C" of "-5 °c".
fn temperature(text: &str) -> Option<(&str, &'static str)> {
    // Capitals go to the engine, since "f" and "c" are also the farad and the speed of light.
    const SCALES: [(&str, &str); 6] = [
        ("fahrenheit", "F"),
        ("celsius", "C"),
        ("°f", "F"),
        ("°c", "C"),
        ("f", "F"),
        ("c", "C"),
    ];
    SCALES.iter().find_map(|&(suffix, scale)| {
        let number = text.strip_suffix(suffix)?.trim_end();
        let plain = number.strip_prefix('-').unwrap_or(number);
        (plain.starts_with(|c: char| c.is_ascii_digit()) && plain.parse::<f64>().is_ok())
            .then_some((number, scale))
    })
}

/// A temperature typed alone ("72f") as a conversion to the other scale, and one asked for in
/// small letters ("70 f to c") as the engine reads it. True when it was alone.
fn temperature_query(query: &str) -> Option<(String, bool)> {
    let lower = query.to_lowercase();
    let Some(at) = connector(&lower) else {
        let (number, from) = temperature(&lower)?;
        let to = if from == "F" { "C" } else { "F" };
        return Some((format!("{number} {from} to {to}"), true));
    };
    let (number, from) = temperature(lower[..at].trim())?;
    // Past the " to " itself, one word.
    let mut words = lower[at..].split_whitespace().skip(1);
    let (word, None) = (words.next()?, words.next()) else {
        return None;
    };
    let to = match word {
        "f" | "°f" => "F",
        "c" | "°c" => "C",
        _ => return None,
    };
    Some((format!("{number} {from} to {to}"), false))
}

/// A converted quantity with no more than two decimals. One below 1 keeps its digits, which
/// are all it has to show.
fn two_decimals(text: &str) -> String {
    let start = text
        .find(|c: char| c.is_ascii_digit() || c == '-')
        .unwrap_or(0);
    let (before, from) = text.split_at(start);
    let end = from
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(from.len());
    let (number, after) = from.split_at(end);
    let long = number.split_once('.').is_some_and(|(_, d)| d.len() > 2);
    // "1.2345e-7" is written that way for a reason.
    let exponent = after
        .strip_prefix(['e', 'E'])
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+'));
    match number.parse::<f64>() {
        Ok(v) if long && !exponent && v.abs() >= 1.0 => {
            let rounded = format!("{v:.2}");
            let rounded = rounded.trim_end_matches('0').trim_end_matches('.');
            format!("{before}{rounded}{after}")
        }
        _ => text.to_string(),
    }
}

const SYMBOLS: [(char, &str); 4] = [('$', "USD"), ('€', "EUR"), ('£', "GBP"), ('¥', "JPY")];
const WORDS: [(&str, &str); 6] = [
    ("yen", "JPY"),
    ("krone", "DKK"),
    ("kroner", "DKK"),
    ("kronen", "DKK"),
    ("rupee", "INR"),
    ("rupees", "INR"),
];

/// The currencies the European Central Bank publishes rates for.
const CODES: [&str; 30] = [
    "AUD", "BRL", "CAD", "CHF", "CNY", "CZK", "DKK", "EUR", "GBP", "HKD", "HUF", "IDR", "ILS",
    "INR", "ISK", "JPY", "KRW", "MXN", "MYR", "NOK", "NZD", "PHP", "PLN", "RON", "SEK", "SGD",
    "THB", "TRY", "USD", "ZAR",
];
/// Names that mean money only beside another currency: a pound is a weight too.
const PAIR_WORDS: [(&str, &str); 9] = [
    ("dollar", "USD"),
    ("dollars", "USD"),
    ("euro", "EUR"),
    ("euros", "EUR"),
    ("pound", "GBP"),
    ("pounds", "GBP"),
    ("franc", "CHF"),
    ("francs", "CHF"),
    ("yuan", "CNY"),
];

/// Two currencies without an amount, which ask for the rate: `usd to eur`, `usd/eur`, `$ in €`.
fn currency_pair(query: &str) -> Option<(&'static str, &'static str)> {
    let spaced = query.replace('/', " ");
    let mut words = spaced.split_whitespace();
    let from = currency(words.next()?)?;
    let mut next = words.next()?;
    if ["to", "in", "as"]
        .iter()
        .any(|c| next.eq_ignore_ascii_case(c))
    {
        next = words.next()?;
    }
    let to = currency(next)?;
    words.next().is_none().then_some((from, to))
}

/// The code of a currency given by its code, symbol or name.
fn currency(word: &str) -> Option<&'static str> {
    let named = WORDS.iter().chain(&PAIR_WORDS);
    CODES
        .iter()
        .copied()
        .find(|c| c.eq_ignore_ascii_case(word))
        .or_else(|| {
            named
                .copied()
                .find(|(n, _)| n.eq_ignore_ascii_case(word))
                .map(|(_, c)| c)
        })
        .or_else(|| {
            SYMBOLS
                .iter()
                .find(|(s, _)| word.strip_prefix(*s) == Some(""))
                .map(|(_, c)| *c)
        })
}

/// "$100" becomes "100 USD"; "300 krone" becomes "300 DKK".
fn rewrite_currency_words(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 8);
    let mut chars = query.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some((_, code)) = SYMBOLS.iter().find(|(s, _)| *s == c) {
            let mut amount = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' {
                    amount.push(d);
                    chars.next();
                } else if d == ',' {
                    chars.next();
                } else {
                    break;
                }
            }
            if amount.is_empty() {
                out.push(c);
            } else {
                out.push_str(&format!("{amount} {code}"));
            }
        } else {
            out.push(c);
        }
    }
    let words: Vec<String> = out
        .split_whitespace()
        .map(|w| {
            let lower = w.to_lowercase();
            match WORDS.iter().find(|(name, _)| *name == lower) {
                Some((_, code)) => (*code).to_string(),
                None => w.to_string(),
            }
        })
        .collect();
    words.join(" ")
}

/// For input of the form "<number> <ABC>" returns the uppercased code.
fn bare_amount(input: &str) -> Option<String> {
    let mut parts = input.split_whitespace();
    let number = parts.next()?;
    let code = parts.next()?;
    if parts.next().is_some()
        || number.parse::<f64>().is_err()
        || code.len() != 3
        || !code.bytes().all(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    Some(code.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calculator() -> Calculator {
        let mut c = Calculator::new();
        c.set_rates(Rates::from_pairs(
            "2026-12-17",
            &[("USD", 1.10), ("JPY", 160.0), ("DKK", 7.46), ("GBP", 0.85)],
        ));
        c
    }

    #[test]
    fn a_temperature_alone_converts_to_the_other_scale() {
        assert_eq!(value("72f").as_deref(), Some("22.22 °C"));
        assert_eq!(value("72 °F").as_deref(), Some("22.22 °C"));
        assert_eq!(value("-40c").as_deref(), Some("-40 °F"));
        assert_eq!(value("20 celsius").as_deref(), Some("68 °F"));
        assert_eq!(value("70 f to c").as_deref(), Some("21.11 °C"));
        assert_eq!(temperature_query("12+3c"), None);
        assert_eq!(temperature_query("pdf"), None);
    }

    #[test]
    fn a_conversion_shows_two_decimals_and_a_small_one_keeps_its_digits() {
        assert_eq!(value("180 lbs to kg").as_deref(), Some("81.65 kg"));
        assert_eq!(value("5 miles in km").as_deref(), Some("8.05 km"));
        assert_eq!(two_decimals("0.000621371 mi"), "0.000621371 mi");
        assert_eq!(
            two_decimals("approx. 12.8571 stones"),
            "approx. 12.86 stones"
        );
        assert_eq!(two_decimals("2.001 m"), "2 m");
        assert_eq!(two_decimals("1.23457e-7 km"), "1.23457e-7 km");
        // Arithmetic is not a conversion.
        assert_eq!(value("1/8").as_deref(), Some("0.125"));
    }

    /// Generous budget so a loaded machine cannot fail a correctness test.
    const PATIENT: Duration = Duration::from_secs(5);

    fn answer(query: &str) -> Option<Answer> {
        match calculator().evaluate_within(query, PATIENT) {
            Eval::Answer(a) => Some(a),
            Eval::NotAnswer => None,
            Eval::NoRates => panic!("{query:?} has no rates"),
            Eval::OutOfTime => panic!("{query:?} ran out of {PATIENT:?}"),
        }
    }

    fn value(query: &str) -> Option<String> {
        answer(query).map(|a| a.value)
    }

    #[test]
    fn math_is_exact_where_it_can_be() {
        assert_eq!(value("(17.5*3)^2/7").as_deref(), Some("393.75"));
        assert_eq!(value("15% of 85").as_deref(), Some("12.75"));
        assert_eq!(value("sqrt(144)").as_deref(), Some("12"));
        assert_eq!(value("2^64").as_deref(), Some("18446744073709551616"));
        assert_eq!(value("10000000/3").as_deref(), Some("3333333"));
    }

    #[test]
    fn a_percentage_added_or_taken_off_is_of_the_first_number() {
        // 80 + 80*20/100 = 96; 200 - 20 = 180; 50 + 7.5 = 57.5.
        assert_eq!(value("80 + 20%").as_deref(), Some("96"));
        assert_eq!(value("200 - 10%").as_deref(), Some("180"));
        assert_eq!(value("$50 + 15%").as_deref(), Some("57.50 USD"));
    }

    #[test]
    fn unit_conversions() {
        assert_eq!(value("5 miles in km").as_deref(), Some("8.05 km"));
        assert_eq!(value("32 ft to meters").as_deref(), Some("9.75 meters"));
        assert_eq!(value("340K in F").as_deref(), Some("152.33 °F"));
    }

    #[test]
    fn currency_uses_the_given_rates_and_names_their_date() {
        let a = answer("100 usd to eur").unwrap();
        assert_eq!(a.value, "90.91 EUR");
        assert_eq!(a.detail, Some(Detail::Rates("2026-12-17".into())));
        assert_eq!(value("300 krone in euros").as_deref(), Some("40.21 euros"));
        assert_eq!(value("yen to dollars").as_deref(), Some("0.006875 USD"));
        assert_eq!(value("€50 in usd").as_deref(), Some("55 USD"));
    }

    #[test]
    fn non_math_is_none() {
        for q in [
            "firef",
            "sextant launcher",
            "2 +",
            "previewer.rs",
            "hello",
            "42",
            "25 lbs",
            "pi",
            "",
            "   ",
        ] {
            assert_eq!(value(q), None, "{q:?}");
        }
    }

    #[test]
    fn runaway_inputs_run_out_of_time_on_a_short_budget() {
        let c = calculator();
        for q in ["10^10^10", "9^9^9", "100000!"] {
            assert_eq!(
                c.evaluate_within(q, Duration::from_millis(2)),
                Eval::OutOfTime,
                "{q:?}"
            );
        }
    }

    #[test]
    fn money_without_rates_says_so_and_other_math_still_answers() {
        let c = Calculator::new();
        for q in ["100 usd to eur", "$100", "100 yen"] {
            assert_eq!(c.evaluate_within(q, PATIENT), Eval::NoRates, "{q:?}");
        }
        assert_eq!(c.evaluate_within("25 lbs", PATIENT), Eval::NotAnswer);
        let sum = c.evaluate_within("$5 + $3", PATIENT);
        assert!(
            matches!(sum, Eval::Answer(ref a) if a.value == "8 USD"),
            "{sum:?}"
        );
    }

    #[test]
    fn parses_the_ecb_feed() {
        let xml = "<?xml version='1.0'?><gesmes:Envelope><Cube><Cube time='2026-12-17'>\
            <Cube currency='USD' rate='1.0432'/><Cube currency='JPY' rate='160.5'/></Cube></Cube></gesmes:Envelope>";
        let rates = Rates::from_ecb_xml(xml).unwrap();
        assert_eq!(rates.date(), "2026-12-17");
        let mut c = Calculator::new();
        c.set_rates(rates);
        // 160.5 JPY = 1 EUR, so 1605 JPY = 10 EUR
        let a = c.evaluate_within("1605 jpy to eur", PATIENT);
        assert!(
            matches!(a, Eval::Answer(ref a) if a.value == "10 EUR"),
            "{a:?}"
        );
        assert!(Rates::from_ecb_xml("<html>nope</html>").is_none());
    }
}
