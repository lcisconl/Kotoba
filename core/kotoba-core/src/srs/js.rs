//! JavaScript numeric semantics needed for a bit-exact ts-fsrs port.
//!
//! ts-fsrs rounds with `Math.round` (ties towards +infinity, also for negative numbers) and
//! clamps with `Math.min(Math.max(v, lo), hi)` (NaN propagates). Rust's `f64::round` rounds ties
//! away from zero and `f64::max`/`f64::min` ignore NaN, so both are reimplemented here.

/// JavaScript `Math.round`: the closest integer, ties rounded towards +infinity.
pub(crate) fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// ts-fsrs `roundTo(num, decimals)`: `Math.round(num * 10 ** decimals) / 10 ** decimals`.
pub(crate) fn round_to(num: f64, decimals: i32) -> f64 {
    // 10^decimals is exact for every decimals <= 22, and powi multiplies exactly up to there.
    let factor = 10f64.powi(decimals);
    js_round(num * factor) / factor
}

/// JavaScript `Math.max(a, b)` (NaN if either is NaN).
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// JavaScript `Math.min(a, b)` (NaN if either is NaN).
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// ts-fsrs `clamp(value, min, max)`: `Math.min(Math.max(value, min), max)`.
pub(crate) fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_min(js_max(value, min), max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_round_matches_javascript() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(js_round(1.499_999_999_999_999_8), 1.0);
        assert_eq!(js_round(-0.4), 0.0);
        assert!(js_round(f64::NAN).is_nan());
        assert_eq!(js_round(f64::INFINITY), f64::INFINITY);
    }

    #[test]
    fn round_to_eight_decimals() {
        assert_eq!(round_to(1.234_567_891, 8), 1.234_567_89);
        assert_eq!(round_to(1.234_567_897, 8), 1.234_567_9);
        assert_eq!(round_to(1.0, 8), 1.0);
    }

    #[test]
    fn clamp_propagates_nan() {
        assert_eq!(clamp(5.0, 1.0, 10.0), 5.0);
        assert_eq!(clamp(-5.0, 1.0, 10.0), 1.0);
        assert_eq!(clamp(50.0, 1.0, 10.0), 10.0);
        assert!(clamp(f64::NAN, 1.0, 10.0).is_nan());
    }
}
