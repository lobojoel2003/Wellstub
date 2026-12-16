//! Small helpers: months, money rounding, name keys.

/// `2025-01` -> months since year 0, so months can be subtracted.
pub fn month_index(ym: &str) -> Option<i32> {
    let (y, m) = ym.split_once('-')?;
    let y: i32 = y.parse().ok()?;
    let m: i32 = m.get(..2).unwrap_or(m).parse().ok()?;
    (1..=12).contains(&m).then_some(y * 12 + (m - 1))
}

pub fn month_from_index(idx: i32) -> String {
    format!("{:04}-{:02}", idx.div_euclid(12), idx.rem_euclid(12) + 1)
}

pub fn add_months(ym: &str, n: i32) -> Option<String> {
    month_index(ym).map(|i| month_from_index(i + n))
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `2025-09` -> `September 2025`.
pub fn month_label(ym: &str) -> String {
    match month_index(ym) {
        Some(i) => format!(
            "{} {}",
            MONTH_NAMES[i.rem_euclid(12) as usize],
            i.div_euclid(12)
        ),
        None => ym.to_string(),
    }
}

/// `2025-09` -> `09/2025`, the way statements print it.
pub fn month_short(ym: &str) -> String {
    match ym.split_once('-') {
        Some((y, m)) => format!("{m}/{y}"),
        None => ym.to_string(),
    }
}

/// `2026-04-20` -> `04/20/2026`.
pub fn date_us(iso: &str) -> String {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() == 3 {
        format!("{}/{}/{}", parts[1], parts[2], parts[0])
    } else {
        iso.to_string()
    }
}

pub fn round2(v: f64) -> f64 {
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// `$1,234.56`, with a leading minus for negatives.
pub fn money(v: f64) -> String {
    let r = round2(v);
    let neg = r < 0.0;
    let cents = (r.abs() * 100.0).round() as u64;
    let dollars = cents / 100;
    let digits = dollars.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!(
        "{}${}.{:02}",
        if neg { "-" } else { "" },
        grouped,
        cents % 100
    )
}

pub fn pct(v: f64) -> String {
    let p = v * 100.0;
    if p.abs() < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

/// Uppercase, no punctuation, no corporate suffixes: `Sample Butte Energy, Inc.` -> `SAMPLE BUTTE ENERGY`.
/// Mirrors `operator_key` in the Python package.
pub fn operator_key(name: &str) -> String {
    const SUFFIXES: [&str; 11] = [
        "INC",
        "LLC",
        "LP",
        "LLP",
        "LTD",
        "CO",
        "CORP",
        "CORPORATION",
        "COMPANY",
        "THE",
        "PLLC",
    ];
    let cleaned: String = name
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let key = cleaned
        .split_whitespace()
        .filter(|w| !SUFFIXES.contains(w))
        .collect::<Vec<_>>()
        .join(" ");
    if key.is_empty() {
        cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        key
    }
}

/// Identity of a well within its operator: the property number, or the name if none is printed.
pub fn well_key(property_no: Option<&str>, name: Option<&str>) -> String {
    match property_no.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => format!("P:{}", p.to_uppercase()),
        None => format!(
            "N:{}",
            name.unwrap_or("UNKNOWN WELL")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_uppercase()
        ),
    }
}

pub fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn product_label(p: &str) -> &str {
    match p {
        "oil" => "oil",
        "gas" => "gas",
        "ngl" => "NGL",
        "condensate" => "condensate",
        _ => "other products",
    }
}

pub fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    Some(if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months() {
        assert_eq!(month_index("2025-01"), Some(2025 * 12));
        assert_eq!(add_months("2025-11", 3).as_deref(), Some("2026-02"));
        assert_eq!(add_months("2025-01", -1).as_deref(), Some("2024-12"));
        assert_eq!(month_index("2025-13"), None);
        assert_eq!(month_index("junk"), None);
        assert_eq!(month_label("2025-09"), "September 2025");
        assert_eq!(month_short("2025-09"), "09/2025");
        assert_eq!(date_us("2026-04-20"), "04/20/2026");
    }

    #[test]
    fn money_format() {
        assert_eq!(money(1234.5), "$1,234.50");
        assert_eq!(money(-12.404), "-$12.40");
        assert_eq!(money(0.0), "$0.00");
        assert_eq!(money(1_000_000.0), "$1,000,000.00");
        assert_eq!(money(-0.001), "$0.00");
        assert_eq!(pct(0.0123), "1.2%");
        assert_eq!(pct(0.42), "42%");
    }

    #[test]
    fn keys() {
        assert_eq!(
            operator_key("Sample Butte Energy, Inc."),
            "SAMPLE BUTTE ENERGY"
        );
        assert_eq!(
            operator_key("SAMPLE BUTTE ENERGY INC."),
            "SAMPLE BUTTE ENERGY"
        );
        assert_eq!(operator_key("The Co."), "THE CO");
        assert_eq!(well_key(Some(" 7701-002 "), Some("x")), "P:7701-002");
        assert_eq!(well_key(None, Some("Smith  1-2H")), "N:SMITH 1-2H");
        assert_eq!(well_key(Some(""), None), "N:UNKNOWN WELL");
    }

    #[test]
    fn medians() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(&mut [4.0, 1.0, 2.0, 3.0]), Some(2.5));
    }
}
