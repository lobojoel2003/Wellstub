//! Read models for the app's screens.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::analysis::rule_label;
use crate::error::{AppError, Result};
use crate::settings::Settings;
use crate::util::{add_months, now_iso, operator_key, round2};

// ------------------------------------------------------------------ overview

#[derive(Debug, Clone, Serialize, Default)]
pub struct Totals {
    pub gross: f64,
    pub taxes: f64,
    pub deductions: f64,
    pub net: f64,
    pub deduction_share: Option<f64>,
}

impl Totals {
    fn add(&mut self, g: f64, t: f64, d: f64, n: f64) {
        self.gross += g;
        self.taxes += t;
        self.deductions += d;
        self.net += n;
    }

    fn finish(mut self) -> Self {
        self.gross = round2(self.gross);
        self.taxes = round2(self.taxes);
        self.deductions = round2(self.deductions);
        self.net = round2(self.net);
        self.deduction_share = (self.gross > 0.0).then(|| self.deductions / self.gross);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthTotals {
    pub month: String,
    pub gross: f64,
    pub taxes: f64,
    pub deductions: f64,
    pub net: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharePoint {
    pub month: String,
    pub gross: f64,
    pub deductions: f64,
    pub share: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperatorSeries {
    pub operator_id: i64,
    pub name: String,
    pub points: Vec<SharePoint>,
    pub net: f64,
    pub latest_share: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct FlagCounts {
    pub high: i64,
    pub medium: i64,
    pub low: i64,
    pub open: i64,
    pub asked: i64,
    pub resolved: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Counts {
    pub operators: i64,
    pub wells: i64,
    pub statements: i64,
    pub sources: i64,
    pub tax_forms: i64,
    pub deposits: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub has_data: bool,
    pub first_month: Option<String>,
    pub latest_month: Option<String>,
    pub totals: Totals,
    pub trailing: Totals,
    pub prior: Totals,
    pub monthly: Vec<MonthTotals>,
    pub operators: Vec<OperatorSeries>,
    pub flag_counts: FlagCounts,
    pub top_flags: Vec<FlagRow>,
    pub counts: Counts,
}

fn count(conn: &Connection, sql: &str) -> Result<i64> {
    Ok(conn.query_row(sql, [], |r| r.get(0))?)
}

pub fn overview(conn: &Connection) -> Result<Overview> {
    let mut by_op_month: BTreeMap<(i64, String), (f64, f64, f64, f64)> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT s.operator_id, l.prod_month,
                SUM(COALESCE(l.owner_gross,0)), SUM(COALESCE(l.owner_taxes,0)),
                SUM(COALESCE(l.owner_deductions,0)), SUM(COALESCE(l.owner_net,0))
         FROM lines l JOIN statements s ON s.id = l.statement_id
         GROUP BY s.operator_id, l.prod_month",
    )?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, f64>(3)?,
            r.get::<_, f64>(4)?,
            r.get::<_, f64>(5)?,
        ))
    })? {
        let (op, m, g, t, d, n) = row?;
        by_op_month.insert((op, m), (g, t, d, n));
    }

    let mut monthly: BTreeMap<String, Totals> = BTreeMap::new();
    let mut totals = Totals::default();
    for ((_, m), (g, t, d, n)) in &by_op_month {
        monthly.entry(m.clone()).or_default().add(*g, *t, *d, *n);
        totals.add(*g, *t, *d, *n);
    }
    let first_month = monthly.keys().next().cloned();
    let latest_month = monthly.keys().next_back().cloned();

    let mut trailing = Totals::default();
    let mut prior = Totals::default();
    if let Some(latest) = &latest_month {
        let t_start = add_months(latest, -11).unwrap_or_default();
        let p_start = add_months(latest, -23).unwrap_or_default();
        for (m, t) in &monthly {
            if m.as_str() >= t_start.as_str() {
                trailing.add(t.gross, t.taxes, t.deductions, t.net);
            } else if m.as_str() >= p_start.as_str() {
                prior.add(t.gross, t.taxes, t.deductions, t.net);
            }
        }
    }

    let names: HashMap<i64, String> = conn
        .prepare("SELECT id, name FROM operators")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut series: BTreeMap<i64, OperatorSeries> = BTreeMap::new();
    for ((op, m), (g, _t, d, n)) in &by_op_month {
        let s = series.entry(*op).or_insert_with(|| OperatorSeries {
            operator_id: *op,
            name: names.get(op).cloned().unwrap_or_default(),
            points: vec![],
            net: 0.0,
            latest_share: None,
        });
        s.net += n;
        s.points.push(SharePoint {
            month: m.clone(),
            gross: round2(*g),
            deductions: round2(*d),
            share: (*g > 1.0).then(|| d / g),
        });
    }
    let mut operators: Vec<OperatorSeries> = series
        .into_values()
        .map(|mut s| {
            s.net = round2(s.net);
            s.latest_share = s.points.iter().rev().find_map(|p| p.share);
            s
        })
        .collect();
    operators.sort_by(|a, b| {
        b.net
            .partial_cmp(&a.net)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut flag_counts = FlagCounts::default();
    let mut stmt = conn.prepare(
        "SELECT severity, status, COUNT(*) FROM flags WHERE active = 1 GROUP BY severity, status",
    )?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (sev, status, n) = row?;
        match status.as_str() {
            "open" => flag_counts.open += n,
            "asked" => flag_counts.asked += n,
            "resolved" => flag_counts.resolved += n,
            _ => {}
        }
        if status == "open" || status == "asked" {
            match sev.as_str() {
                "high" => flag_counts.high += n,
                "medium" => flag_counts.medium += n,
                _ => flag_counts.low += n,
            }
        }
    }
    let mut top_flags: Vec<FlagRow> = flags(conn, false)?
        .into_iter()
        .filter(|f| f.status == "open")
        .collect();
    top_flags.truncate(5);

    let counts = Counts {
        operators: count(
            conn,
            "SELECT COUNT(*) FROM operators WHERE id IN (SELECT operator_id FROM statements)",
        )?,
        wells: count(conn, "SELECT COUNT(*) FROM wells")?,
        statements: count(conn, "SELECT COUNT(*) FROM statements")?,
        sources: count(conn, "SELECT COUNT(*) FROM sources")?,
        tax_forms: count(conn, "SELECT COUNT(*) FROM tax_forms")?,
        deposits: count(conn, "SELECT COUNT(*) FROM deposits")?,
    };

    Ok(Overview {
        has_data: counts.sources > 0,
        first_month,
        latest_month,
        totals: totals.finish(),
        trailing: trailing.finish(),
        prior: prior.finish(),
        monthly: monthly
            .into_iter()
            .map(|(month, t)| {
                let t = t.finish();
                MonthTotals {
                    month,
                    gross: t.gross,
                    taxes: t.taxes,
                    deductions: t.deductions,
                    net: t.net,
                }
            })
            .collect(),
        operators,
        flag_counts,
        top_flags,
        counts,
    })
}

// ------------------------------------------------------------------ flags

#[derive(Debug, Clone, Serialize)]
pub struct FlagRow {
    pub id: i64,
    pub rule: String,
    pub rule_label: String,
    pub severity: String,
    pub status: String,
    pub active: bool,
    pub operator_id: Option<i64>,
    pub operator_name: Option<String>,
    pub operator_email: Option<String>,
    pub well_id: Option<i64>,
    pub well_name: Option<String>,
    pub statement_id: Option<i64>,
    pub check_no: Option<String>,
    pub period: Option<String>,
    pub title: String,
    pub detail: String,
    pub question: String,
    pub evidence: Value,
    pub note: Option<String>,
    pub first_seen: String,
    pub updated_at: String,
}

pub fn flags(conn: &Connection, include_inactive: bool) -> Result<Vec<FlagRow>> {
    let sql = format!(
        "SELECT f.id, f.rule, f.severity, f.status, f.active, f.operator_id, o.name, o.contact_email,
                f.well_id, w.name, f.statement_id, s.check_no, f.period, f.title, f.detail,
                f.question, f.evidence, f.note, f.first_seen, f.updated_at
         FROM flags f
         LEFT JOIN operators o ON o.id = f.operator_id
         LEFT JOIN wells w ON w.id = f.well_id
         LEFT JOIN statements s ON s.id = f.statement_id
         {}
         ORDER BY CASE f.status WHEN 'open' THEN 0 WHEN 'asked' THEN 1 WHEN 'resolved' THEN 2 ELSE 3 END,
                  CASE f.severity WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END,
                  f.period DESC, f.id",
        if include_inactive {
            ""
        } else {
            "WHERE f.active = 1"
        }
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], |r| {
            let rule: String = r.get(1)?;
            let evidence: String = r.get(16)?;
            Ok(FlagRow {
                id: r.get(0)?,
                rule_label: rule_label(&rule).to_string(),
                rule,
                severity: r.get(2)?,
                status: r.get(3)?,
                active: r.get::<_, i64>(4)? == 1,
                operator_id: r.get(5)?,
                operator_name: r.get(6)?,
                operator_email: r.get(7)?,
                well_id: r.get(8)?,
                well_name: r.get(9)?,
                statement_id: r.get(10)?,
                check_no: r.get(11)?,
                period: r.get(12)?,
                title: r.get(13)?,
                detail: r.get(14)?,
                question: r.get(15)?,
                evidence: serde_json::from_str(&evidence).unwrap_or(Value::Null),
                note: r.get(17)?,
                first_seen: r.get(18)?,
                updated_at: r.get(19)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn update_flag(conn: &Connection, id: i64, status: &str, note: Option<&str>) -> Result<()> {
    if !["open", "asked", "resolved", "dismissed"].contains(&status) {
        return Err(AppError::Invalid(format!(
            "Unknown flag status '{status}'."
        )));
    }
    let n = conn.execute(
        "UPDATE flags SET status = ?2, note = ?3, updated_at = ?4 WHERE id = ?1",
        params![
            id,
            status,
            note.map(str::trim).filter(|s| !s.is_empty()),
            now_iso()
        ],
    )?;
    if n == 0 {
        return Err(AppError::NotFound(format!("Flag {id} not found.")));
    }
    Ok(())
}

// ------------------------------------------------------------------ wells

#[derive(Debug, Clone, Serialize)]
pub struct WellSummary {
    pub id: i64,
    pub operator_id: i64,
    pub operator_name: String,
    pub property_no: Option<String>,
    pub name: String,
    pub county: Option<String>,
    pub state: Option<String>,
    pub api_no: Option<String>,
    pub first_month: Option<String>,
    pub last_month: Option<String>,
    pub months: i64,
    pub products: Vec<String>,
    pub latest_decimal: Option<f64>,
    pub gross: f64,
    pub taxes: f64,
    pub deductions: f64,
    pub net: f64,
    pub deduction_share: Option<f64>,
    pub open_flags: i64,
    pub net_by_month: Vec<f64>,
}

fn well_summaries(conn: &Connection, only: Option<i64>) -> Result<Vec<WellSummary>> {
    let mut stmt = conn.prepare(
        "SELECT w.id, w.operator_id, o.name, w.property_no, w.name, w.county, w.state, w.api_no,
                MIN(l.prod_month), MAX(l.prod_month), COUNT(DISTINCT l.prod_month),
                GROUP_CONCAT(DISTINCT l.product),
                SUM(COALESCE(l.owner_gross,0)), SUM(COALESCE(l.owner_taxes,0)),
                SUM(COALESCE(l.owner_deductions,0)), SUM(COALESCE(l.owner_net,0)),
                (SELECT COUNT(*) FROM flags f WHERE f.well_id = w.id AND f.active = 1
                    AND f.status IN ('open','asked')),
                (SELECT l2.decimal FROM lines l2 WHERE l2.well_id = w.id AND l2.decimal IS NOT NULL
                    ORDER BY l2.prod_month DESC, COALESCE(l2.owner_gross,0) DESC LIMIT 1)
         FROM wells w JOIN operators o ON o.id = w.operator_id
         JOIN lines l ON l.well_id = w.id
         WHERE (?1 IS NULL OR w.id = ?1)
         GROUP BY w.id
         ORDER BY o.name, w.name",
    )?;
    let mut wells = stmt
        .query_map([only], |r| {
            let products: Option<String> = r.get(11)?;
            let gross: f64 = r.get(12)?;
            let deductions: f64 = r.get(14)?;
            Ok(WellSummary {
                id: r.get(0)?,
                operator_id: r.get(1)?,
                operator_name: r.get(2)?,
                property_no: r.get(3)?,
                name: r.get(4)?,
                county: r.get(5)?,
                state: r.get(6)?,
                api_no: r.get(7)?,
                first_month: r.get(8)?,
                last_month: r.get(9)?,
                months: r.get(10)?,
                products: products
                    .map(|s| s.split(',').map(String::from).collect())
                    .unwrap_or_default(),
                gross: round2(gross),
                taxes: round2(r.get(13)?),
                deductions: round2(deductions),
                net: round2(r.get(15)?),
                deduction_share: (gross > 0.0).then(|| deductions / gross),
                open_flags: r.get(16)?,
                latest_decimal: r.get(17)?,
                net_by_month: vec![],
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    // Monthly net for sparklines, aligned to each well's own first..last month.
    let mut stmt = conn.prepare(
        "SELECT prod_month, SUM(COALESCE(owner_net,0)) FROM lines WHERE well_id = ?1
         GROUP BY prod_month ORDER BY prod_month",
    )?;
    for w in &mut wells {
        let points: Vec<(String, f64)> = stmt
            .query_map([w.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let map: HashMap<String, f64> = points.into_iter().collect();
        if let (Some(first), Some(last)) = (&w.first_month, &w.last_month) {
            let mut m = first.clone();
            let mut guard = 0;
            while m.as_str() <= last.as_str() && guard < 600 {
                w.net_by_month.push(round2(*map.get(&m).unwrap_or(&0.0)));
                m = add_months(&m, 1).unwrap_or_else(|| "9999-12".into());
                guard += 1;
            }
        }
    }
    Ok(wells)
}

pub fn wells(conn: &Connection) -> Result<Vec<WellSummary>> {
    well_summaries(conn, None)
}

#[derive(Debug, Clone, Serialize)]
pub struct WellMonth {
    pub month: String,
    pub gross: f64,
    pub taxes: f64,
    pub deductions: f64,
    pub net: f64,
    pub deduction_share: Option<f64>,
    pub decimal: Option<f64>,
    pub oil_volume: f64,
    pub gas_volume: f64,
    pub ngl_volume: f64,
    pub oil_price: Option<f64>,
    pub gas_price: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerRow {
    pub line_id: i64,
    pub statement_id: i64,
    pub check_no: Option<String>,
    pub check_date: Option<String>,
    pub month: String,
    pub product: String,
    pub interest_type: String,
    pub decimal: Option<f64>,
    pub volume: Option<f64>,
    pub unit: Option<String>,
    pub price: Option<f64>,
    pub gross_value: Option<f64>,
    pub owner_gross: Option<f64>,
    pub taxes: Option<f64>,
    pub deductions: Option<f64>,
    pub net: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryTotal {
    pub kind: String,
    pub category: String,
    pub label: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WellDetail {
    pub well: WellSummary,
    pub months: Vec<WellMonth>,
    pub rows: Vec<LedgerRow>,
    pub charges: Vec<CategoryTotal>,
    pub flags: Vec<FlagRow>,
}

pub fn well_detail(conn: &Connection, id: i64) -> Result<WellDetail> {
    let well = well_summaries(conn, Some(id))?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound(format!("Well {id} not found.")))?;
    let mut stmt = conn.prepare(
        "SELECT l.id, l.statement_id, s.check_no, s.check_date, l.prod_month, l.product,
                l.interest_type, l.decimal, l.volume, l.unit, l.price, l.gross_value,
                l.owner_gross, l.owner_taxes, l.owner_deductions, l.owner_net
         FROM lines l JOIN statements s ON s.id = l.statement_id
         WHERE l.well_id = ?1
         ORDER BY l.prod_month DESC, l.product, s.check_date DESC",
    )?;
    let rows = stmt
        .query_map([id], |r| {
            Ok(LedgerRow {
                line_id: r.get(0)?,
                statement_id: r.get(1)?,
                check_no: r.get(2)?,
                check_date: r.get(3)?,
                month: r.get(4)?,
                product: r.get(5)?,
                interest_type: r.get(6)?,
                decimal: r.get(7)?,
                volume: r.get(8)?,
                unit: r.get(9)?,
                price: r.get(10)?,
                gross_value: r.get(11)?,
                owner_gross: r.get(12)?,
                taxes: r.get(13)?,
                deductions: r.get(14)?,
                net: r.get(15)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut months: BTreeMap<String, WellMonth> = BTreeMap::new();
    let mut price_acc: HashMap<(String, String), (f64, f64)> = HashMap::new();
    let mut best: HashMap<String, f64> = HashMap::new();
    for r in &rows {
        let m = months.entry(r.month.clone()).or_insert_with(|| WellMonth {
            month: r.month.clone(),
            gross: 0.0,
            taxes: 0.0,
            deductions: 0.0,
            net: 0.0,
            deduction_share: None,
            decimal: None,
            oil_volume: 0.0,
            gas_volume: 0.0,
            ngl_volume: 0.0,
            oil_price: None,
            gas_price: None,
        });
        let og = r.owner_gross.unwrap_or(0.0);
        m.gross += og;
        m.taxes += r.taxes.unwrap_or(0.0);
        m.deductions += r.deductions.unwrap_or(0.0);
        m.net += r.net.unwrap_or(0.0);
        let vol = r.volume.unwrap_or(0.0);
        match r.product.as_str() {
            "oil" | "condensate" => m.oil_volume += vol,
            "gas" => m.gas_volume += vol,
            "ngl" => m.ngl_volume += vol,
            _ => {}
        }
        if r.decimal.is_some() && og >= *best.get(&r.month).unwrap_or(&f64::MIN) {
            best.insert(r.month.clone(), og);
            m.decimal = r.decimal;
        }
        if let (Some(gv), Some(v)) = (r.gross_value, r.volume) {
            if v > 0.0 {
                let e = price_acc
                    .entry((r.month.clone(), r.product.clone()))
                    .or_default();
                e.0 += gv;
                e.1 += v;
            }
        }
    }
    let months: Vec<WellMonth> = months
        .into_values()
        .map(|mut m| {
            m.gross = round2(m.gross);
            m.taxes = round2(m.taxes);
            m.deductions = round2(m.deductions);
            m.net = round2(m.net);
            m.deduction_share = (m.gross > 0.0).then(|| m.deductions / m.gross);
            let price = |p: &str| {
                price_acc
                    .get(&(m.month.clone(), p.to_string()))
                    .filter(|(_, v)| *v > 0.0)
                    .map(|(g, v)| g / v)
            };
            m.oil_price = price("oil");
            m.gas_price = price("gas");
            m
        })
        .collect();

    let mut stmt = conn.prepare(
        "SELECT c.kind, c.category, MIN(c.label), SUM(c.amount)
         FROM charges c JOIN lines l ON l.id = c.line_id
         WHERE l.well_id = ?1 GROUP BY c.kind, c.category ORDER BY c.kind DESC, SUM(c.amount) DESC",
    )?;
    let charges = stmt
        .query_map([id], |r| {
            Ok(CategoryTotal {
                kind: r.get(0)?,
                category: r.get(1)?,
                label: r.get(2)?,
                amount: round2(r.get(3)?),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let flags = flags(conn, false)?
        .into_iter()
        .filter(|f| f.well_id == Some(id))
        .collect();
    Ok(WellDetail {
        well,
        months,
        rows,
        charges,
        flags,
    })
}

// ------------------------------------------------------------------ statements

#[derive(Debug, Clone, Serialize)]
pub struct StatementSummary {
    pub id: i64,
    pub operator_id: i64,
    pub operator_name: String,
    pub owner_name: Option<String>,
    pub owner_no: Option<String>,
    pub check_no: Option<String>,
    pub check_date: Option<String>,
    pub check_amount: Option<f64>,
    pub lines_total: f64,
    pub gross: f64,
    pub deductions: f64,
    pub taxes: f64,
    pub difference: Option<f64>,
    pub line_count: i64,
    pub well_count: i64,
    pub first_month: Option<String>,
    pub last_month: Option<String>,
    pub source_id: i64,
    pub source_file: String,
    pub parser_name: String,
    pub deposit_date: Option<String>,
    pub deposit_amount: Option<f64>,
    pub open_flags: i64,
}

fn statement_summaries(conn: &Connection, only: Option<i64>) -> Result<Vec<StatementSummary>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.operator_id, o.name, s.owner_name, s.owner_no, s.check_no, s.check_date,
                s.check_amount, COALESCE(SUM(l.owner_net),0), COALESCE(SUM(l.owner_gross),0),
                COALESCE(SUM(l.owner_deductions),0), COALESCE(SUM(l.owner_taxes),0),
                COUNT(l.id), COUNT(DISTINCT l.well_id), MIN(l.prod_month), MAX(l.prod_month),
                src.id, src.file_name, src.parser_name,
                (SELECT COUNT(*) FROM flags f WHERE f.statement_id = s.id AND f.active = 1
                    AND f.status IN ('open','asked'))
         FROM statements s
         JOIN operators o ON o.id = s.operator_id
         JOIN sources src ON src.id = s.source_id
         LEFT JOIN lines l ON l.statement_id = s.id
         WHERE (?1 IS NULL OR s.id = ?1)
         GROUP BY s.id
         ORDER BY s.check_date DESC, o.name",
    )?;
    let mut list = stmt
        .query_map([only], |r| {
            let amount: Option<f64> = r.get(7)?;
            let total: f64 = r.get(8)?;
            Ok(StatementSummary {
                id: r.get(0)?,
                operator_id: r.get(1)?,
                operator_name: r.get(2)?,
                owner_name: r.get(3)?,
                owner_no: r.get(4)?,
                check_no: r.get(5)?,
                check_date: r.get(6)?,
                check_amount: amount,
                lines_total: round2(total),
                gross: round2(r.get(9)?),
                deductions: round2(r.get(10)?),
                taxes: round2(r.get(11)?),
                difference: amount.map(|a| round2(total - a)),
                line_count: r.get(12)?,
                well_count: r.get(13)?,
                first_month: r.get(14)?,
                last_month: r.get(15)?,
                source_id: r.get(16)?,
                source_file: r.get(17)?,
                parser_name: r.get(18)?,
                deposit_date: None,
                deposit_amount: None,
                open_flags: r.get(19)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut deposits: HashMap<String, (String, f64)> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT check_no, date, amount FROM deposits WHERE check_no IS NOT NULL")?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
        ))
    })? {
        let (no, date, amount) = row?;
        deposits.insert(no.trim_start_matches('0').to_uppercase(), (date, amount));
    }
    for s in &mut list {
        if let Some(no) = &s.check_no {
            if let Some((date, amount)) = deposits.get(&no.trim_start_matches('0').to_uppercase()) {
                s.deposit_date = Some(date.clone());
                s.deposit_amount = Some(*amount);
            }
        }
    }
    Ok(list)
}

pub fn statements(conn: &Connection) -> Result<Vec<StatementSummary>> {
    statement_summaries(conn, None)
}

#[derive(Debug, Clone, Serialize)]
pub struct ChargeItem {
    pub kind: String,
    pub category: String,
    pub label: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatementLine {
    pub id: i64,
    pub well_id: i64,
    pub well_name: String,
    pub property_no: Option<String>,
    pub month: String,
    pub product: String,
    pub interest_type: String,
    pub decimal: Option<f64>,
    pub volume: Option<f64>,
    pub unit: Option<String>,
    pub price: Option<f64>,
    pub gross_value: Option<f64>,
    pub owner_gross: Option<f64>,
    pub taxes: Option<f64>,
    pub deductions: Option<f64>,
    pub net: Option<f64>,
    pub page: Option<i64>,
    pub charges: Vec<ChargeItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatementDetail {
    pub summary: StatementSummary,
    pub lines: Vec<StatementLine>,
    pub flags: Vec<FlagRow>,
}

pub fn statement_detail(conn: &Connection, id: i64) -> Result<StatementDetail> {
    let summary = statement_summaries(conn, Some(id))?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound(format!("Statement {id} not found.")))?;
    let mut stmt = conn.prepare(
        "SELECT l.id, l.well_id, w.name, w.property_no, l.prod_month, l.product, l.interest_type,
                l.decimal, l.volume, l.unit, l.price, l.gross_value, l.owner_gross, l.owner_taxes,
                l.owner_deductions, l.owner_net, l.page
         FROM lines l JOIN wells w ON w.id = l.well_id
         WHERE l.statement_id = ?1 ORDER BY l.id",
    )?;
    let mut lines = stmt
        .query_map([id], |r| {
            Ok(StatementLine {
                id: r.get(0)?,
                well_id: r.get(1)?,
                well_name: r.get(2)?,
                property_no: r.get(3)?,
                month: r.get(4)?,
                product: r.get(5)?,
                interest_type: r.get(6)?,
                decimal: r.get(7)?,
                volume: r.get(8)?,
                unit: r.get(9)?,
                price: r.get(10)?,
                gross_value: r.get(11)?,
                owner_gross: r.get(12)?,
                taxes: r.get(13)?,
                deductions: r.get(14)?,
                net: r.get(15)?,
                page: r.get(16)?,
                charges: vec![],
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut stmt = conn.prepare(
        "SELECT kind, category, label, amount FROM charges WHERE line_id = ?1 ORDER BY kind DESC, id",
    )?;
    for line in &mut lines {
        line.charges = stmt
            .query_map([line.id], |r| {
                Ok(ChargeItem {
                    kind: r.get(0)?,
                    category: r.get(1)?,
                    label: r.get(2)?,
                    amount: r.get(3)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
    }
    let flags = flags(conn, false)?
        .into_iter()
        .filter(|f| f.statement_id == Some(id))
        .collect();
    Ok(StatementDetail {
        summary,
        lines,
        flags,
    })
}

// ------------------------------------------------------------------ taxes

#[derive(Debug, Clone, Serialize)]
pub struct TaxYearRow {
    pub operator_id: i64,
    pub operator_name: String,
    pub tax_year: i64,
    pub form: Option<String>,
    pub reported: Option<f64>,
    pub federal_withheld: Option<f64>,
    pub state_withheld: Option<f64>,
    pub ledger_gross: f64,
    pub ledger_taxes: f64,
    pub ledger_deductions: f64,
    pub ledger_net: f64,
    pub statements: i64,
    pub difference: Option<f64>,
    /// `match`, `mismatch`, `no_form` or `no_statements`.
    pub status: String,
    /// Which ledger figure the 1099 matched: `gross`, `after_deductions` or `net`.
    pub matched_basis: Option<String>,
}

pub fn tax_years(conn: &Connection, settings: &Settings) -> Result<Vec<TaxYearRow>> {
    // gross, taxes, deductions, net, statements
    type YearTotals = (f64, f64, f64, f64, i64);
    let mut ledger: BTreeMap<(i64, i64), YearTotals> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT s.operator_id, CAST(substr(s.check_date, 1, 4) AS INTEGER),
                SUM(COALESCE(l.owner_gross,0)), SUM(COALESCE(l.owner_taxes,0)),
                SUM(COALESCE(l.owner_deductions,0)), SUM(COALESCE(l.owner_net,0)),
                COUNT(DISTINCT s.id)
         FROM statements s JOIN lines l ON l.statement_id = s.id
         WHERE s.check_date IS NOT NULL
         GROUP BY 1, 2",
    )?;
    for row in stmt.query_map([], |r| {
        Ok((
            (r.get::<_, i64>(0)?, r.get::<_, i64>(1)?),
            (
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, i64>(6)?,
            ),
        ))
    })? {
        let (k, v) = row?;
        ledger.insert(k, v);
    }
    type Form = (String, f64, Option<f64>, Option<f64>);
    let mut forms: BTreeMap<(i64, i64), Form> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT operator_id, tax_year, form, royalties, federal_withheld, state_withheld FROM tax_forms",
    )?;
    for row in stmt.query_map([], |r| {
        Ok((
            (r.get::<_, i64>(0)?, r.get::<_, i64>(1)?),
            (r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?),
        ))
    })? {
        let (k, v) = row?;
        forms.insert(k, v);
    }
    let names: HashMap<i64, String> = conn
        .prepare("SELECT id, name FROM operators")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;

    let mut keys: Vec<(i64, i64)> = ledger.keys().chain(forms.keys()).cloned().collect();
    keys.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    keys.dedup();
    let tol = settings.tax1099_tolerance;
    let mut out = vec![];
    for (op, year) in keys {
        let (g, t, d, n, count) = ledger.get(&(op, year)).cloned().unwrap_or_default();
        let form = forms.get(&(op, year));
        let (status, basis, diff) = match form {
            None => ("no_form", None, None),
            Some(_) if count == 0 => ("no_statements", None, None),
            Some((_, r, ..)) => {
                let basis = [("gross", g), ("after_deductions", g - d), ("net", n)]
                    .into_iter()
                    .find(|(_, v)| (r - v).abs() <= tol)
                    .map(|(b, _)| b.to_string());
                match basis {
                    Some(b) => ("match", Some(b), Some(round2(r - g))),
                    None => ("mismatch", None, Some(round2(r - g))),
                }
            }
        };
        out.push(TaxYearRow {
            operator_id: op,
            operator_name: names.get(&op).cloned().unwrap_or_default(),
            tax_year: year,
            form: form.map(|f| f.0.clone()),
            reported: form.map(|f| f.1),
            federal_withheld: form.and_then(|f| f.2),
            state_withheld: form.and_then(|f| f.3),
            ledger_gross: round2(g),
            ledger_taxes: round2(t),
            ledger_deductions: round2(d),
            ledger_net: round2(n),
            statements: count,
            difference: diff,
            status: status.into(),
            matched_basis: basis,
        });
    }
    Ok(out)
}

// ------------------------------------------------------------------ operators

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OperatorRow {
    pub id: i64,
    pub name: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub address: Option<String>,
    pub owner_no: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub statements: i64,
    #[serde(default)]
    pub wells: i64,
    #[serde(default)]
    pub first_check: Option<String>,
    #[serde(default)]
    pub last_check: Option<String>,
    #[serde(default)]
    pub net: f64,
    #[serde(default)]
    pub open_flags: i64,
}

pub fn operators(conn: &Connection) -> Result<Vec<OperatorRow>> {
    let mut stmt = conn.prepare(
        "SELECT o.id, o.name, o.contact_name, o.contact_email, o.contact_phone, o.address,
                o.owner_no, o.notes,
                (SELECT COUNT(*) FROM statements s WHERE s.operator_id = o.id),
                (SELECT COUNT(*) FROM wells w WHERE w.operator_id = o.id),
                (SELECT MIN(check_date) FROM statements s WHERE s.operator_id = o.id),
                (SELECT MAX(check_date) FROM statements s WHERE s.operator_id = o.id),
                (SELECT COALESCE(SUM(l.owner_net),0) FROM lines l JOIN statements s ON s.id = l.statement_id
                    WHERE s.operator_id = o.id),
                (SELECT COUNT(*) FROM flags f WHERE f.operator_id = o.id AND f.active = 1
                    AND f.status IN ('open','asked'))
         FROM operators o ORDER BY o.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(OperatorRow {
                id: r.get(0)?,
                name: r.get(1)?,
                contact_name: r.get(2)?,
                contact_email: r.get(3)?,
                contact_phone: r.get(4)?,
                address: r.get(5)?,
                owner_no: r.get(6)?,
                notes: r.get(7)?,
                statements: r.get(8)?,
                wells: r.get(9)?,
                first_check: r.get(10)?,
                last_check: r.get(11)?,
                net: round2(r.get(12)?),
                open_flags: r.get(13)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Save an operator's name and contact details. Renaming it to a name another operator
/// already uses merges the two (for example "Unknown operator" into the real one).
/// Returns the id of the operator that remains.
pub fn update_operator(conn: &mut Connection, u: &OperatorRow) -> Result<i64> {
    let name = u.name.trim();
    if name.is_empty() {
        return Err(AppError::Invalid("The operator needs a name.".into()));
    }
    let tx = conn.transaction()?;
    let exists: Option<i64> = tx
        .query_row("SELECT id FROM operators WHERE id = ?1", [u.id], |r| {
            r.get(0)
        })
        .optional()?;
    if exists.is_none() {
        return Err(AppError::NotFound(format!("Operator {} not found.", u.id)));
    }
    let key = operator_key(name);
    let other: Option<i64> = tx
        .query_row(
            "SELECT operator_id FROM operator_aliases WHERE match_key = ?1 AND operator_id != ?2",
            params![key, u.id],
            |r| r.get(0),
        )
        .optional()?;
    let target = match other {
        Some(target) => {
            merge_operator(&tx, u.id, target)?;
            target
        }
        None => {
            tx.execute(
                "INSERT OR IGNORE INTO operator_aliases (match_key, operator_id) VALUES (?1, ?2)",
                params![key, u.id],
            )?;
            tx.execute(
                "UPDATE operators SET name = ?2 WHERE id = ?1",
                params![u.id, name],
            )?;
            u.id
        }
    };
    // A plain edit replaces the details (so fields can be cleared); a merge only fills
    // the gaps in the operator being merged into.
    let sql = if other.is_none() {
        "UPDATE operators SET contact_name = ?2, contact_email = ?3, contact_phone = ?4,
            address = ?5, owner_no = COALESCE(?6, owner_no), notes = ?7 WHERE id = ?1"
    } else {
        "UPDATE operators SET
            contact_name = COALESCE(contact_name, ?2), contact_email = COALESCE(contact_email, ?3),
            contact_phone = COALESCE(contact_phone, ?4), address = COALESCE(address, ?5),
            owner_no = COALESCE(owner_no, ?6), notes = COALESCE(notes, ?7)
         WHERE id = ?1"
    };
    tx.execute(
        sql,
        params![
            target,
            clean(&u.contact_name),
            clean(&u.contact_email),
            clean(&u.contact_phone),
            clean(&u.address),
            clean(&u.owner_no),
            clean(&u.notes)
        ],
    )?;
    tx.commit()?;
    Ok(target)
}

fn merge_operator(tx: &rusqlite::Transaction, from: i64, into: i64) -> Result<()> {
    // Wells: move, or fold into the same well under the target.
    let wells: Vec<(i64, String)> = tx
        .prepare("SELECT id, well_key FROM wells WHERE operator_id = ?1")?
        .query_map([from], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (wid, key) in wells {
        let same: Option<i64> = tx
            .query_row(
                "SELECT id FROM wells WHERE operator_id = ?1 AND well_key = ?2",
                params![into, key],
                |r| r.get(0),
            )
            .optional()?;
        match same {
            Some(t) => {
                tx.execute(
                    "UPDATE lines SET well_id = ?2 WHERE well_id = ?1",
                    params![wid, t],
                )?;
                tx.execute("DELETE FROM wells WHERE id = ?1", [wid])?;
            }
            None => {
                tx.execute(
                    "UPDATE wells SET operator_id = ?2 WHERE id = ?1",
                    params![wid, into],
                )?;
            }
        }
    }
    // Statements: re-key; one the target already has is a duplicate and is dropped.
    tx.execute(
        "UPDATE OR IGNORE statements SET operator_id = ?2,
            dedupe_key = CASE WHEN dedupe_key LIKE ?1 || '|%'
                              THEN ?2 || substr(dedupe_key, length(?1) + 1)
                              ELSE dedupe_key END
         WHERE operator_id = ?1",
        params![from, into],
    )?;
    tx.execute("DELETE FROM statements WHERE operator_id = ?1", [from])?;
    tx.execute(
        "UPDATE OR IGNORE tax_forms SET operator_id = ?2 WHERE operator_id = ?1",
        params![from, into],
    )?;
    tx.execute("DELETE FROM tax_forms WHERE operator_id = ?1", [from])?;
    tx.execute("DELETE FROM flags WHERE operator_id = ?1", [from])?;
    tx.execute(
        "UPDATE operator_aliases SET operator_id = ?2 WHERE operator_id = ?1",
        params![from, into],
    )?;
    tx.execute("DELETE FROM operators WHERE id = ?1", [from])?;
    crate::db::prune_orphans(tx)?;
    Ok(())
}

// ------------------------------------------------------------------ sources

#[derive(Debug, Clone, Serialize)]
pub struct SourceRow {
    pub id: i64,
    pub file_name: String,
    pub original_path: Option<String>,
    pub kind: String,
    pub pages: Option<i64>,
    pub parser_id: String,
    pub parser_name: String,
    pub parser_version: String,
    pub confidence: Option<f64>,
    pub warnings: Vec<String>,
    pub imported_at: String,
    pub statements: i64,
    pub lines: i64,
    pub tax_forms: i64,
    pub deposits: i64,
}

pub fn sources(conn: &Connection) -> Result<Vec<SourceRow>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.file_name, s.original_path, s.kind, s.pages, s.parser_id, s.parser_name,
                s.parser_version, s.confidence, s.warnings, s.imported_at,
                (SELECT COUNT(*) FROM statements st WHERE st.source_id = s.id),
                (SELECT COUNT(*) FROM lines l JOIN statements st ON st.id = l.statement_id
                    WHERE st.source_id = s.id),
                (SELECT COUNT(*) FROM tax_forms t WHERE t.source_id = s.id),
                (SELECT COUNT(*) FROM deposits d WHERE d.source_id = s.id)
         FROM sources s ORDER BY s.imported_at DESC, s.file_name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let warnings: String = r.get(9)?;
            Ok(SourceRow {
                id: r.get(0)?,
                file_name: r.get(1)?,
                original_path: r.get(2)?,
                kind: r.get(3)?,
                pages: r.get(4)?,
                parser_id: r.get(5)?,
                parser_name: r.get(6)?,
                parser_version: r.get(7)?,
                confidence: r.get(8)?,
                warnings: serde_json::from_str(&warnings).unwrap_or_default(),
                imported_at: r.get(10)?,
                statements: r.get(11)?,
                lines: r.get(12)?,
                tax_forms: r.get(13)?,
                deposits: r.get(14)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ------------------------------------------------------------------ letters

#[derive(Debug, Clone, Serialize)]
pub struct Letter {
    pub operator_id: i64,
    pub operator_name: String,
    pub to: Option<String>,
    pub subject: String,
    pub body: String,
    pub flag_ids: Vec<i64>,
}

/// A letter to one operator with every open question, numbered.
pub fn operator_letter(
    conn: &Connection,
    operator_id: i64,
    settings: &Settings,
    flag_ids: Option<&[i64]>,
) -> Result<Letter> {
    let op = operators(conn)?
        .into_iter()
        .find(|o| o.id == operator_id)
        .ok_or_else(|| AppError::NotFound(format!("Operator {operator_id} not found.")))?;
    let chosen: Vec<FlagRow> = flags(conn, false)?
        .into_iter()
        .filter(|f| f.operator_id == Some(operator_id))
        .filter(|f| match flag_ids {
            Some(ids) => ids.contains(&f.id),
            None => f.status == "open" || f.status == "asked",
        })
        .collect();
    let owner_ref = op
        .owner_no
        .as_deref()
        .map(|n| format!(" (owner number {n})"))
        .unwrap_or_default();
    let subject = format!("Questions about my royalty statements{owner_ref}");
    let mut body = String::new();
    body.push_str(&format!(
        "Hello{},\n\n",
        op.contact_name
            .as_deref()
            .map(|n| format!(" {n}"))
            .unwrap_or_default()
    ));
    if chosen.is_empty() {
        body.push_str(&format!(
            "I am writing about my royalty payments from {}{owner_ref}.\n\n",
            op.name
        ));
    } else {
        body.push_str(&format!(
            "I am writing about my royalty payments from {}{owner_ref}. Reviewing my statements, \
             I have {} question{} I would appreciate your help with:\n\n",
            op.name,
            chosen.len(),
            if chosen.len() == 1 { "" } else { "s" }
        ));
        for (i, f) in chosen.iter().enumerate() {
            // The owner number is already in the opening line.
            let q = f
                .question
                .split(" My owner number with you is ")
                .next()
                .unwrap_or(&f.question);
            body.push_str(&format!("{}. {}\n\n", i + 1, q.trim()));
        }
        body.push_str(
            "Please reply in writing, and include copies of any documents that support your \
             answers.\n\n",
        );
    }
    body.push_str("Thank you,\n");
    if !settings.owner_name.trim().is_empty() {
        body.push_str(settings.owner_name.trim());
        body.push('\n');
    }
    body.push_str(&chrono::Local::now().format("%B %-d, %Y").to_string());
    body.push('\n');
    Ok(Letter {
        operator_id,
        operator_name: op.name,
        to: op.contact_email,
        subject,
        body,
        flag_ids: chosen.iter().map(|f| f.id).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis;
    use crate::db;
    use crate::ingest::tests::{line_json, load, statement_json};

    fn sample() -> Connection {
        let mut conn = db::open_in_memory().unwrap();
        for (i, m) in ["2025-01", "2025-02", "2025-03"].iter().enumerate() {
            let json = statement_json(
                &format!("s{i}"),
                "Acme Oil",
                &format!("{}", 100 + i),
                &format!("2025-0{}-01", i + 3),
                &format!(
                    "{},{}",
                    line_json("1", m, "oil", 100.0, 5.0, 95.0),
                    line_json("2", m, "gas", 10.0, 2.0, 8.0)
                ),
            );
            load(&mut conn, &json);
        }
        conn
    }

    #[test]
    fn overview_totals_and_series() {
        let conn = sample();
        let ov = overview(&conn).unwrap();
        assert!(ov.has_data);
        assert_eq!(ov.totals.gross, 330.0);
        assert_eq!(ov.totals.deductions, 21.0);
        assert_eq!(ov.monthly.len(), 3);
        assert_eq!(ov.operators.len(), 1);
        assert!((ov.operators[0].latest_share.unwrap() - 7.0 / 110.0).abs() < 1e-9);
        assert_eq!(ov.counts.wells, 2);
        assert_eq!(ov.first_month.as_deref(), Some("2025-01"));
    }

    #[test]
    fn wells_and_detail() {
        let conn = sample();
        let ws = wells(&conn).unwrap();
        assert_eq!(ws.len(), 2);
        assert_eq!(ws[0].net_by_month.len(), 3);
        let d = well_detail(&conn, ws[0].id).unwrap();
        assert_eq!(d.months.len(), 3);
        assert_eq!(d.rows.len(), 3);
        assert_eq!(d.charges[0].category, "gathering");
        assert!(well_detail(&conn, 999).is_err());
    }

    #[test]
    fn statements_and_detail() {
        let conn = sample();
        let sts = statements(&conn).unwrap();
        assert_eq!(sts.len(), 3);
        assert_eq!(sts[0].line_count, 2);
        let d = statement_detail(&conn, sts[0].id).unwrap();
        assert_eq!(d.lines.len(), 2);
        assert_eq!(d.lines[0].charges.len(), 1);
    }

    #[test]
    fn tax_years_without_forms() {
        let conn = sample();
        let rows = tax_years(&conn, &Settings::default()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "no_form");
        assert_eq!(rows[0].statements, 3);
    }

    #[test]
    fn flags_update_and_letter() {
        let mut conn = db::open_in_memory().unwrap();
        let json = statement_json(
            "s1",
            "Acme Oil",
            "100",
            "2025-03-01",
            &line_json("1", "2025-01", "oil", 10.0, 0.0, 10.0),
        )
        .replace(r#""check_amount":null"#, r#""check_amount":9.0"#);
        load(&mut conn, &json);
        analysis::run(&mut conn, &Settings::default()).unwrap();
        let fl = flags(&conn, false).unwrap();
        assert_eq!(fl.len(), 1);
        update_flag(&conn, fl[0].id, "asked", Some("  sent email ")).unwrap();
        assert!(update_flag(&conn, fl[0].id, "bogus", None).is_err());
        assert!(update_flag(&conn, 999, "open", None).is_err());
        let fl = flags(&conn, false).unwrap();
        assert_eq!(fl[0].note.as_deref(), Some("sent email"));
        let s = Settings {
            owner_name: "Nordby Family Minerals".into(),
            ..Settings::default()
        };
        let letter = operator_letter(&conn, fl[0].operator_id.unwrap(), &s, None).unwrap();
        assert!(letter.subject.contains("owner number 9"));
        assert!(letter.body.contains("1. Your statement for check 100"));
        assert!(!letter.body.contains("My owner number with you"));
        assert!(letter.body.contains("Nordby Family Minerals"));
        assert_eq!(letter.flag_ids, vec![fl[0].id]);
    }

    #[test]
    fn rename_and_merge_operators() {
        let mut conn = db::open_in_memory().unwrap();
        load(
            &mut conn,
            &statement_json(
                "a",
                "Unknown operator",
                "1",
                "2025-03-01",
                &line_json("1", "2025-01", "oil", 10.0, 0.0, 10.0),
            ),
        );
        load(
            &mut conn,
            &statement_json(
                "b",
                "Acme Oil",
                "2",
                "2025-04-01",
                &line_json("1", "2025-02", "oil", 10.0, 0.0, 10.0),
            ),
        );
        let ops = operators(&conn).unwrap();
        assert_eq!(ops.len(), 2);
        let unknown = ops.iter().find(|o| o.name == "Unknown operator").unwrap();
        let acme = ops.iter().find(|o| o.name == "Acme Oil").unwrap().id;

        // Plain edit keeps the id and stores contacts.
        let edit = OperatorRow {
            id: acme,
            name: "Acme Oil".into(),
            contact_email: Some("owners@example.com".into()),
            ..Default::default()
        };
        assert_eq!(update_operator(&mut conn, &edit).unwrap(), acme);

        // Renaming "Unknown operator" to "ACME OIL, INC." merges it into Acme Oil.
        let rename = OperatorRow {
            id: unknown.id,
            name: "ACME OIL, INC.".into(),
            ..Default::default()
        };
        assert_eq!(update_operator(&mut conn, &rename).unwrap(), acme);
        let ops = operators(&conn).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].statements, 2);
        assert_eq!(ops[0].wells, 1, "same property number folds into one well");
        assert_eq!(ops[0].contact_email.as_deref(), Some("owners@example.com"));
        assert!(update_operator(
            &mut conn,
            &OperatorRow {
                id: acme,
                name: " ".into(),
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn sources_list() {
        let conn = sample();
        let s = sources(&conn).unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].lines, 2);
    }
}
