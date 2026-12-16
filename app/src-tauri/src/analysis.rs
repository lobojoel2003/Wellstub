//! The flag rules. Each rule reads the ledger and produces flags; each flag carries a
//! plain-language explanation and a question the owner can send the operator.
//!
//! Flags are stored by a fingerprint built from natural keys (operator name key, well
//! key, month), so the owner's status and notes survive re-imports and re-analysis.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::error::Result;
use crate::settings::Settings;
use crate::util::{
    date_us, median, money, month_from_index, month_index, month_label, month_short, now_iso, pct,
    product_label, round2,
};

pub const RULES: [(&str, &str, &str); 13] = [
    ("decimal_changed", "Decimal interest changed", "high"),
    ("missing_month", "Missing month", "medium"),
    ("well_stopped", "Payments stopped", "medium"),
    ("check_mismatch", "Check doesn't match statement", "high"),
    ("payment_mismatch", "Deposit doesn't match check", "high"),
    ("payment_missing", "Check never deposited", "medium"),
    ("form1099_mismatch", "1099 doesn't match statements", "high"),
    ("deduction_jump", "Deductions jumped", "medium"),
    ("deduction_creep", "Deductions creeping up", "high"),
    ("deduction_high", "Deductions high", "medium"),
    ("deduction_new", "New deduction", "medium"),
    ("math_error", "Statement arithmetic", "medium"),
    ("price_outlier", "Low price", "low"),
];

pub fn rule_label(rule: &str) -> &'static str {
    RULES
        .iter()
        .find(|(id, _, _)| *id == rule)
        .map(|(_, label, _)| *label)
        .unwrap_or("Flag")
}

#[derive(Debug, Clone, Serialize)]
pub struct NewFlag {
    pub fingerprint: String,
    pub rule: &'static str,
    pub severity: &'static str,
    pub operator_id: i64,
    pub well_id: Option<i64>,
    pub statement_id: Option<i64>,
    pub period: Option<String>,
    pub title: String,
    pub detail: String,
    pub question: String,
    pub evidence: Value,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct AnalysisSummary {
    pub active: usize,
    pub new: usize,
    pub open: usize,
}

// ------------------------------------------------------------------ ledger snapshot

#[derive(Debug, Clone)]
struct Operator {
    id: i64,
    name: String,
    key: String,
    owner_no: Option<String>,
}

#[derive(Debug, Clone)]
struct Well {
    id: i64,
    operator_id: i64,
    key: String,
    property_no: Option<String>,
    name: String,
}

#[derive(Debug, Clone)]
struct Statement {
    id: i64,
    operator_id: i64,
    check_no: Option<String>,
    check_date: Option<String>,
    check_amount: Option<f64>,
    dedupe_key: String,
    lines_total: f64,
}

#[derive(Debug, Clone)]
struct Line {
    id: i64,
    statement_id: i64,
    well_id: i64,
    operator_id: i64,
    prod_month: String,
    product: String,
    interest_type: String,
    decimal: Option<f64>,
    volume: Option<f64>,
    price: Option<f64>,
    gross_value: Option<f64>,
    owner_gross: Option<f64>,
    owner_taxes: Option<f64>,
    owner_deductions: Option<f64>,
    owner_net: Option<f64>,
}

#[derive(Debug, Clone)]
struct ChargeRow {
    operator_id: i64,
    well_id: i64,
    prod_month: String,
    product: String,
    category: String,
    label: String,
    amount: f64,
}

#[derive(Debug, Clone)]
struct TaxForm {
    operator_id: i64,
    form: String,
    tax_year: i64,
    royalties: f64,
}

#[derive(Debug, Clone)]
struct Deposit {
    date: String,
    amount: f64,
    reference: Option<String>,
    check_no: Option<String>,
}

struct Ledger {
    operators: HashMap<i64, Operator>,
    wells: HashMap<i64, Well>,
    statements: HashMap<i64, Statement>,
    lines: Vec<Line>,
    charges: Vec<ChargeRow>,
    tax_forms: Vec<TaxForm>,
    deposits: Vec<Deposit>,
}

fn load(conn: &Connection) -> Result<Ledger> {
    let mut operators = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT o.id, o.name, o.owner_no,
                COALESCE((SELECT MIN(match_key) FROM operator_aliases a WHERE a.operator_id = o.id), o.name)
         FROM operators o",
    )?;
    for row in stmt.query_map([], |r| {
        Ok(Operator {
            id: r.get(0)?,
            name: r.get(1)?,
            owner_no: r.get(2)?,
            key: r.get(3)?,
        })
    })? {
        let o = row?;
        operators.insert(o.id, o);
    }

    let mut wells = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT id, operator_id, well_key, property_no, name FROM wells")?;
    for row in stmt.query_map([], |r| {
        Ok(Well {
            id: r.get(0)?,
            operator_id: r.get(1)?,
            key: r.get(2)?,
            property_no: r.get(3)?,
            name: r.get(4)?,
        })
    })? {
        let w = row?;
        wells.insert(w.id, w);
    }

