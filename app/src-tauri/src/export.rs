//! Exports for an accountant or attorney: CSV ledger, Excel workbook, a printable HTML
//! report, letters to operators, and a full database backup.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, FormatAlign, Workbook, Worksheet};

use crate::build_info::VERSION;
use crate::error::{AppError, Result};
use crate::ledger::{self, FlagRow};
use crate::settings::Settings;
use crate::util::{date_us, money, month_short, pct, round2};

struct LedgerLine {
    operator: String,
    property_no: Option<String>,
    well: String,
    county: Option<String>,
    state: Option<String>,
    check_no: Option<String>,
    check_date: Option<String>,
    month: String,
    product: String,
    interest_type: String,
    decimal: Option<f64>,
    volume: Option<f64>,
    unit: Option<String>,
    price: Option<f64>,
    gross_value: Option<f64>,
    owner_gross: Option<f64>,
    taxes: Option<f64>,
    deductions: Option<f64>,
    net: Option<f64>,
    detail: String,
    source: String,
}

fn ledger_lines(conn: &Connection) -> Result<Vec<LedgerLine>> {
    let mut stmt = conn.prepare(
        "SELECT o.name, w.property_no, w.name, w.county, w.state, s.check_no, s.check_date,
                l.prod_month, l.product, l.interest_type, l.decimal, l.volume, l.unit, l.price,
                l.gross_value, l.owner_gross, l.owner_taxes, l.owner_deductions, l.owner_net,
                (SELECT GROUP_CONCAT(c.label || ' ' || printf('%.2f', c.amount), '; ')
                   FROM charges c WHERE c.line_id = l.id),
                src.file_name
         FROM lines l
         JOIN statements s ON s.id = l.statement_id
         JOIN operators o ON o.id = s.operator_id
         JOIN wells w ON w.id = l.well_id
         JOIN sources src ON src.id = s.source_id
         ORDER BY o.name, w.name, l.prod_month, l.product, s.check_date",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LedgerLine {
                operator: r.get(0)?,
                property_no: r.get(1)?,
                well: r.get(2)?,
                county: r.get(3)?,
                state: r.get(4)?,
                check_no: r.get(5)?,
                check_date: r.get(6)?,
                month: r.get(7)?,
                product: r.get(8)?,
                interest_type: r.get(9)?,
                decimal: r.get(10)?,
                volume: r.get(11)?,
                unit: r.get(12)?,
                price: r.get(13)?,
                gross_value: r.get(14)?,
                owner_gross: r.get(15)?,
                taxes: r.get(16)?,
                deductions: r.get(17)?,
                net: r.get(18)?,
                detail: r.get::<_, Option<String>>(19)?.unwrap_or_default(),
                source: r.get(20)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

const LEDGER_HEADERS: [&str; 21] = [
    "Operator",
    "Property no.",
    "Well",
    "County",
    "State",
    "Check no.",
    "Check date",
    "Production month",
    "Product",
    "Interest type",
    "Decimal interest",
    "Volume",
    "Unit",
    "Price",
    "Well gross value",
    "Owner gross",
    "Owner taxes",
    "Owner deductions",
    "Owner net",
    "Taxes and deductions detail",
    "Source file",
];

fn opt(v: Option<f64>, places: usize) -> String {
    v.map(|x| format!("{x:.places$}")).unwrap_or_default()
}

pub fn ledger_csv(conn: &Connection, path: &Path) -> Result<usize> {
    let rows = ledger_lines(conn)?;
    let mut w = csv::Writer::from_path(path)?;
    w.write_record(LEDGER_HEADERS)?;
    for r in &rows {
        w.write_record([
            r.operator.clone(),
            r.property_no.clone().unwrap_or_default(),
            r.well.clone(),
            r.county.clone().unwrap_or_default(),
            r.state.clone().unwrap_or_default(),
            r.check_no.clone().unwrap_or_default(),
            r.check_date.clone().unwrap_or_default(),
            r.month.clone(),
            r.product.clone(),
            r.interest_type.clone(),
            opt(r.decimal, 8),
            opt(r.volume, 2),
            r.unit.clone().unwrap_or_default(),
            opt(r.price, 4),
            opt(r.gross_value, 2),
            opt(r.owner_gross, 2),
            opt(r.taxes, 2),
            opt(r.deductions, 2),
            opt(r.net, 2),
            r.detail.clone(),
            r.source.clone(),
        ])?;
    }
    w.flush()?;
    Ok(rows.len())
}

pub fn flags_csv(conn: &Connection, path: &Path) -> Result<usize> {
    let flags = ledger::flags(conn, false)?;
    let mut w = csv::Writer::from_path(path)?;
    w.write_record([
        "Severity",
        "Status",
        "Type",
        "Operator",
        "Well",
        "Period",
        "Title",
        "What we found",
        "Question for the operator",
        "Your note",
    ])?;
    for f in &flags {
        w.write_record([
            f.severity.as_str(),
            f.status.as_str(),
            f.rule_label.as_str(),
            f.operator_name.as_deref().unwrap_or(""),
            f.well_name.as_deref().unwrap_or(""),
            f.period.as_deref().unwrap_or(""),
            f.title.as_str(),
            f.detail.as_str(),
            f.question.as_str(),
            f.note.as_deref().unwrap_or(""),
        ])?;
    }
    w.flush()?;
    Ok(flags.len())
}

// ------------------------------------------------------------------ workbook

enum Cell {
    Text(String),
    Money(Option<f64>),
    Num(Option<f64>, &'static str),
    Pct(Option<f64>),
}

struct Formats {
    header: Format,
    money: Format,
    pct: Format,
    title: Format,
}

fn formats() -> Formats {
    Formats {
        header: Format::new()
            .set_bold()
            .set_background_color(Color::RGB(0x1F3A5F))
            .set_font_color(Color::White)
            .set_align(FormatAlign::Center)
            .set_text_wrap(),
        money: Format::new().set_num_format("$#,##0.00;[Red]-$#,##0.00"),
        pct: Format::new().set_num_format("0.0%"),
        title: Format::new().set_bold().set_font_size(14),
    }
}

fn table(
    ws: &mut Worksheet,
    f: &Formats,
    start_row: u32,
    headers: &[(&str, f64)],
    rows: &[Vec<Cell>],
) -> Result<()> {
    for (c, (h, width)) in headers.iter().enumerate() {
        ws.write_string_with_format(start_row, c as u16, *h, &f.header)?;
        ws.set_column_width(c as u16, *width)?;
    }
    for (i, row) in rows.iter().enumerate() {
        let r = start_row + 1 + i as u32;
        for (c, cell) in row.iter().enumerate() {
            let c = c as u16;
            match cell {
                Cell::Text(s) => {
                    ws.write_string(r, c, s)?;
                }
                Cell::Money(Some(v)) => {
                    ws.write_number_with_format(r, c, *v, &f.money)?;
                }
                Cell::Pct(Some(v)) => {
                    ws.write_number_with_format(r, c, *v, &f.pct)?;
                }
                Cell::Num(Some(v), fmt) => {
                    ws.write_number_with_format(r, c, *v, &Format::new().set_num_format(*fmt))?;
                }
                _ => {}
            }
        }
    }
    let last_row = start_row + rows.len() as u32;
    if !headers.is_empty() {
        ws.autofilter(
            start_row,
            0,
            last_row.max(start_row),
            headers.len() as u16 - 1,
        )?;
        ws.set_freeze_panes(start_row + 1, 0)?;
    }
    Ok(())
}

fn t(s: impl Into<String>) -> Cell {
    Cell::Text(s.into())
}

pub fn workbook(conn: &Connection, settings: &Settings, path: &Path) -> Result<()> {
    let f = formats();
    let mut wb = Workbook::new();

    // Summary by operator and year (check date).
    {
        let ws = wb.add_worksheet();
        ws.set_name("Summary")?;
        ws.write_string_with_format(0, 0, "Wellstub royalty summary", &f.title)?;
        ws.write_string(
            1,
            0,
            format!(
                "Generated {} by Wellstub {VERSION}. Amounts are the owner's share; years are by check date.",
                chrono::Local::now().format("%Y-%m-%d")
            ),
        )?;
        let mut stmt = conn.prepare(
            "SELECT o.name, substr(s.check_date,1,4), COUNT(DISTINCT s.id),
                    SUM(COALESCE(l.owner_gross,0)), SUM(COALESCE(l.owner_taxes,0)),
                    SUM(COALESCE(l.owner_deductions,0)), SUM(COALESCE(l.owner_net,0))
             FROM statements s JOIN operators o ON o.id = s.operator_id
             JOIN lines l ON l.statement_id = s.id
             GROUP BY o.name, substr(s.check_date,1,4) ORDER BY 2 DESC, 1",
        )?;
        let rows: Vec<Vec<Cell>> = stmt
            .query_map([], |r| {
                let g: f64 = r.get(3)?;
                let d: f64 = r.get(5)?;
                Ok(vec![
                    t(r.get::<_, String>(0)?),
                    t(r.get::<_, Option<String>>(1)?.unwrap_or_default()),
                    Cell::Num(Some(r.get::<_, i64>(2)? as f64), "0"),
                    Cell::Money(Some(round2(g))),
                    Cell::Money(Some(round2(r.get(4)?))),
                    Cell::Money(Some(round2(d))),
                    Cell::Money(Some(round2(r.get(6)?))),
                    Cell::Pct((g > 0.0).then(|| d / g)),
                ])
            })?
            .collect::<std::result::Result<_, _>>()?;
        table(
            ws,
            &f,
            3,
            &[
                ("Operator", 34.0),
                ("Year", 8.0),
                ("Statements", 11.0),
                ("Gross", 14.0),
                ("Taxes", 13.0),
                ("Deductions", 13.0),
                ("Net", 14.0),
                ("Deduction share", 11.0),
            ],
            &rows,
        )?;
    }

    // Full ledger.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Ledger")?;
        let rows: Vec<Vec<Cell>> = ledger_lines(conn)?
            .into_iter()
            .map(|r| {
                vec![
                    t(r.operator),
                    t(r.property_no.unwrap_or_default()),
                    t(r.well),
                    t(r.county.unwrap_or_default()),
                    t(r.state.unwrap_or_default()),
                    t(r.check_no.unwrap_or_default()),
                    t(r.check_date.unwrap_or_default()),
                    t(r.month),
                    t(r.product),
                    t(r.interest_type),
                    Cell::Num(r.decimal, "0.00000000"),
                    Cell::Num(r.volume, "#,##0.00"),
                    t(r.unit.unwrap_or_default()),
                    Cell::Num(r.price, "#,##0.0000"),
                    Cell::Money(r.gross_value),
                    Cell::Money(r.owner_gross),
                    Cell::Money(r.taxes),
                    Cell::Money(r.deductions),
                    Cell::Money(r.net),
                    t(r.detail),
                    t(r.source),
                ]
            })
            .collect();
        let widths = [
            28.0, 12.0, 22.0, 12.0, 6.0, 11.0, 11.0, 10.0, 8.0, 8.0, 12.0, 12.0, 6.0, 10.0, 14.0,
            12.0, 12.0, 12.0, 12.0, 50.0, 30.0,
        ];
        let headers: Vec<(&str, f64)> = LEDGER_HEADERS.iter().copied().zip(widths).collect();
        table(ws, &f, 0, &headers, &rows)?;
    }

    // Statements.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Statements")?;
        let rows: Vec<Vec<Cell>> = ledger::statements(conn)?
            .into_iter()
            .map(|s| {
                vec![
                    t(s.operator_name),
                    t(s.check_no.unwrap_or_default()),
                    t(s.check_date.unwrap_or_default()),
                    Cell::Money(s.check_amount),
                    Cell::Money(Some(s.lines_total)),
                    Cell::Money(s.difference),
                    Cell::Money(Some(s.gross)),
                    Cell::Money(Some(s.deductions)),
                    t(s.deposit_date.unwrap_or_default()),
                    Cell::Money(s.deposit_amount),
                    Cell::Num(Some(s.line_count as f64), "0"),
                    t(s.source_file),
                ]
            })
            .collect();
        table(
            ws,
            &f,
            0,
            &[
                ("Operator", 30.0),
                ("Check no.", 11.0),
                ("Check date", 11.0),
                ("Check amount", 13.0),
                ("Lines total", 13.0),
                ("Difference", 11.0),
                ("Gross", 13.0),
                ("Deductions", 12.0),
                ("Deposit date", 12.0),
                ("Deposit amount", 13.0),
                ("Lines", 7.0),
                ("Source file", 34.0),
            ],
            &rows,
        )?;
    }

    // Deductions by type, operator and year.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Deductions")?;
        let mut stmt = conn.prepare(
            "SELECT o.name, substr(l.prod_month,1,4), c.kind, MIN(c.label), SUM(c.amount)
             FROM charges c JOIN lines l ON l.id = c.line_id
             JOIN statements s ON s.id = l.statement_id JOIN operators o ON o.id = s.operator_id
             GROUP BY o.name, substr(l.prod_month,1,4), c.kind, c.category
             ORDER BY o.name, 2, c.kind DESC, SUM(c.amount) DESC",
        )?;
        let rows: Vec<Vec<Cell>> = stmt
            .query_map([], |r| {
                Ok(vec![
                    t(r.get::<_, String>(0)?),
                    t(r.get::<_, String>(1)?),
                    t(r.get::<_, String>(2)?),
                    t(r.get::<_, String>(3)?),
                    Cell::Money(Some(round2(r.get(4)?))),
                ])
            })?
            .collect::<std::result::Result<_, _>>()?;
        table(
            ws,
            &f,
            0,
            &[
                ("Operator", 30.0),
                ("Production year", 10.0),
                ("Kind", 10.0),
                ("Charge", 24.0),
                ("Amount", 14.0),
            ],
            &rows,
        )?;
    }

    // 1099 reconciliation.
    {
        let ws = wb.add_worksheet();
        ws.set_name("1099 check")?;
        let rows: Vec<Vec<Cell>> = ledger::tax_years(conn, settings)?
            .into_iter()
            .map(|r| {
                vec![
                    t(r.operator_name),
                    Cell::Num(Some(r.tax_year as f64), "0"),
                    t(r.form.unwrap_or_default()),
                    Cell::Money(r.reported),
                    Cell::Money(Some(r.ledger_gross)),
                    Cell::Money(Some(r.ledger_gross - r.ledger_deductions)),
                    Cell::Money(Some(r.ledger_net)),
                    Cell::Money(r.difference),
                    t(match r.status.as_str() {
                        "match" => "Matches",
                        "mismatch" => "Does not match",
                        "no_form" => "No 1099 loaded",
                        _ => "No statements loaded",
                    }),
                ]
            })
            .collect();
        table(
            ws,
            &f,
            0,
            &[
                ("Payer", 30.0),
                ("Tax year", 9.0),
                ("Form", 11.0),
                ("1099 royalties", 14.0),
                ("Statements gross", 15.0),
                ("Gross less deductions", 16.0),
                ("Statements net", 14.0),
                ("1099 minus gross", 14.0),
                ("Result", 20.0),
            ],
            &rows,
        )?;
    }

    // Flags.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Flags")?;
        let rows: Vec<Vec<Cell>> = ledger::flags(conn, false)?
            .into_iter()
            .map(|f| {
                vec![
                    t(f.severity),
                    t(f.status),
                    t(f.rule_label),
                    t(f.operator_name.unwrap_or_default()),
                    t(f.well_name.unwrap_or_default()),
                    t(f.period.unwrap_or_default()),
                    t(f.title),
                    t(f.detail),
                    t(f.question),
                    t(f.note.unwrap_or_default()),
                ]
            })
            .collect();
        table(
            ws,
            &f,
            0,
            &[
                ("Severity", 9.0),
                ("Status", 9.0),
                ("Type", 22.0),
                ("Operator", 26.0),
                ("Well", 20.0),
                ("Period", 9.0),
                ("Title", 40.0),
                ("What we found", 70.0),
                ("Question for the operator", 70.0),
                ("Note", 30.0),
            ],
            &rows,
        )?;
    }

    wb.save(path)?;
    Ok(())
}

