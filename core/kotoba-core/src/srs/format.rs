//! Chinese interval labels for the rating buttons (Expo `src/utils/time.ts` `formatIntervalZh`).

use super::js::js_round;

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;

/// Compact Chinese duration for review intervals: "1分钟", "10分钟", "3小时", "4天", "2.5个月",
/// "1.2年". Negative durations count as 0; anything under an hour shows at least "1分钟".
/// Months are 30 days and years 365 days; below 10 they keep one decimal.
pub fn format_interval_zh(ms: i64) -> String {
    let v = (ms.max(0)) as f64;
    if v < HOUR {
        let minutes = js_round(v / MINUTE).max(1.0);
        return format!("{}分钟", fmt_number(minutes));
    }
    if v < DAY {
        return format!("{}小时", fmt_number(js_round(v / HOUR)));
    }
    let days = v / DAY;
    if days < 30.0 {
        return format!("{}天", fmt_number(js_round(days)));
    }
    if days < 365.0 {
        let months = days / 30.0;
        return format!("{}个月", fmt_number(one_decimal_below_ten(months)));
    }
    let years = days / 365.0;
    format!("{}年", fmt_number(one_decimal_below_ten(years)))
}

/// `x < 10 ? Math.round(x * 10) / 10 : Math.round(x)`.
fn one_decimal_below_ten(x: f64) -> f64 {
    if x < 10.0 {
        js_round(x * 10.0) / 10.0
    } else {
        js_round(x)
    }
}

/// JavaScript number-to-string for the values above: integers without ".0", otherwise the
/// shortest round-trip form (Rust's `Display` matches JS for these magnitudes).
fn fmt_number(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    const H: i64 = 60 * MIN;
    const D: i64 = 24 * H;

    #[test]
    fn labels() {
        assert_eq!(format_interval_zh(-5), "1分钟");
        assert_eq!(format_interval_zh(0), "1分钟");
        assert_eq!(format_interval_zh(MIN), "1分钟");
        assert_eq!(format_interval_zh(330_000), "6分钟"); // 5.5 rounds half up
        assert_eq!(format_interval_zh(10 * MIN), "10分钟");
        assert_eq!(format_interval_zh(H - 1), "60分钟");
        assert_eq!(format_interval_zh(H), "1小时");
        assert_eq!(format_interval_zh(23 * H + 40 * MIN), "24小时");
        assert_eq!(format_interval_zh(D), "1天");
        assert_eq!(format_interval_zh(2 * D + 10 * MIN), "2天");
        assert_eq!(format_interval_zh(29 * D), "29天");
        assert_eq!(format_interval_zh(30 * D), "1个月");
        assert_eq!(format_interval_zh(75 * D), "2.5个月");
        assert_eq!(format_interval_zh(300 * D), "10个月");
        assert_eq!(format_interval_zh(365 * D), "1年");
        assert_eq!(format_interval_zh(438 * D), "1.2年");
        assert_eq!(format_interval_zh(36500 * D), "100年");
    }
}