    let mut statements = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT s.id, s.operator_id, s.check_no, s.check_date, s.check_amount, s.dedupe_key,
                COALESCE((SELECT SUM(owner_net) FROM lines l WHERE l.statement_id = s.id), 0)
         FROM statements s",
    )?;
    for row in stmt.query_map([], |r| {
        Ok(Statement {
            id: r.get(0)?,
            operator_id: r.get(1)?,
            check_no: r.get(2)?,
            check_date: r.get(3)?,
            check_amount: r.get(4)?,
            dedupe_key: r.get(5)?,
            lines_total: r.get(6)?,
        })
    })? {
        let s = row?;
        statements.insert(s.id, s);
    }

    let mut stmt = conn.prepare(
        "SELECT l.id, l.statement_id, l.well_id, s.operator_id, l.prod_month, l.product,
                l.interest_type, l.decimal, l.volume, l.price, l.gross_value, l.owner_gross,
                l.owner_taxes, l.owner_deductions, l.owner_net
         FROM lines l JOIN statements s ON s.id = l.statement_id
         ORDER BY l.prod_month, l.id",
    )?;
    let lines = stmt
        .query_map([], |r| {
            Ok(Line {
                id: r.get(0)?,
                statement_id: r.get(1)?,
                well_id: r.get(2)?,
                operator_id: r.get(3)?,
                prod_month: r.get(4)?,
                product: r.get(5)?,
                interest_type: r.get(6)?,
                decimal: r.get(7)?,
                volume: r.get(8)?,
                price: r.get(9)?,
                gross_value: r.get(10)?,
                owner_gross: r.get(11)?,
                owner_taxes: r.get(12)?,
                owner_deductions: r.get(13)?,
                owner_net: r.get(14)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT s.operator_id, l.well_id, l.prod_month, l.product, c.category, c.label, c.amount
         FROM charges c JOIN lines l ON l.id = c.line_id JOIN statements s ON s.id = l.statement_id
         WHERE c.kind = 'deduction' AND c.amount > 0
         ORDER BY l.prod_month",
    )?;
    let charges = stmt
        .query_map([], |r| {
            Ok(ChargeRow {
                operator_id: r.get(0)?,
                well_id: r.get(1)?,
                prod_month: r.get(2)?,
                product: r.get(3)?,
                category: r.get(4)?,
                label: r.get(5)?,
                amount: r.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare("SELECT operator_id, form, tax_year, royalties FROM tax_forms")?;
    let tax_forms = stmt
        .query_map([], |r| {
            Ok(TaxForm {
                operator_id: r.get(0)?,
                form: r.get(1)?,
                tax_year: r.get(2)?,
                royalties: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut stmt =
        conn.prepare("SELECT date, amount, reference, check_no FROM deposits ORDER BY date")?;
    let deposits = stmt
        .query_map([], |r| {
            Ok(Deposit {
                date: r.get(0)?,
                amount: r.get(1)?,
                reference: r.get(2)?,
                check_no: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    Ok(Ledger {
        operators,
        wells,
        statements,
        lines,
        charges,
        tax_forms,
        deposits,
    })
}

// ------------------------------------------------------------------ helpers

struct Ctx<'a> {
    l: &'a Ledger,
    s: &'a Settings,
}

impl Ctx<'_> {
    fn op(&self, id: i64) -> &Operator {
        &self.l.operators[&id]
    }

    fn well(&self, id: i64) -> &Well {
        &self.l.wells[&id]
    }

    fn well_ref(&self, w: &Well) -> String {
        match &w.property_no {
            Some(p) if !p.is_empty() => format!("{} (property {p})", w.name),
            _ => w.name.clone(),
        }
    }

    fn owner_ref(&self, op: &Operator) -> String {
        match &op.owner_no {
            Some(no) if !no.is_empty() => format!(" My owner number with you is {no}."),
            _ => String::new(),
        }
    }

    fn check_ref(&self, st: &Statement) -> String {
        match (&st.check_no, &st.check_date) {
            (Some(no), Some(d)) => format!("check {no} dated {}", date_us(d)),
            (Some(no), None) => format!("check {no}"),
            (None, Some(d)) => format!("the statement dated {}", date_us(d)),
            (None, None) => "one statement".into(),
        }
    }
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn join_words(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        2 => format!("{} and {}", items[0], items[1]),
        n => format!("{}, and {}", items[..n - 1].join(", "), items[n - 1]),
    }
}

fn product_list(products: &BTreeSet<String>) -> String {
    const ORDER: [&str; 5] = ["oil", "condensate", "gas", "ngl", "other"];
    let mut v: Vec<&String> = products.iter().collect();
    v.sort_by_key(|p| ORDER.iter().position(|o| o == p).unwrap_or(ORDER.len()));
    let v: Vec<String> = v
        .into_iter()
        .map(|p| product_label(p).to_string())
        .collect();
    join_words(&v)
}

// ------------------------------------------------------------------ rules

#[derive(Default, Clone)]
struct MonthAgg {
    volume: f64,
    gross_value: f64,
    owner_gross: f64,
    best_gross: f64,
    decimal: Option<f64>,
    statement_id: Option<i64>,
}

/// Per (well, product, interest type): month -> aggregate. The decimal is taken from the
/// month's largest positive line, so reversals of old decimals don't count as changes.
fn series(l: &Ledger) -> BTreeMap<(i64, String, String), BTreeMap<String, MonthAgg>> {
    let mut out: BTreeMap<(i64, String, String), BTreeMap<String, MonthAgg>> = BTreeMap::new();
    for line in &l.lines {
        let agg = out
            .entry((
                line.well_id,
                line.product.clone(),
                line.interest_type.clone(),
            ))
            .or_default()
            .entry(line.prod_month.clone())
            .or_default();
        agg.volume += line.volume.unwrap_or(0.0);
        agg.gross_value += line.gross_value.unwrap_or(0.0);
        let og = line.owner_gross.unwrap_or(0.0);
        agg.owner_gross += og;
        if line.decimal.is_some() && (agg.decimal.is_none() || og > agg.best_gross) && og >= 0.0 {
            agg.best_gross = og;
            agg.decimal = line.decimal;
            agg.statement_id = Some(line.statement_id);
        }
    }
    out
}

fn decimal_changed(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    // (well, month, itype, old, new) -> (products, $ effect, statement)
    type Key = (i64, String, String, String, String);
    // products, $ effect, statement, old decimal, new decimal
    type Event = (BTreeSet<String>, f64, Option<i64>, f64, f64);
    let mut events: BTreeMap<Key, Event> = BTreeMap::new();
    for ((well_id, product, itype), months) in series(cx.l) {
        let mut prev: Option<f64> = None;
        for (month, agg) in &months {
            let Some(d) = agg.decimal else { continue };
            if let Some(p) = prev {
                if (d - p).abs() > 5e-9 {
                    let key = (
                        well_id,
                        month.clone(),
                        itype.clone(),
                        format!("{p:.8}"),
                        format!("{d:.8}"),
                    );
                    let e =
                        events
                            .entry(key)
                            .or_insert((BTreeSet::new(), 0.0, agg.statement_id, p, d));
                    e.0.insert(product.clone());
                    e.1 += agg.gross_value * (d - p);
                }
            }
            prev = Some(d);
        }
    }
    for ((well_id, month, itype, _, _), (products, effect, statement_id, old, new)) in events {
        let w = cx.well(well_id);
        let op = cx.op(w.operator_id);
        let change = (new - old) / old;
        let cut = new < old;
        let st = statement_id.and_then(|id| cx.l.statements.get(&id));
        let on_check = st
            .map(|s| format!("On {}, m", cx.check_ref(s)))
            .unwrap_or_else(|| "M".into());
        let itype_note = if itype == "RI" {
            String::new()
        } else {
            format!(" ({itype})")
        };
        flags.push(NewFlag {
            fingerprint: format!("decimal_changed|{}|{}|{}|{}", op.key, w.key, itype, month),
            rule: "decimal_changed",
            severity: if cut { "high" } else { "medium" },
            operator_id: op.id,
            well_id: Some(well_id),
            statement_id,
            period: Some(month.clone()),
            title: format!(
                "Decimal {} on {}",
                if cut { "cut" } else { "raised" },
                w.name
            ),
            detail: format!(
                "Starting with {} production, {} pays you {new:.8} instead of {old:.8} on {} \
                 ({}){itype_note}: {} {}, about {} {} that month. A decimal changes after a title \
                 transfer, a new unit or a division order update; if you signed nothing new, it \
                 may be an error.",
                month_label(&month),
                op.name,
                cx.well_ref(w),
                product_list(&products),
                if cut { "a cut of" } else { "an increase of" },
                pct(change.abs()),
                money(effect.abs()),
                if cut { "less" } else { "more" },
            ),
            question: format!(
                "{on_check}y decimal interest in {} changed from {old:.8} to {new:.8} starting \
                 with {} production. Could you tell me why it changed, and send the division order \
                 or title document that supports the new decimal?{}",
                cx.well_ref(w),
                month_short(&month),
                cx.owner_ref(op)
            ),
            evidence: json!({
                "old_decimal": old, "new_decimal": new, "change_pct": change * 100.0,
                "products": products, "monthly_effect": round2(effect), "interest_type": itype,
            }),
        });
    }
}

fn months_by_well(l: &Ledger) -> BTreeMap<i64, BTreeSet<i32>> {
    let mut by_well: BTreeMap<i64, BTreeSet<i32>> = BTreeMap::new();
    for line in &l.lines {
        if line.owner_net.unwrap_or(0.0) <= 0.0 && line.owner_gross.unwrap_or(0.0) <= 0.0 {
            continue; // reversals and zero lines don't count as a paid month
        }
        if let Some(i) = month_index(&line.prod_month) {
            by_well.entry(line.well_id).or_default().insert(i);
        }
    }
    by_well
}

fn missing_months(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    for (well_id, months) in months_by_well(cx.l) {
        let (Some(&first), Some(&last)) = (months.first(), months.last()) else {
            continue;
        };
        let mut m = first;
        while m <= last {
            if months.contains(&m) {
                m += 1;
                continue;
            }
            let start = m;
            while m <= last && !months.contains(&m) {
                m += 1;
            }
            let end = m - 1;
            let w = cx.well(well_id);
            let op = cx.op(w.operator_id);
            let (s, e) = (month_from_index(start), month_from_index(end));
            let span = if start == end {
                month_label(&s)
            } else {
                format!("{} through {}", month_label(&s), month_label(&e))
            };
            let span_short = if start == end {
                month_short(&s)
            } else {
                format!("{} through {}", month_short(&s), month_short(&e))
            };
            let n = end - start + 1;
            flags.push(NewFlag {
                fingerprint: format!("missing_month|{}|{}|{}", op.key, w.key, s),
                rule: "missing_month",
                severity: "medium",
                operator_id: op.id,
                well_id: Some(well_id),
                statement_id: None,
                period: Some(s.clone()),
                title: format!(
                    "{} {} missing for {}",
                    n,
                    if n == 1 { "month" } else { "months" },
                    w.name
                ),
                detail: format!(
                    "{} paid you for {} before and after {span}, but no payment for that \
                     production is in your statements. The well may have been shut in, or the \
                     money may be held in suspense. If you haven't imported every statement for \
                     that time, import them first.",
                    op.name,
                    cx.well_ref(w),
                ),
                question: format!(
                    "I have not received payment for {span_short} production from {}, although \
                     the months before and after were paid. Was the well shut in, or is my \
                     payment for {} suspended or still to come?{}",
                    cx.well_ref(w),
                    if n == 1 { "that month" } else { "those months" },
                    cx.owner_ref(op)
                ),
                evidence: json!({ "from": s, "to": e, "months": n }),
            });
        }
    }
}

fn wells_stopped(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    let by_well = months_by_well(cx.l);
    let mut latest_by_op: HashMap<i64, i32> = HashMap::new();
    for (well_id, months) in &by_well {
        let op = cx.well(*well_id).operator_id;
        if let Some(&last) = months.last() {
            let e = latest_by_op.entry(op).or_insert(last);
            *e = (*e).max(last);
        }
    }
    for (well_id, months) in &by_well {
        let w = cx.well(*well_id);
        let op = cx.op(w.operator_id);
        let (Some(&last), Some(&latest)) = (months.last(), latest_by_op.get(&op.id)) else {
            continue;
        };
        let gap = latest - last;
        if gap < cx.s.stopped_after_months || months.len() < 2 {
            continue;
        }
        let last_m = month_from_index(last);
        let latest_m = month_from_index(latest);
        flags.push(NewFlag {
            fingerprint: format!("well_stopped|{}|{}|{}", op.key, w.key, last_m),
            rule: "well_stopped",
            severity: "medium",
            operator_id: op.id,
            well_id: Some(*well_id),
            statement_id: None,
            period: Some(month_from_index(last + 1)),
            title: format!("{} stopped paying", w.name),
            detail: format!(
                "The last production {} paid you for on {} was {}, but its statements continue \
                 through {} for your other wells. Wells get shut in or sold, but payments also \
                 stop when a title question puts an interest in suspense.",
                op.name,
                cx.well_ref(w),
                month_label(&last_m),
                month_label(&latest_m)
            ),
            question: format!(
                "My last payment for {} was for {} production. Is the well still producing, and \
                 if so, is my interest in suspense? If it is, what do you need from me to release \
                 it?{}",
                cx.well_ref(w),
                month_short(&last_m),
                cx.owner_ref(op)
            ),
            evidence: json!({ "last_paid": last_m, "operator_latest": latest_m, "months_unpaid": gap }),
        });
    }
}

fn check_mismatch(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    let mut sts: Vec<&Statement> = cx.l.statements.values().collect();
    sts.sort_by_key(|s| s.id);
    for st in sts {
        let Some(amount) = st.check_amount else {
            continue;
        };
        let diff = round2(st.lines_total - amount);
        if diff.abs() <= cx.s.check_tolerance {
            continue;
        }
        let op = cx.op(st.operator_id);
        let short = diff > 0.0;
        flags.push(NewFlag {
            fingerprint: format!("check_mismatch|{}|{}", op.key, st.dedupe_key),
            rule: "check_mismatch",
            severity: "high",
            operator_id: op.id,
            well_id: None,
            statement_id: Some(st.id),
            period: st.check_date.clone(),
            title: format!(
                "Check {} is {} {} its statement",
                st.check_no.as_deref().unwrap_or("(no number)"),
                money(diff.abs()),
                if short { "less than" } else { "more than" },
            ),
            detail: format!(
                "The statement for {} from {} lists lines that add up to {}, but the check \
                 amount printed is {}: {} {}.",
                cx.check_ref(st),
                op.name,
                money(st.lines_total),
                money(amount),
                money(diff.abs()),
                if short {
                    "less than the statement says you earned"
                } else {
                    "more than the lines explain"
                }
            ),
            question: format!(
                "Your statement for {} shows a check amount of {}, but its detail lines add up \
                 to {}, a difference of {}. Could you explain the difference{}?{}",
                cx.check_ref(st),
                money(amount),
                money(st.lines_total),
                money(diff.abs()),
                if short {
                    " and send any amount still owed"
                } else {
                    " and send the detail for the extra amount"
                },
                cx.owner_ref(op)
            ),
            evidence: json!({ "check_amount": amount, "lines_total": round2(st.lines_total), "difference": diff }),
        });
    }
}

fn norm_check(s: &str) -> String {
    let t = s.trim().trim_start_matches('0');
    if t.is_empty() {
        "0".into()
    } else {
        t.to_uppercase()
    }
}

fn payments(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    if cx.l.deposits.is_empty() {
        return;
    }
    let first =
        cx.l.deposits
            .iter()
            .filter_map(|d| parse_date(&d.date))
            .min();
    let last =
        cx.l.deposits
            .iter()
            .filter_map(|d| parse_date(&d.date))
            .max();
    let mut by_check: HashMap<String, Vec<&Deposit>> = HashMap::new();
    for d in &cx.l.deposits {
        if let Some(no) = &d.check_no {
            by_check.entry(norm_check(no)).or_default().push(d);
        }
    }
    let mut sts: Vec<&Statement> = cx.l.statements.values().collect();
    sts.sort_by_key(|s| s.id);
    for st in sts {
        let expected = round2(st.check_amount.unwrap_or(st.lines_total));
        if expected <= 0.0 {
            continue;
        }
        let op = cx.op(st.operator_id);
        let matched = st
            .check_no
            .as_deref()
            .and_then(|no| by_check.get(&norm_check(no)));
        if let Some(cands) = matched {
            let best = cands
                .iter()
                .min_by(|a, b| {
                    (a.amount - expected)
                        .abs()
                        .partial_cmp(&(b.amount - expected).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .expect("non-empty");
            let diff = round2(best.amount - expected);
            if diff.abs() > cx.s.check_tolerance {
                flags.push(NewFlag {
                    fingerprint: format!("payment_mismatch|{}|{}", op.key, st.dedupe_key),
                    rule: "payment_mismatch",
                    severity: "high",
                    operator_id: op.id,
                    well_id: None,
                    statement_id: Some(st.id),
                    period: Some(best.date.clone()),
                    title: format!(
                        "Deposit for check {} is {} {}",
                        st.check_no.as_deref().unwrap_or(""),
                        money(diff.abs()),
                        if diff < 0.0 { "short" } else { "over" }
                    ),
                    detail: format!(
                        "The statement for {} from {} is for {}, but the payment that reached \
                         your account on {} was {} ({}).",
                        cx.check_ref(st),
                        op.name,
                        money(expected),
                        date_us(&best.date),
                        money(best.amount),
                        best.reference.as_deref().unwrap_or("bank deposit"),
                    ),
                    question: format!(
                        "Your statement for {} is for {}, but the payment I received on {} was \
                         {}, a difference of {}. Could you tell me why the payment differs from \
                         the statement{}?{}",
                        cx.check_ref(st),
                        money(expected),
                        date_us(&best.date),
                        money(best.amount),
                        money(diff.abs()),
                        if diff < 0.0 { " and send the rest" } else { "" },
                        cx.owner_ref(op)
                    ),
                    evidence: json!({
                        "statement_amount": expected, "deposit_amount": best.amount,
                        "deposit_date": best.date, "difference": diff,
                    }),
                });
            }
            continue;
        }
        // No deposit carries the check number: match by amount within 45 days.
        let Some(check_date) = st.check_date.as_deref().and_then(parse_date) else {
            continue;
        };
        let by_amount = cx.l.deposits.iter().any(|d| {
            parse_date(&d.date).is_some_and(|dd| {
                let days = (dd - check_date).num_days();
                (-5..=45).contains(&days) && (d.amount - expected).abs() <= cx.s.check_tolerance
            })
        });
        if by_amount {
            continue;
        }
        let covered = first.is_some_and(|f| f <= check_date)
            && last.is_some_and(|l| (l - check_date).num_days() >= 30);
        if !covered {
            continue;
        }
        flags.push(NewFlag {
            fingerprint: format!("payment_missing|{}|{}", op.key, st.dedupe_key),
            rule: "payment_missing",
            severity: "medium",
            operator_id: op.id,
            well_id: None,
            statement_id: Some(st.id),
            period: st.check_date.clone(),
            title: format!(
                "No deposit found for check {}",
                st.check_no.as_deref().unwrap_or("")
            ),
            detail: format!(
                "Your bank records cover the weeks after {} from {} ({}), but no deposit matches \
                 its number or amount. The check may be lost, uncashed or still in the mail.",
                cx.check_ref(st),
                op.name,
                money(expected),
            ),
            question: format!(
                "I have a statement for {} for {}, but I can't find the payment in my account. \
                 Could you confirm whether the check was cashed, and reissue it if it was not?{}",
                cx.check_ref(st),
                money(expected),
                cx.owner_ref(op)
            ),
            evidence: json!({ "statement_amount": expected }),
        });
    }
}

fn form1099(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    for tf in &cx.l.tax_forms {
        let year = tf.tax_year.to_string();
        let mut gross = 0.0;
        let mut deductions = 0.0;
        let mut net = 0.0;
        let mut count = 0;
        let ids: BTreeSet<i64> =
            cx.l.statements
                .values()
                .filter(|s| {
                    s.operator_id == tf.operator_id
                        && s.check_date
                            .as_deref()
                            .is_some_and(|d| d.starts_with(&year))
                })
                .map(|s| s.id)
                .collect();
        for line in cx.l.lines.iter().filter(|l| ids.contains(&l.statement_id)) {
            gross += line.owner_gross.unwrap_or(0.0);
            deductions += line.owner_deductions.unwrap_or(0.0);
            net += line.owner_net.unwrap_or(0.0);
            count += 1;
        }
        if count == 0 {
            continue; // nothing to compare; the Taxes page says so
        }
        let tol = cx.s.tax1099_tolerance;
        let r = tf.royalties;
        if (r - gross).abs() <= tol
            || (r - (gross - deductions)).abs() <= tol
            || (r - net).abs() <= tol
        {
            continue;
        }
        let op = cx.op(tf.operator_id);
        let diff = round2(r - gross);
        let over = diff > 0.0;
        flags.push(NewFlag {
            fingerprint: format!("form1099_mismatch|{}|{}|{}", op.key, tf.form, tf.tax_year),
            rule: "form1099_mismatch",
            severity: "high",
            operator_id: op.id,
            well_id: None,
            statement_id: None,
            period: Some(year.clone()),
            title: format!(
                "{} {} {} by {}",
                op.name,
                tf.form,
                if over { "over-reports" } else { "under-reports" },
                money(diff.abs())
            ),
            detail: format!(
                "Your {} {} reports {} in royalties (box 2). The {} statements you have for \
                 checks dated in {} add up to {} gross ({} after deductions, {} net). {} If you \
                 haven't imported every statement for {}, import them first.",
                tf.tax_year,
                tf.form,
                money(r),
                ids.len(),
                tf.tax_year,
                money(gross),
                money(gross - deductions),
                money(net),
                if over {
                    "An over-reported 1099 means paying income tax on money you did not receive."
                } else {
                    "An under-reported 1099 can mean a payment you never got, or one the IRS will ask about."
                },
                tf.tax_year
            ),
            question: format!(
                "The {} {} you sent me reports {} in royalties, but the statements I received for \
                 checks dated in {} add up to {} in gross royalties, a difference of {}. Could you \
                 send a list of the payments included in the 1099, and a corrected form if it is \
                 wrong?{}",
                tf.tax_year,
                tf.form,
                money(r),
                tf.tax_year,
                money(gross),
                money(diff.abs()),
                cx.owner_ref(op)
            ),
            evidence: json!({
                "reported": r, "ledger_gross": round2(gross), "ledger_after_deductions": round2(gross - deductions),
                "ledger_net": round2(net), "difference": diff, "statements": ids.len(), "tax_year": tf.tax_year,
            }),
        });
    }
}

/// Operator -> month -> (gross, deductions).
fn operator_months(l: &Ledger) -> BTreeMap<i64, BTreeMap<String, (f64, f64)>> {
    let mut out: BTreeMap<i64, BTreeMap<String, (f64, f64)>> = BTreeMap::new();
    for line in &l.lines {
        let e = out
            .entry(line.operator_id)
            .or_default()
            .entry(line.prod_month.clone())
            .or_default();
        e.0 += line.owner_gross.unwrap_or(0.0);
        e.1 += line.owner_deductions.unwrap_or(0.0);
    }
    out
}

fn deductions(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    for (op_id, months) in operator_months(cx.l) {
        let op = cx.op(op_id);
        let shares: Vec<(String, f64, f64, f64)> = months
            .iter()
            .filter(|(_, (g, _))| *g > 1.0)
            .map(|(m, (g, d))| (m.clone(), d / g, *g, *d))
            .collect();
        if shares.len() < 2 {
            continue;
        }
        // One-month jumps.
        for pair in shares.windows(2) {
            let (pm, ps, _, _) = &pair[0];
            let (m, s, g, d) = &pair[1];
            let jump = (s - ps) * 100.0;
            if jump < cx.s.deduction_jump_points {
                continue;
            }
            flags.push(NewFlag {
                fingerprint: format!("deduction_jump|{}|{}", op.key, m),
                rule: "deduction_jump",
                severity: "medium",
                operator_id: op_id,
                well_id: None,
                statement_id: None,
                period: Some(m.clone()),
                title: format!(
                    "Deductions jumped from {} to {} at {}",
                    pct(*ps),
                    pct(*s),
                    op.name
                ),
                detail: format!(
                    "For {} production, {} deducted {} of your {} gross ({}), up from {} the \
                     month before ({}). A jump this size usually means a new contract, a new \
                     fee or a change in how costs are allocated.",
                    month_label(m),
                    op.name,
                    money(*d),
                    money(*g),
                    pct(*s),
                    pct(*ps),
                    month_label(pm)
                ),
                question: format!(
                    "Post-production deductions on my statements went from {} of my gross for {} \
                     production to {} for {} production. What changed? Please list each \
                     deduction, what it pays for, and the lease provision that allows it.{}",
                    pct(*ps),
                    month_short(pm),
                    pct(*s),
                    month_short(m),
                    cx.owner_ref(op)
                ),
                evidence: json!({ "from_share": ps * 100.0, "to_share": s * 100.0, "gross": g, "deductions": d }),
            });
        }
        // Creep over the last 12 months.
        let (latest_m, latest_s, _, _) = shares.last().cloned().expect("len >= 2");
        let latest_i = month_index(&latest_m).unwrap_or(0);
        let window: Vec<&(String, f64, f64, f64)> = shares
            .iter()
            .filter(|(m, ..)| month_index(m).is_some_and(|i| latest_i - i < 12))
            .collect();
        let low = window
            .iter()
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|x| (x.0.clone(), x.1));
        let mut creeping = false;
        if let Some((low_m, low_s)) = low {
            let rise = (latest_s - low_s) * 100.0;
            if rise >= cx.s.deduction_creep_points && latest_m != low_m {
                creeping = true;
                // Tell the whole story: the lowest share on record, not just this year's.
                let (rec_m, rec_s) = shares[..shares.len() - 1]
                    .iter()
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|x| (x.0.clone(), x.1))
                    .unwrap_or((low_m.clone(), low_s));
                flags.push(NewFlag {
                    fingerprint: format!("deduction_creep|{}", op.key),
                    rule: "deduction_creep",
                    severity: "high",
                    operator_id: op_id,
                    well_id: None,
                    statement_id: None,
                    period: Some(latest_m.clone()),
                    title: format!(
                        "Deductions at {} rose from {} to {}",
                        op.name,
                        pct(rec_s),
                        pct(latest_s)
                    ),
                    detail: format!(
                        "Post-production deductions took {} of your gross for {} production and \
                         {} for {} production; in the last 12 months alone they rose {:.0} \
                         percentage points. Many leases limit or forbid these deductions, so this \
                         is worth checking against yours.",
                        pct(rec_s),
                        month_label(&rec_m),
                        pct(latest_s),
                        month_label(&latest_m),
                        rise
                    ),
                    question: format!(
                        "The post-production deductions on my statements have risen from {} of my \
                         gross ({} production) to {} ({} production). Please explain each \
                         deduction, how it is calculated, why it has increased, and which \
                         provision of my lease allows it.{}",
                        pct(rec_s),
                        month_short(&rec_m),
                        pct(latest_s),
                        month_short(&latest_m),
                        cx.owner_ref(op)
                    ),
                    evidence: json!({
                        "from_share": rec_s * 100.0, "from_month": rec_m,
                        "to_share": latest_s * 100.0, "to_month": latest_m,
                        "rise_12_months": rise,
                    }),
                });
            }
        }
        // Consistently high (and not already flagged as creeping).
        if !creeping {
            let alert = cx.s.deduction_alert_share;
            let mut best_band: i64 = -1;
            for (m, s, g, d) in &shares {
                let p = s * 100.0;
                if p < alert {
                    continue;
                }
                let band = ((p - alert) / 10.0).floor() as i64;
                if band <= best_band {
                    continue;
                }
                best_band = band;
                let level = alert + band as f64 * 10.0;
                flags.push(NewFlag {
                    fingerprint: format!("deduction_high|{}|{}", op.key, band),
                    rule: "deduction_high",
                    severity: "medium",
                    operator_id: op_id,
                    well_id: None,
                    statement_id: None,
                    period: Some(m.clone()),
                    title: format!("Deductions take {} of gross at {}", pct(*s), op.name),
                    detail: format!(
                        "From {} production on, {} has deducted at least {level:.0}% of your gross \
                         ({} of {} that month). Your alert level is {alert:.0}%; you can change it \
                         in Settings.",
                        month_label(m),
                        op.name,
                        money(*d),
                        money(*g)
                    ),
                    question: format!(
                        "Post-production deductions took {} of my gross royalty for {} \
                         production. Please list each deduction, what it pays for and how it is \
                         calculated, and the lease provision that allows it.{}",
                        pct(*s),
                        month_short(m),
                        cx.owner_ref(op)
                    ),
                    evidence: json!({ "share": p, "level": level, "gross": g, "deductions": d }),
                });
            }
        }
    }
}

fn new_deductions(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    let mut first_month: HashMap<i64, i32> = HashMap::new();
    for line in &cx.l.lines {
        if let Some(i) = month_index(&line.prod_month) {
            let e = first_month.entry(line.operator_id).or_insert(i);
            *e = (*e).min(i);
        }
    }
    // (operator, category) -> first month, label, amount that month, wells, products
    type Acc = (i32, String, f64, BTreeSet<i64>, BTreeSet<String>);
    let mut firsts: BTreeMap<(i64, String), Acc> = BTreeMap::new();
    for c in &cx.l.charges {
        let Some(i) = month_index(&c.prod_month) else {
            continue;
        };
        let e = firsts
            .entry((c.operator_id, c.category.clone()))
            .or_insert((i, c.label.clone(), 0.0, BTreeSet::new(), BTreeSet::new()));
        if i < e.0 {
            *e = (i, c.label.clone(), 0.0, BTreeSet::new(), BTreeSet::new());
        }
        if i == e.0 {
            e.2 += c.amount;
            e.3.insert(c.well_id);
            e.4.insert(c.product.clone());
        }
    }
    for ((op_id, category), (i, label, amount, wells, products)) in firsts {
        let Some(&start) = first_month.get(&op_id) else {
            continue;
        };
        if i - start < 3 {
            continue;
        }
        let op = cx.op(op_id);
        let m = month_from_index(i);
        let well_names: Vec<String> = wells.iter().map(|w| cx.well(*w).name.clone()).collect();
        flags.push(NewFlag {
            fingerprint: format!("deduction_new|{}|{}", op.key, category),
            rule: "deduction_new",
            severity: "medium",
            operator_id: op_id,
            well_id: (wells.len() == 1).then(|| *wells.iter().next().expect("one")),
            statement_id: None,
            period: Some(m.clone()),
            title: format!("New deduction: {label}"),
            detail: format!(
                "{} started deducting \"{label}\" with {} production ({} that month, on {} for {}). \
                 It does not appear on your earlier statements from them.",
                op.name,
                month_label(&m),
                money(amount),
                product_list(&products),
                join_words(&well_names)
            ),
            question: format!(
                "Starting with {} production, my statements include a new deduction, \"{label}\" \
                 ({} that month). What is this charge for, who receives it, and which provision \
                 of my lease allows it to be deducted from my royalty?{}",
                month_short(&m),
                money(amount),
                cx.owner_ref(op)
            ),
            evidence: json!({ "category": category, "label": label, "first_month": m, "amount": round2(amount) }),
        });
    }
}

fn math_errors(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    let tol = cx.s.math_tolerance_pct / 100.0;
    for line in &cx.l.lines {
        let mut problems: Vec<String> = vec![];
        let mut evidence = serde_json::Map::new();
        if let (Some(v), Some(p), Some(gv)) = (line.volume, line.price, line.gross_value) {
            let expected = v * p;
            if (expected - gv).abs() > (gv.abs() * tol).max(1.0) {
                problems.push(format!(
                    "volume {v:.2} x price {p:.4} is {}, but the statement prints {}",
                    money(expected),
                    money(gv)
                ));
                evidence.insert("expected_gross_value".into(), json!(round2(expected)));
            }
        }
        if let (Some(gv), Some(d), Some(og)) = (line.gross_value, line.decimal, line.owner_gross) {
            let expected = gv * d;
            if (expected - og).abs() > (og.abs() * tol / 2.0).max(0.05) {
                problems.push(format!(
                    "{} x your decimal {d:.8} is {}, but your share prints as {}",
                    money(gv),
                    money(expected),
                    money(og)
                ));
                evidence.insert("expected_owner_gross".into(), json!(round2(expected)));
                evidence.insert("printed_owner_gross".into(), json!(og));
            }
        }
        if let (Some(og), Some(t), Some(d), Some(n)) = (
            line.owner_gross,
            line.owner_taxes,
            line.owner_deductions,
            line.owner_net,
        ) {
            let expected = og - t - d;
            if (expected - n).abs() > 0.05 {
                problems.push(format!(
                    "{} gross minus {} taxes and {} deductions is {}, but net prints as {}",
                    money(og),
                    money(t),
                    money(d),
                    money(expected),
                    money(n)
                ));
                evidence.insert("expected_net".into(), json!(round2(expected)));
            }
        }
        if problems.is_empty() {
            continue;
        }
        let st = &cx.l.statements[&line.statement_id];
        let w = cx.well(line.well_id);
        let op = cx.op(line.operator_id);
        flags.push(NewFlag {
            fingerprint: format!(
                "math_error|{}|{}|{}|{}|{}|{}",
                op.key, st.dedupe_key, w.key, line.prod_month, line.product, line.interest_type
            ),
            rule: "math_error",
            severity: "medium",
            operator_id: op.id,
            well_id: Some(w.id),
            statement_id: Some(st.id),
            period: Some(line.prod_month.clone()),
            title: format!(
                "Numbers don't add up: {} {} {}",
                w.name,
                product_label(&line.product),
                month_short(&line.prod_month)
            ),
            detail: format!(
                "On {} from {}, the {} line for {} production of {}: {}.",
                cx.check_ref(st),
                op.name,
                product_label(&line.product),
                month_label(&line.prod_month),
                cx.well_ref(w),
                problems.join("; ")
            ),
            question: format!(
                "On {}, the {} line for {} production of {} does not add up: {}. Could you check \
                 the calculation and correct my payment if needed?{}",
                cx.check_ref(st),
                product_label(&line.product),
                month_short(&line.prod_month),
                cx.well_ref(w),
                problems.join("; "),
                cx.owner_ref(op)
            ),
            evidence: Value::Object(evidence),
        });
        let _ = line.id;
    }
}

fn price_outliers(cx: &Ctx, flags: &mut Vec<NewFlag>) {
    // (operator, product, month) -> well -> (gross value, volume, statement)
    type WellPrices = BTreeMap<i64, (f64, f64, i64)>;
    let mut groups: BTreeMap<(i64, String, String), WellPrices> = BTreeMap::new();
    for line in &cx.l.lines {
        let (Some(gv), Some(v)) = (line.gross_value, line.volume) else {
            continue;
        };
        if gv <= 0.0 || v <= 0.0 {
            continue;
        }
        let e = groups
            .entry((
                line.operator_id,
                line.product.clone(),
                line.prod_month.clone(),
            ))
            .or_default()
            .entry(line.well_id)
            .or_insert((0.0, 0.0, line.statement_id));
        e.0 += gv;
        e.1 += v;
    }
    let cut = cx.s.price_outlier_pct / 100.0;
    for ((op_id, product, month), wells) in groups {
        if wells.len() < 2 {
            continue;
        }
        let prices: Vec<(i64, f64, i64)> = wells
            .iter()
            .map(|(w, (gv, v, st))| (*w, gv / v, *st))
            .collect();
        for (well_id, price, st_id) in &prices {
            let mut others: Vec<f64> = prices
                .iter()
                .filter(|(w, ..)| w != well_id)
                .map(|(_, p, _)| *p)
                .collect();
            let Some(med) = median(&mut others) else {
                continue;
            };
            if *price >= med * (1.0 - cut) {
                continue;
            }
            let w = cx.well(*well_id);
            let op = cx.op(op_id);
            let (_, vol, _) = wells[well_id];
            let shortfall = (med - price) * vol;
            flags.push(NewFlag {
                fingerprint: format!("price_outlier|{}|{}|{}|{}", op.key, w.key, product, month),
                rule: "price_outlier",
                severity: "low",
                operator_id: op_id,
                well_id: Some(*well_id),
                statement_id: Some(*st_id),
                period: Some(month.clone()),
                title: format!(
                    "Low {} price on {} for {}",
                    product_label(&product),
                    w.name,
                    month_short(&month)
                ),
                detail: format!(
                    "{} paid {:.2} per unit for {} {} production on {}, {} below the {:.2} it paid \
                     on your other wells that month. At the usual price the well's {} would have \
                     been worth about {} more (before your decimal).",
                    op.name,
                    price,
                    month_label(&month),
                    product_label(&product),
                    cx.well_ref(w),
                    pct((med - price) / med),
                    med,
                    product_label(&product),
                    money(shortfall)
                ),
                question: format!(
                    "For {} production, the {} price on {} was {:.2}, while my other wells with \
                     you were paid about {:.2}. Why was this well's price lower that month?{}",
                    month_short(&month),
                    product_label(&product),
                    cx.well_ref(w),
                    price,
                    med,
                    cx.owner_ref(op)
                ),
                evidence: json!({ "price": price, "typical_price": med, "gap_pct": (med - price) / med * 100.0 }),
            });
        }
    }
}

/// Run every rule over the current ledger.
pub fn compute(conn: &Connection, settings: &Settings) -> Result<Vec<NewFlag>> {
    let ledger = load(conn)?;
    let cx = Ctx {
        l: &ledger,
        s: settings,
    };
    let mut flags = vec![];
    decimal_changed(&cx, &mut flags);
    missing_months(&cx, &mut flags);
    wells_stopped(&cx, &mut flags);
    check_mismatch(&cx, &mut flags);
    payments(&cx, &mut flags);
    form1099(&cx, &mut flags);
    deductions(&cx, &mut flags);
    new_deductions(&cx, &mut flags);
    math_errors(&cx, &mut flags);
    price_outliers(&cx, &mut flags);
    Ok(flags)
}

/// Recompute flags and store them, keeping the owner's status and notes.
pub fn run(conn: &mut Connection, settings: &Settings) -> Result<AnalysisSummary> {
    let flags = compute(conn, settings)?;
    let now = now_iso();
    let tx = conn.transaction()?;
    tx.execute("UPDATE flags SET active = 0", [])?;
    let mut new = 0;
    {
        let mut exists = tx.prepare("SELECT 1 FROM flags WHERE fingerprint = ?1")?;
        let mut upsert = tx.prepare(
            "INSERT INTO flags (fingerprint, rule, severity, operator_id, well_id, statement_id,
                period, title, detail, question, evidence, status, active, first_seen, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'open', 1, ?12, ?12)
             ON CONFLICT(fingerprint) DO UPDATE SET
                rule = excluded.rule, severity = excluded.severity,
                operator_id = excluded.operator_id, well_id = excluded.well_id,
                statement_id = excluded.statement_id, period = excluded.period,
                title = excluded.title, question = excluded.question,
                evidence = excluded.evidence, active = 1,
                updated_at = CASE WHEN flags.detail = excluded.detail THEN flags.updated_at
                                  ELSE excluded.updated_at END,
                detail = excluded.detail",
        )?;
        for f in &flags {
            if !exists.exists([&f.fingerprint])? {
                new += 1;
            }
            upsert.execute(params![
                f.fingerprint,
                f.rule,
                f.severity,
                f.operator_id,
                f.well_id,
                f.statement_id,
                f.period,
                f.title,
                f.detail,
                f.question,
                f.evidence.to_string(),
                now
            ])?;
        }
    }
    let open: i64 = tx.query_row(
        "SELECT COUNT(*) FROM flags WHERE active = 1 AND status IN ('open', 'asked')",
        [],
        |r| r.get(0),
    )?;
    tx.commit()?;
    Ok(AnalysisSummary {
        active: flags.len(),
        new,
        open: open as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::ingest::tests::{line_json, load as ingest_json, statement_json};

    fn line_dec(well: &str, month: &str, product: &str, gross: f64, dec: f64) -> String {
        format!(
            r#"{{"prod_month":"{month}","product":"{product}","property_no":"{well}","well_name":"WELL {well}",
              "interest_type":"RI","decimal":{dec},"volume":100.0,"unit":"BBL","price":{price},
              "gross_value":{gv},"owner_gross":{gross},"owner_taxes":0.0,"owner_deductions":0.0,"owner_net":{gross},"charges":[]}}"#,
            gv = gross / dec,
            price = gross / dec / 100.0
        )
    }

    fn setup(statements: &[String]) -> Connection {
        let mut conn = db::open_in_memory().unwrap();
        for s in statements {
            assert_eq!(ingest_json(&mut conn, s).status, "imported");
        }
        conn
    }

    fn rules(flags: &[NewFlag]) -> Vec<&str> {
        flags.iter().map(|f| f.rule).collect()
    }

    #[test]
    fn decimal_change_is_flagged_once_per_well_month() {
        let mut sts = vec![];
        for (i, (m, d)) in [
            ("2025-01", 0.004),
            ("2025-02", 0.004),
            ("2025-03", 0.0035),
            ("2025-04", 0.0035),
        ]
        .iter()
        .enumerate()
        {
            let lines = format!(
                "{},{}",
                line_dec("1", m, "oil", 100.0, *d),
                line_dec("1", m, "gas", 10.0, *d)
            );
            sts.push(statement_json(
                &format!("s{i}"),
                "Acme",
                &format!("{i}"),
                "2025-06-01",
                &lines,
            ));
        }
        let conn = setup(&sts);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let dec: Vec<&NewFlag> = flags
            .iter()
            .filter(|f| f.rule == "decimal_changed")
            .collect();
        assert_eq!(dec.len(), 1);
        assert_eq!(dec[0].period.as_deref(), Some("2025-03"));
        assert_eq!(dec[0].severity, "high");
        assert!(dec[0].detail.contains("oil and gas"));
        assert!(dec[0].question.contains("0.00400000 to 0.00350000"));
        assert!(dec[0].question.contains("My owner number with you is 9."));
    }

    #[test]
    fn missing_month_and_stopped_well() {
        let mut sts = vec![];
        let months = [
            "2025-01", "2025-02", "2025-04", "2025-05", "2025-06", "2025-07", "2025-08",
        ];
        for (i, m) in months.iter().enumerate() {
            let mut lines = vec![line_json("A", m, "oil", 10.0, 0.0, 10.0)];
            if i < 3 {
                lines.push(line_json("B", m, "oil", 10.0, 0.0, 10.0));
            }
            sts.push(statement_json(
                &format!("s{i}"),
                "Acme",
                &format!("{i}"),
                "2025-09-01",
                &lines.join(","),
            ));
        }
        let conn = setup(&sts);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let missing: Vec<&NewFlag> = flags.iter().filter(|f| f.rule == "missing_month").collect();
        // A misses 2025-03; B misses 2025-03 too (paid 01, 02, 04).
        assert_eq!(missing.len(), 2);
        assert!(missing
            .iter()
            .all(|f| f.period.as_deref() == Some("2025-03")));
        let stopped: Vec<&NewFlag> = flags.iter().filter(|f| f.rule == "well_stopped").collect();
        assert_eq!(stopped.len(), 1);
        assert!(stopped[0].title.contains("WELL B"));
    }

    #[test]
    fn check_and_deposit_mismatches() {
        let mut conn = db::open_in_memory().unwrap();
        let json = statement_json(
            "s1",
            "Acme",
            "100",
            "2025-03-01",
            &line_json("1", "2025-01", "oil", 10.0, 0.0, 10.0),
        )
        .replace(r#""check_amount":null"#, r#""check_amount":9.5"#);
        ingest_json(&mut conn, &json);
        let json2 = statement_json(
            "s2",
            "Acme",
            "101",
            "2025-04-01",
            &line_json("1", "2025-02", "oil", 20.0, 0.0, 20.0),
        );
        ingest_json(&mut conn, &json2);
        let json3 = statement_json(
            "s3",
            "Acme",
            "102",
            "2025-05-01",
            &line_json("1", "2025-03", "oil", 30.0, 0.0, 30.0),
        );
        ingest_json(&mut conn, &json3);
        let deposits = r#"{"ok":true,"source":{"path":"/b.csv","file_name":"b.csv","sha256":"b","kind":"csv"},
          "parser":{"id":"bank-deposits","name":"Bank","version":"1.0.0","confidence":0.8},
          "documents":[{"kind":"deposits","deposits":[
            {"date":"2025-03-03","amount":9.5,"payer":"ACME","reference":"CHECK 100","check_no":"100"},
            {"date":"2025-04-03","amount":15.0,"payer":"ACME","reference":"CHECK 0101","check_no":"0101"},
            {"date":"2025-07-01","amount":1.0,"payer":"OTHER","reference":"X","check_no":null}]}],"warnings":[]}"#;
        ingest_json(&mut conn, deposits);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let r = rules(&flags);
        assert!(r.contains(&"check_mismatch"), "{r:?}");
        assert!(r.contains(&"payment_mismatch"), "{r:?}");
        assert!(r.contains(&"payment_missing"), "{r:?}");
        let cm = flags.iter().find(|f| f.rule == "check_mismatch").unwrap();
        assert!(cm.question.contains("$9.50") && cm.question.contains("$10.00"));
        let pm = flags.iter().find(|f| f.rule == "payment_mismatch").unwrap();
        assert!(pm.title.contains("$5.00 short"));
    }

    #[test]
    fn form_1099_mismatch_and_match() {
        let mut conn = db::open_in_memory().unwrap();
        ingest_json(
            &mut conn,
            &statement_json(
                "s1",
                "Acme Oil",
                "1",
                "2025-03-01",
                &line_json("1", "2025-01", "oil", 100.0, 10.0, 90.0),
            ),
        );
        let form = |sha: &str, payer: &str, amount: f64| {
            format!(
                r#"{{"ok":true,"source":{{"path":"/f.pdf","file_name":"f.pdf","sha256":"{sha}","kind":"pdf"}},
                 "parser":{{"id":"form-1099-misc","name":"1099","version":"1.0.0","confidence":0.95}},
                 "documents":[{{"kind":"tax_form","payer_name":"{payer}","tax_year":2025,"royalties":{amount}}}],"warnings":[]}}"#
            )
        };
        ingest_json(&mut conn, &form("f1", "ACME OIL, INC.", 150.0));
        let flags = compute(&conn, &Settings::default()).unwrap();
        let f = flags
            .iter()
            .find(|f| f.rule == "form1099_mismatch")
            .unwrap();
        assert!(f.title.contains("over-reports by $50.00"), "{}", f.title);

        // A 1099 that reports gross after deductions matches.
        let mut conn = db::open_in_memory().unwrap();
        ingest_json(
            &mut conn,
            &statement_json(
                "s1",
                "Acme Oil",
                "1",
                "2025-03-01",
                &line_json("1", "2025-01", "oil", 100.0, 10.0, 90.0),
            ),
        );
        ingest_json(&mut conn, &form("f2", "Acme Oil", 90.0));
        let flags = compute(&conn, &Settings::default()).unwrap();
        assert!(!rules(&flags).contains(&"form1099_mismatch"));
    }

    #[test]
    fn deduction_rules() {
        let shares = [0.01, 0.02, 0.03, 0.05, 0.07, 0.1, 0.12, 0.3, 0.32];
        let mut sts = vec![];
        for (i, s) in shares.iter().enumerate() {
            let m = format!("2025-{:02}", i + 1);
            let mut line = line_json("1", &m, "gas", 100.0, 100.0 * s, 100.0 * (1.0 - s));
            if i >= 6 {
                line = line.replace(
                    r#""charges":["#,
                    r#""charges":[{"kind":"deduction","category":"marketing","label":"Marketing Fee","amount":1.0},"#,
                );
            }
            sts.push(statement_json(
                &format!("s{i}"),
                "Acme",
                &format!("{i}"),
                "2025-12-01",
                &line,
            ));
        }
        let conn = setup(&sts);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let r = rules(&flags);
        assert_eq!(
            r.iter().filter(|x| **x == "deduction_jump").count(),
            1,
            "{r:?}"
        );
        assert!(r.contains(&"deduction_creep"));
        assert!(!r.contains(&"deduction_high"), "creep supersedes high");
        let new = flags.iter().find(|f| f.rule == "deduction_new").unwrap();
        assert_eq!(new.period.as_deref(), Some("2025-07"));
        assert!(new.title.contains("Marketing Fee"));
    }

    #[test]
    fn steady_high_deductions_flag_once() {
        let mut sts = vec![];
        for i in 0..6 {
            let m = format!("2025-{:02}", i + 1);
            sts.push(statement_json(
                &format!("s{i}"),
                "Acme",
                &format!("{i}"),
                "2025-12-01",
                &line_json("1", &m, "gas", 100.0, 35.0, 65.0),
            ));
        }
        let conn = setup(&sts);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let high: Vec<&NewFlag> = flags
            .iter()
            .filter(|f| f.rule == "deduction_high")
            .collect();
        assert_eq!(high.len(), 1);
        assert_eq!(high[0].period.as_deref(), Some("2025-01"));
    }

    #[test]
    fn math_and_price_outliers() {
        let bad_owner = r#"{"prod_month":"2025-01","product":"oil","property_no":"1","well_name":"WELL 1",
            "interest_type":"RI","decimal":0.01,"volume":100.0,"unit":"BBL","price":70.0,
            "gross_value":7000.0,"owner_gross":73.0,"owner_taxes":0.0,"owner_deductions":0.0,"owner_net":73.0,"charges":[]}"#;
        let cheap = r#"{"prod_month":"2025-01","product":"oil","property_no":"2","well_name":"WELL 2",
            "interest_type":"RI","decimal":0.01,"volume":100.0,"unit":"BBL","price":40.0,
            "gross_value":4000.0,"owner_gross":40.0,"owner_taxes":0.0,"owner_deductions":0.0,"owner_net":40.0,"charges":[]}"#;
        let conn = setup(&[statement_json(
            "s1",
            "Acme",
            "1",
            "2025-03-01",
            &format!("{bad_owner},{cheap}"),
        )]);
        let flags = compute(&conn, &Settings::default()).unwrap();
        let math: Vec<&NewFlag> = flags.iter().filter(|f| f.rule == "math_error").collect();
        assert_eq!(math.len(), 1);
        assert!(math[0].detail.contains("$70.00"));
        let low: Vec<&NewFlag> = flags.iter().filter(|f| f.rule == "price_outlier").collect();
        assert_eq!(low.len(), 1);
        assert!(low[0].title.contains("WELL 2"));
    }

    #[test]
    fn run_preserves_status_and_deactivates_resolved_conditions() {
        let mut conn = db::open_in_memory().unwrap();
        let json = statement_json(
            "s1",
            "Acme",
            "100",
            "2025-03-01",
            &line_json("1", "2025-01", "oil", 10.0, 0.0, 10.0),
        )
        .replace(r#""check_amount":null"#, r#""check_amount":9.0"#);
        ingest_json(&mut conn, &json);
        let s = Settings::default();
        let first = run(&mut conn, &s).unwrap();
        assert_eq!((first.active, first.new), (1, 1));
        conn.execute("UPDATE flags SET status = 'asked', note = 'emailed'", [])
            .unwrap();
        let again = run(&mut conn, &s).unwrap();
        assert_eq!((again.active, again.new, again.open), (1, 0, 1));
        let (status, note): (String, String) = conn
            .query_row("SELECT status, note FROM flags", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((status.as_str(), note.as_str()), ("asked", "emailed"));
        let loose = Settings {
            check_tolerance: 5.0,
            ..Settings::default()
        };
        let after = run(&mut conn, &loose).unwrap();
        assert_eq!(after.active, 0);
        let active: i64 = conn
            .query_row("SELECT active FROM flags", [], |r| r.get(0))
            .unwrap();
        assert_eq!(active, 0);
    }

    #[test]
    fn labels() {
        assert_eq!(rule_label("missing_month"), "Missing month");
        assert_eq!(rule_label("nope"), "Flag");
        assert_eq!(
            join_words(&["a".into(), "b".into(), "c".into()]),
            "a, b, and c"
        );
    }
}