// ------------------------------------------------------------------ HTML report

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const SERIES: [&str; 8] = [
    "#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647",
];

/// A static line chart of each operator's deduction share by production month.
fn share_chart(ov: &ledger::Overview) -> String {
    let months: Vec<&str> = ov.monthly.iter().map(|m| m.month.as_str()).collect();
    if months.len() < 2 {
        return String::new();
    }
    let (w, h, left, right, top, bottom) = (720.0, 260.0, 44.0, 150.0, 16.0, 30.0);
    let pw = w - left - right;
    let ph = h - top - bottom;
    let max_share = ov
        .operators
        .iter()
        .flat_map(|o| o.points.iter().filter_map(|p| p.share))
        .fold(0.1_f64, f64::max);
    let ymax = ((max_share * 10.0).ceil() / 10.0).min(1.0);
    let x = |i: usize| left + pw * i as f64 / (months.len() - 1) as f64;
    let y = |v: f64| top + ph * (1.0 - v / ymax);
    let mut svg = format!(
        r#"<svg viewBox="0 0 {w} {h}" width="100%" role="img" aria-label="Deduction share by month" style="font:11px system-ui,sans-serif">"#
    );
    let steps = (ymax * 10.0).round() as i32;
    for k in 0..=steps {
        let v = k as f64 / 10.0;
        let _ = write!(
            svg,
            r##"<line x1="{left}" x2="{}" y1="{y}" y2="{y}" stroke="#e7e7e7"/><text x="{}" y="{}" text-anchor="end" fill="#666">{:.0}%</text>"##,
            left + pw,
            left - 6.0,
            y(v) + 4.0,
            v * 100.0,
            y = y(v)
        );
    }
    for (i, m) in months.iter().enumerate() {
        if i % 3 == 0 || i == months.len() - 1 {
            let _ = write!(
                svg,
                r##"<text x="{}" y="{}" text-anchor="middle" fill="#666">{}</text>"##,
                x(i),
                h - 10.0,
                month_short(m)
            );
        }
    }
    for (k, op) in ov.operators.iter().enumerate() {
        let color = SERIES[k % SERIES.len()];
        let pts: Vec<(f64, f64)> = op
            .points
            .iter()
            .filter_map(|p| {
                let i = months.iter().position(|m| *m == p.month)?;
                Some((x(i), y(p.share?)))
            })
            .collect();
        if pts.is_empty() {
            continue;
        }
        let d: Vec<String> = pts.iter().map(|(a, b)| format!("{a:.1},{b:.1}")).collect();
        let _ = write!(
            svg,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="2" stroke-linejoin="round"/>"#,
            d.join(" ")
        );
        let (lx, ly) = pts[pts.len() - 1];
        let _ = write!(
            svg,
            r##"<circle cx="{lx:.1}" cy="{ly:.1}" r="4" fill="{color}" stroke="#fff" stroke-width="2"/><text x="{}" y="{}" fill="#191919">{} {}</text>"##,
            lx + 8.0,
            ly + 4.0,
            esc(&op.name),
            op.latest_share.map(pct).unwrap_or_default()
        );
    }
    svg.push_str("</svg>");
    svg
}

