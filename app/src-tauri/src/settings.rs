//! User-adjustable thresholds for the flag rules.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{AppError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Flag when an operator's deduction share rises this many percentage points in one month.
    pub deduction_jump_points: f64,
    /// Flag the first month deductions take at least this share of gross (percent), then every +10.
    pub deduction_alert_share: f64,
    /// Flag when the deduction share is this many points above its low of the past 12 months.
    pub deduction_creep_points: f64,
    /// Dollars a check may differ from its statement lines (or deposit) before it is flagged.
    pub check_tolerance: f64,
    /// Percent a statement's own arithmetic may be off before it is flagged.
    pub math_tolerance_pct: f64,
    /// Flag a well paid this many percent below the operator's other wells for the same product and month.
    pub price_outlier_pct: f64,
    /// Dollars a 1099 may differ from the year's statements.
    pub tax1099_tolerance: f64,
    /// Months a well may go unpaid at the end of the record before it is flagged.
    pub stopped_after_months: i32,
    /// Your name, used to sign questions to operators.
    pub owner_name: String,
    /// `system`, `light` or `dark`.
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            deduction_jump_points: 8.0,
            deduction_alert_share: 30.0,
            deduction_creep_points: 10.0,
            check_tolerance: 0.05,
            math_tolerance_pct: 1.0,
            price_outlier_pct: 25.0,
            tax1099_tolerance: 1.0,
            stopped_after_months: 3,
            owner_name: String::new(),
            theme: "system".into(),
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        let checks = [
            (self.deduction_jump_points, "Deduction jump"),
            (self.deduction_alert_share, "Deduction alert level"),
            (self.deduction_creep_points, "Deduction creep"),
            (self.check_tolerance, "Check tolerance"),
            (self.math_tolerance_pct, "Arithmetic tolerance"),
            (self.price_outlier_pct, "Price gap"),
            (self.tax1099_tolerance, "1099 tolerance"),
        ];
        for (v, name) in checks {
            if !v.is_finite() || v < 0.0 {
                return Err(AppError::Invalid(format!(
                    "{name} must be zero or a positive number."
                )));
            }
        }
        if self.deduction_alert_share > 100.0 || self.price_outlier_pct > 100.0 {
            return Err(AppError::Invalid("Percentages must be 100 or less.".into()));
        }
        if !(1..=24).contains(&self.stopped_after_months) {
            return Err(AppError::Invalid(
                "Months before a well counts as stopped must be between 1 and 24.".into(),
            ));
        }
        if !["system", "light", "dark"].contains(&self.theme.as_str()) {
            return Err(AppError::Invalid(
                "Theme must be system, light or dark.".into(),
            ));
        }
        Ok(())
    }
}

pub fn load(conn: &Connection) -> Result<Settings> {
    Ok(match db::get_setting(conn, "settings")? {
        Some(json) => serde_json::from_str(&json).unwrap_or_default(),
        None => Settings::default(),
    })
}

pub fn save(conn: &Connection, s: &Settings) -> Result<()> {
    s.validate()?;
    db::set_setting(conn, "settings", &serde_json::to_string(s)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_and_validation() {
        let conn = db::open_in_memory().unwrap();
        assert_eq!(load(&conn).unwrap(), Settings::default());
        let s = Settings {
            owner_name: "Nordby Family Minerals".into(),
            deduction_jump_points: 5.0,
            ..Settings::default()
        };
        save(&conn, &s).unwrap();
        assert_eq!(load(&conn).unwrap(), s);
        let bad = Settings {
            check_tolerance: -1.0,
            ..Settings::default()
        };
        assert!(save(&conn, &bad).is_err());
        let bad = Settings {
            theme: "neon".into(),
            ..Settings::default()
        };
        assert!(bad.validate().is_err());
        let bad = Settings {
            stopped_after_months: 0,
            ..Settings::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn partial_json_uses_defaults() {
        let s: Settings = serde_json::from_str(r#"{"owner_name":"X"}"#).unwrap();
        assert_eq!(s.owner_name, "X");
        assert_eq!(s.check_tolerance, 0.05);
    }
}
