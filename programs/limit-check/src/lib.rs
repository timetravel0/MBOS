//! What limit-check finds, without anything of MBOS: numbers as people write them, compared
//! exactly. No dependency: `rustc --test --edition 2024 src/lib.rs` builds the tests.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;

/// Decimals kept: a number with more is not compared rather than rounded.
const PLACES: usize = 9;

/// `187.5` as an integer number of 10^-9; none if it is not a plain decimal number.
pub fn number(s: &str) -> Option<i128> {
    let s = s.trim();
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let plain = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !plain(whole) || !plain(part) || whole.len() > 18 || part.len() > PLACES {
        return None;
    }
    let mut n: i128 = whole.parse().ok()?;
    for i in 0..PLACES {
        let digit = part.as_bytes().get(i).map_or(0, |b| b - b'0');
        n = n * 10 + i128::from(digit);
    }
    Some(if negative { -n } else { n })
}

/// What to say of `value` with these limits; none without a limit.
pub fn finding(value: &str, min: Option<&str>, max: Option<&str>) -> Option<String> {
    if min.is_none() && max.is_none() {
        return None;
    }
    let mut said = String::new();
    for (limit, least) in [(min, true), (max, false)] {
        let Some(limit) = limit else { continue };
        let (Some(v), Some(l)) = (number(value), number(limit)) else {
            return Some(format!("not compared: {value} or {limit} is not a number"));
        };
        if (least && v < l) || (!least && v > l) {
            let side = if least { "below" } else { "above" };
            return Some(format!("NOT MET: {value} is {side} {limit}"));
        }
        let side = if least { "at least" } else { "at most" };
        let and = if said.is_empty() { "met: " } else { ", " };
        said.push_str(&format!("{and}{value} is {side} {limit}"));
    }
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_exact_or_refused() {
        assert_eq!(number("187.5"), Some(187_500_000_000));
        assert_eq!(number(" -0.000000001 "), Some(-1));
        assert!(number("190") > number("187.5"));
        for bad in [
            "",
            "-",
            ".5",
            "5.",
            "1,5",
            "1e3",
            "190 Wh",
            "0.0000000001",
            "--1",
        ] {
            assert_eq!(number(bad), None, "{bad}");
        }
        assert_eq!(number("1234567890123456789"), None);
    }

    #[test]
    fn a_limit_is_met_or_not_and_never_guessed() {
        let f = |v, a, b| finding(v, a, b);
        assert_eq!(f("190", None, None), None);
        assert_eq!(
            f("190", Some("187.5"), None).as_deref(),
            Some("met: 190 is at least 187.5")
        );
        assert_eq!(
            f("170", Some("187.5"), None).as_deref(),
            Some("NOT MET: 170 is below 187.5")
        );
        assert_eq!(
            f("170", Some("170"), Some("170.0")).as_deref(),
            Some("met: 170 is at least 170, 170 is at most 170.0")
        );
        assert_eq!(
            f("8", Some("1"), Some("7")).as_deref(),
            Some("NOT MET: 8 is above 7")
        );
        assert!(
            f("190 Wh", Some("1"), None)
                .unwrap()
                .starts_with("not compared")
        );
    }
}