pub fn report_html(conn: &Connection, settings: &Settings) -> Result<String> {
    let ov = ledger::overview(conn)?;
    let flags: Vec<FlagRow> = ledger::flags(conn, false)?
        .into_iter()
        .filter(|f| f.status != "dismissed")
        .collect();
    let taxes = ledger::tax_years(conn, settings)?;
    let ops = ledger::operators(conn)?;
    let mut h = String::new();
    let owner = if settings.owner_name.trim().is_empty() {
        String::new()
    } else {
        format!(" for {}", esc(settings.owner_name.trim()))
    };
    let _ = write!(
        h,
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Royalty review{owner}</title>
<style>
body{{font:14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif;color:#191919;max-width:960px;margin:32px auto;padding:0 24px}}
h1{{font-size:26px;margin:0}} h2{{font-size:18px;margin:32px 0 8px;border-bottom:1px solid #e7e7e7;padding-bottom:4px}}
.muted{{color:#666}} table{{border-collapse:collapse;width:100%;font-size:12.5px;font-variant-numeric:tabular-nums}}
th,td{{text-align:left;padding:5px 8px;border-bottom:1px solid #eee;vertical-align:top}} th{{background:#f6f6f6}}
td.n,th.n{{text-align:right}} .flag{{border:1px solid #e7e7e7;border-radius:8px;padding:10px 14px;margin:10px 0;break-inside:avoid}}
.sev{{font-size:11px;font-weight:600;text-transform:uppercase;letter-spacing:.04em;padding:2px 6px;border-radius:4px}}
.high{{background:#fde8e8;color:#9b1c1c}} .medium{{background:#fef3e2;color:#8a4b00}} .low{{background:#eef2f7;color:#334}}
.q{{background:#f7f9fc;border-left:3px solid #257de0;padding:8px 12px;margin-top:8px}}
.kpis{{display:flex;gap:24px;flex-wrap:wrap;margin:16px 0}} .kpi b{{display:block;font-size:20px}}
@media print{{body{{margin:0;max-width:none}} h2{{break-after:avoid}}}}
</style></head><body>
<h1>Royalty review{owner}</h1>
<p class="muted">Prepared {} with Wellstub {VERSION} from {} statements, production {} to {}. All amounts are the owner's share.</p>"#,
        chrono::Local::now().format("%B %-d, %Y"),
        ov.counts.statements,
        ov.first_month
            .as_deref()
            .map(month_short)
            .unwrap_or_default(),
        ov.latest_month
            .as_deref()
            .map(month_short)
            .unwrap_or_default(),
    );
    let _ = write!(
        h,
        r#"<div class="kpis"><div class="kpi">Gross<b>{}</b></div><div class="kpi">Taxes<b>{}</b></div><div class="kpi">Deductions<b>{}</b></div><div class="kpi">Net paid<b>{}</b></div><div class="kpi">Deduction share<b>{}</b></div><div class="kpi">Open flags<b>{}</b></div></div>"#,
        money(ov.totals.gross),
        money(ov.totals.taxes),
        money(ov.totals.deductions),
        money(ov.totals.net),
        ov.totals.deduction_share.map(pct).unwrap_or("-".into()),
        ov.flag_counts.open + ov.flag_counts.asked
    );

    h.push_str("<h2>Deductions as a share of gross, by operator</h2>");
    h.push_str(&share_chart(&ov));

    h.push_str("<h2>Operators</h2><table><tr><th>Operator</th><th>Owner no.</th><th>Contact</th><th class=n>Statements</th><th class=n>Wells</th><th class=n>Net paid</th></tr>");
    for o in &ops {
        let contact = [
            o.contact_name.clone(),
            o.contact_email.clone(),
            o.contact_phone.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        let _ = write!(
            h,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td></tr>",
            esc(&o.name),
            esc(o.owner_no.as_deref().unwrap_or("")),
            esc(&contact),
            o.statements,
            o.wells,
            money(o.net)
        );
    }
    h.push_str("</table>");

    let _ = write!(h, "<h2>Flags and questions ({})</h2>", flags.len());
    if flags.is_empty() {
        h.push_str("<p class=muted>Nothing flagged.</p>");
    }
    for f in &flags {
        let _ = write!(
            h,
            r#"<div class="flag"><span class="sev {sev}">{sev}</span> <b>{}</b> <span class="muted">· {} · {} · status: {}</span><p>{}</p><div class="q"><b>Question for the operator:</b> {}</div>{}</div>"#,
            esc(&f.title),
            esc(f.operator_name.as_deref().unwrap_or("")),
            esc(&f.rule_label),
            esc(&f.status),
            esc(&f.detail),
            esc(&f.question),
            f.note
                .as_deref()
                .map(|n| format!("<p class=muted>Note: {}</p>", esc(n)))
                .unwrap_or_default(),
            sev = esc(&f.severity),
        );
    }

    h.push_str("<h2>1099 reconciliation</h2><table><tr><th>Payer</th><th>Year</th><th class=n>1099 royalties</th><th class=n>Statements gross</th><th class=n>Difference</th><th>Result</th></tr>");
    for r in &taxes {
        let _ = write!(
            h,
            "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td>{}</td></tr>",
            esc(&r.operator_name),
            r.tax_year,
            r.reported.map(money).unwrap_or("-".into()),
            money(r.ledger_gross),
            r.difference.map(money).unwrap_or("-".into()),
            match r.status.as_str() {
                "match" => "Matches",
                "mismatch" => "<b>Does not match</b>",
                "no_form" => "No 1099 loaded",
                _ => "No statements loaded",
            }
        );
    }
    h.push_str("</table>");

    h.push_str("<h2>By month</h2><table><tr><th>Production month</th><th class=n>Gross</th><th class=n>Taxes</th><th class=n>Deductions</th><th class=n>Net</th><th class=n>Deduction share</th></tr>");
    for m in ov.monthly.iter().rev() {
        let _ = write!(
            h,
            "<tr><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td></tr>",
            month_short(&m.month),
            money(m.gross),
            money(m.taxes),
            money(m.deductions),
            money(m.net),
            if m.gross > 0.0 { pct(m.deductions / m.gross) } else { "-".into() }
        );
    }
    h.push_str("</table>");

    let mut by_op: BTreeMap<String, Vec<ledger::StatementSummary>> = BTreeMap::new();
    for s in ledger::statements(conn)? {
        by_op.entry(s.operator_name.clone()).or_default().push(s);
    }
    h.push_str("<h2>Statements</h2>");
    for (name, sts) in by_op {
        let _ = write!(h, "<h3>{}</h3><table><tr><th>Check</th><th>Date</th><th class=n>Check amount</th><th class=n>Lines total</th><th class=n>Deposit</th><th>File</th></tr>", esc(&name));
        for s in sts {
            let _ = write!(
                h,
                "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td class=muted>{}</td></tr>",
                esc(s.check_no.as_deref().unwrap_or("")),
                s.check_date.as_deref().map(date_us).unwrap_or_default(),
                s.check_amount.map(money).unwrap_or("-".into()),
                money(s.lines_total),
                s.deposit_amount.map(money).unwrap_or("-".into()),
                esc(&s.source_file)
            );
        }
        h.push_str("</table>");
    }
    h.push_str("<p class=muted style=\"margin-top:32px\">Generated by Wellstub, free software under the GNU GPL v3. Wellstub reads statements as printed; confirm figures against the originals before relying on them.</p></body></html>");
    Ok(h)
}

pub fn report_file(conn: &Connection, settings: &Settings, path: &Path) -> Result<()> {
    std::fs::write(path, report_html(conn, settings)?)?;
    Ok(())
}

pub fn letter_file(
    conn: &Connection,
    operator_id: i64,
    settings: &Settings,
    path: &Path,
) -> Result<()> {
    let letter = ledger::operator_letter(conn, operator_id, settings, None)?;
    let mut text = String::new();
    if let Some(to) = &letter.to {
        let _ = writeln!(text, "To: {to}");
    }
    let _ = writeln!(text, "Re: {}\n", letter.subject);
    text.push_str(&letter.body);
    std::fs::write(path, text)?;
    Ok(())
}

/// A consistent copy of the database, safe to take while the app is running.
pub fn backup(conn: &Connection, path: &Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    let target = path
        .to_str()
        .ok_or_else(|| AppError::Invalid("The backup path is not valid text.".into()))?;
    conn.execute("VACUUM INTO ?1", [target])?;
    Ok(())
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
            load(
                &mut conn,
                &statement_json(
                    &format!("s{i}"),
                    "Acme <Oil>",
                    &format!("{}", 100 + i),
                    &format!("2025-0{}-01", i + 3),
                    &line_json(
                        "1",
                        m,
                        "gas",
                        100.0,
                        10.0 * (i + 1) as f64,
                        100.0 - 10.0 * (i + 1) as f64,
                    ),
                ),
            );
        }
        analysis::run(&mut conn, &Settings::default()).unwrap();
        conn
    }

    #[test]
    fn writes_every_export() {
        let conn = sample();
        let dir = tempfile::tempdir().unwrap();
        let csv_path = dir.path().join("ledger.csv");
        assert_eq!(ledger_csv(&conn, &csv_path).unwrap(), 3);
        let text = std::fs::read_to_string(&csv_path).unwrap();
        assert!(text.starts_with("Operator,Property no."));
        assert!(text.contains("Gathering 10.00"));

        assert!(flags_csv(&conn, &dir.path().join("flags.csv")).unwrap() >= 1);

        let xlsx = dir.path().join("book.xlsx");
        workbook(&conn, &Settings::default(), &xlsx).unwrap();
        assert!(std::fs::metadata(&xlsx).unwrap().len() > 4000);

        let html = report_html(&conn, &Settings::default()).unwrap();
        assert!(html.contains("<svg"));
        assert!(html.contains("Acme &lt;Oil&gt;"), "names are escaped");
        report_file(&conn, &Settings::default(), &dir.path().join("r.html")).unwrap();

        let op: i64 = conn
            .query_row("SELECT id FROM operators", [], |r| r.get(0))
            .unwrap();
        let letter = dir.path().join("letter.txt");
        letter_file(&conn, op, &Settings::default(), &letter).unwrap();
        assert!(std::fs::read_to_string(&letter)
            .unwrap()
            .contains("Re: Questions about my royalty statements"));

        let bak = dir.path().join("backup.sqlite3");
        backup(&conn, &bak).unwrap();
        backup(&conn, &bak).unwrap();
        let copy = db::open(&bak).unwrap();
        let n: i64 = copy
            .query_row("SELECT COUNT(*) FROM statements", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }
}
