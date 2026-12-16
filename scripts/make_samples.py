#!/usr/bin/env python3
# ruff: noqa: E501
"""Generate the fictional sample statements in ``samples/``.

Everything here is invented: the operators (Prairie Example Operating,
Sample Butte Energy, Demo Creek Resources), the owner (Nordby Family
Minerals), the wells and every number. The samples are built to show what
Wellstub catches:

* Demo Creek's post-production deductions climb from under 1% of the owner's
  gross to 25% by the end of 2025 and 42% in 2026, and a new "Marketing Fee"
  appears in August 2025.
* Sample Butte cuts the decimal interest on BUTTE STATE 3-16H from September 2025
  production on, pays one month's oil on 2-16H far below the other well's price,
  misprints one owner value, and has a stripper well that pays about $1.15 a month.
* Prairie Example skips November 2025 production for NORDBY 15-22H and prints a
  check amount $12.40 short of its lines in April 2026.
* Demo Creek's 2025 Form 1099-MISC reports $1,842.17 more royalty than its
  statements paid, and one ACH deposit from Sample Butte is $100 short.

Requires ``reportlab`` (``pip install reportlab``). Run from the repository root:

    python scripts/make_samples.py
"""

from __future__ import annotations

import csv
import math
import random
import shutil
from dataclasses import dataclass, field
from pathlib import Path

from reportlab.lib.pagesizes import landscape, letter
from reportlab.pdfgen import canvas

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "samples"
OWNER = "Nordby Family Minerals"
PROD_MONTHS = [f"{2025 + (i // 12)}-{(i % 12) + 1:02d}" for i in range(21)]  # 2025-01 .. 2026-09


def add_months(ym: str, n: int) -> str:
    y, m = (int(x) for x in ym.split("-"))
    idx = y * 12 + (m - 1) + n
    return f"{idx // 12}-{idx % 12 + 1:02d}"


def mmyy(ym: str) -> str:
    y, m = ym.split("-")
    return f"{m}/{y[2:]}"


def mmyyyy(ym: str) -> str:
    y, m = ym.split("-")
    return f"{m}/{y}"


def us_date(iso: str) -> str:
    y, m, d = iso.split("-")
    return f"{m}/{d}/{y}"


def money(v: float) -> str:
    return f"{v:,.2f}"


def trail(v: float) -> str:
    """Mainframe style: 125.38- for money taken out."""
    return f"{abs(v):,.2f}-"


# --------------------------------------------------------------------------- prices
rng = random.Random(20250101)
OIL = {}
GAS = {}
NGL = {}
for i, ym in enumerate(PROD_MONTHS):
    OIL[ym] = round(67 + 6 * math.sin(i / 3.1) + rng.uniform(-2.5, 2.5), 2)
    GAS[ym] = round(2.2 + 0.9 * math.sin(i / 2.4 + 1) + rng.uniform(-0.2, 0.2), 4)
    NGL[ym] = round(0.52 + 0.08 * math.sin(i / 2.0) + rng.uniform(-0.03, 0.03), 4)


@dataclass
class Charge:
    label: str
    amount: float
    kind: str  # tax / deduction


@dataclass
class Row:
    property_no: str
    well_name: str
    county: str
    state: str
    prod_month: str
    product: str
    decimal: float
    volume: float
    unit: str
    price: float
    gross_value: float
    owner_gross: float
    charges: list[Charge] = field(default_factory=list)
    interest_type: str = "RI"

    @property
    def taxes(self) -> float:
        return round(sum(c.amount for c in self.charges if c.kind == "tax"), 2)

    @property
    def deductions(self) -> float:
        return round(sum(c.amount for c in self.charges if c.kind == "deduction"), 2)

    @property
    def net(self) -> float:
        return round(self.owner_gross - self.taxes - self.deductions, 2)


def make_row(well: dict, ym: str, product: str, volume: float, price: float, decimal: float) -> Row:
    unit = {"oil": "BBL", "gas": "MCF", "ngl": "GAL"}[product]
    gross = round(volume * price, 2)
    owner = round(gross * decimal, 2)
    return Row(
        property_no=well["no"],
        well_name=well["name"],
        county=well["county"],
        state="ND",
        prod_month=ym,
        product=product,
        decimal=decimal,
        volume=round(volume, 2),
        unit=unit,
        price=price,
        gross_value=gross,
        owner_gross=owner,
    )


def nd_taxes(row: Row) -> None:
    owner_vol = row.volume * row.decimal
    if row.product == "oil":
        row.charges.append(Charge("Gross Prod Tax", round(row.owner_gross * 0.05, 2), "tax"))
        row.charges.append(Charge("Oil Extraction Tax", round(row.owner_gross * 0.05, 2), "tax"))
    elif row.product == "gas":
        row.charges.append(Charge("Gas Prod Tax", round(owner_vol * 0.0905, 2), "tax"))


@dataclass
class Check:
    operator: str
    check_no: str
    check_date: str
    rows: list[Row]
    printed_amount: float | None = None

    @property
    def total(self) -> float:
        return round(sum(r.net for r in self.rows), 2)

    @property
    def amount(self) -> float:
        return self.printed_amount if self.printed_amount is not None else self.total


# ------------------------------------------------------------------ Prairie Example
def prairie_checks() -> list[Check]:
    wells = [
        {"no": "100234", "name": "NORDBY 14-22H", "county": "MCKENZIE", "oil": 9000, "gas": 12800},
        {"no": "100235", "name": "NORDBY 15-22H", "county": "MCKENZIE", "oil": 7600, "gas": 10400},
    ]
    dec = 0.00390625
    checks = []
    r = random.Random(7)
    for i, ym in enumerate(PROD_MONTHS):
        rows = []
        for w in wells:
            if w["no"] == "100235" and ym == "2025-11":
                continue  # the missing month
            decline = 0.975**i
            oil = make_row(
                w, ym, "oil", w["oil"] * decline * r.uniform(0.95, 1.05), OIL[ym] - 2.1, dec
            )
            nd_taxes(oil)
            oil.charges.append(
                Charge("Transportation", round(oil.volume * dec * 1.10, 2), "deduction")
            )
            gas = make_row(w, ym, "gas", w["gas"] * decline * r.uniform(0.93, 1.07), GAS[ym], dec)
            nd_taxes(gas)
            ov = gas.volume * dec
            gas.charges += [
                Charge("Gathering", round(ov * 0.32, 2), "deduction"),
                Charge("Compression", round(ov * 0.12, 2), "deduction"),
                Charge("Processing", round(ov * 0.45, 2), "deduction"),
            ]
            rows += [oil, gas]
        pay = add_months(ym, 2)
        c = Check("Prairie Example Operating LLC", str(88101 + i), f"{pay}-20", rows)
        if ym == "2026-02":
            c.printed_amount = round(c.total - 12.40, 2)
        checks.append(c)
    return checks


def prairie_pdf(check: Check, path: Path) -> None:
    c = canvas.Canvas(str(path), pagesize=letter, invariant=True)
    c.setTitle(f"Owner remittance detail - check {check.check_no} (fictional sample)")
    width, height = letter
    y = height - 50
    pages: list[list[str]] = [[]]

    body: list[str] = []
    by_prop: dict[str, list[Row]] = {}
    for row in check.rows:
        by_prop.setdefault(row.property_no, []).append(row)
    for _no, rows in by_prop.items():
        first = rows[0]
        body.append(f"PROPERTY {first.property_no} {first.well_name} {first.county} {first.state}")
        for row in rows:
            body.append(
                f"  PROD {mmyy(row.prod_month)} {row.product.upper()} {row.interest_type} "
                f"DEC {row.decimal:.8f}".replace("DEC 0.", "DEC .")
            )
            body.append(
                f"    VOL {row.volume:,.2f} {row.unit} PRICE {row.price:.4f} "
                f"VALUE {money(row.gross_value)} OWNER {money(row.owner_gross)}"
            )
            body.append(
                "    " + " ".join(f"{ch.label.upper()} {trail(ch.amount)}" for ch in row.charges)
            )
            body.append(f"    NET {money(row.net)}")
        body.append(f"  PROPERTY TOTAL {money(round(sum(r.net for r in rows), 2))}")
    body.append(f"CHECK TOTAL {money(check.amount)}")

    per_page = 44
    pages = [body[i : i + per_page] for i in range(0, len(body), per_page)]
    for pno, lines in enumerate(pages, start=1):
        y = height - 50
        c.setFont("Helvetica-Bold", 13)
        c.drawString(50, y, "PRAIRIE EXAMPLE OPERATING LLC")
        c.setFont("Helvetica", 8)
        c.drawRightString(width - 50, y, "FICTIONAL SAMPLE - NOT A REAL COMPANY")
        y -= 16
        c.setFont("Helvetica-Bold", 9)
        c.drawString(50, y, "OWNER REMITTANCE DETAIL")
        c.setFont("Helvetica", 8)
        c.drawRightString(width - 50, y, f"Page {pno} of {len(pages)}")
        y -= 18
        c.setFont("Courier", 8.5)
        c.drawString(50, y, f"Owner {OWNER.upper()} Owner # 004512")
        y -= 12
        c.drawString(
            50,
            y,
            f"Check {check.check_no} Dated {us_date(check.check_date)} Amount {money(check.amount)}",
        )
        y -= 8
        c.line(50, y, width - 50, y)
        y -= 14
        for text in lines:
            c.drawString(50, y, text)
            y -= 12.5
        c.showPage()
    c.save()


# ---------------------------------------------------------------------- Sample Butte
BUTTE_COLS = [
    # (top label, bottom label, x0, x1, align)
    ("", "Property", 36, 82, "L"),
    ("", "Well Name", 88, 178, "L"),
    ("Prod", "Date", 184, 220, "L"),
    ("", "Product", 226, 262, "L"),
    ("Int", "Type", 268, 290, "L"),
    ("", "Volume", 296, 350, "R"),
    ("", "Price", 354, 396, "R"),
    ("Gross", "Value", 400, 466, "R"),
    ("", "Decimal", 470, 520, "R"),
    ("Owner", "Gross", 524, 574, "R"),
    ("", "Taxes", 578, 618, "R"),
    ("", "Deductions", 622, 674, "R"),
    ("Owner", "Net", 678, 744, "R"),
]


def butte_checks() -> list[Check]:
    wells = [
        {
            "no": "7701-002",
            "name": "BUTTE STATE 2-16H",
            "county": "WILLIAMS",
            "oil": 6200,
            "gas": 8800,
            "ngl": 21000,
        },
        {
            "no": "7701-003",
            "name": "BUTTE STATE 3-16H",
            "county": "WILLIAMS",
            "oil": 5400,
            "gas": 7900,
            "ngl": 18500,
        },
        {"no": "7702-001", "name": "OLD BUTTE 1", "county": "WILLIAMS", "oil": 18},
    ]
    checks = []
    r = random.Random(11)
    for i, ym in enumerate(PROD_MONTHS):
        rows = []
        for w in wells:
            dec = 0.00195313
            if w["no"] == "7701-003" and ym >= "2025-09":
                dec = 0.00175781
            decline = 0.97**i
            if w["no"] == "7702-001":
                oil = make_row(w, ym, "oil", w["oil"] * r.uniform(0.9, 1.1), OIL[ym] - 4.0, dec)
                nd_taxes(oil)
                target_net = round(r.uniform(1.05, 1.25), 2)
                ded = round(oil.owner_gross - oil.taxes - target_net, 2)
                oil.charges.append(Charge("Transportation", max(ded, 0.0), "deduction"))
                rows.append(oil)
                continue
            oil_price = OIL[ym] - 3.2
            if w["no"] == "7701-002" and ym == "2026-05":
                oil_price = round(oil_price * 0.62, 2)  # the price outlier
            oil = make_row(w, ym, "oil", w["oil"] * decline * r.uniform(0.95, 1.05), oil_price, dec)
            nd_taxes(oil)
            oil.charges.append(
                Charge("Transportation", round(oil.volume * dec * 1.35, 2), "deduction")
            )
            gas = make_row(
                w, ym, "gas", w["gas"] * decline * r.uniform(0.93, 1.07), GAS[ym] - 0.1, dec
            )
            nd_taxes(gas)
            gas.charges.append(Charge("Gathering", round(gas.volume * dec * 0.38, 2), "deduction"))
            gas.charges.append(Charge("Processing", round(gas.volume * dec * 0.41, 2), "deduction"))
            ngl = make_row(w, ym, "ngl", w["ngl"] * decline * r.uniform(0.9, 1.1), NGL[ym], dec)
            ngl.charges.append(Charge("Processing", round(ngl.owner_gross * 0.18, 2), "deduction"))
            if w["no"] == "7701-002" and ym == "2026-07":
                gas.owner_gross = round(gas.owner_gross + 3.00, 2)  # the misprint
            rows += [oil, gas, ngl]
        pay = add_months(ym, 2)
        checks.append(Check("Sample Butte Energy Inc.", str(553201 + i), f"{pay}-25", rows))
    return checks


def butte_pdf(check: Check, path: Path) -> None:
    size = landscape(letter)
    c = canvas.Canvas(str(path), pagesize=size, invariant=True)
    c.setTitle(f"Revenue statement - check {check.check_no} (fictional sample)")
    width, height = size
    y = height - 44
    c.setFont("Helvetica-Bold", 14)
    c.drawString(36, y, "SAMPLE BUTTE ENERGY INC.")
    c.setFont("Helvetica", 8)
    c.drawRightString(width - 36, y, "Fictional sample statement for Wellstub - not a real company")
    y -= 14
    c.setFont("Helvetica", 9)
    c.drawString(36, y, "Revenue Statement")
    y -= 20
    c.drawString(36, y, f"Owner: {OWNER} Owner No: NB-1182")
    y -= 13
    c.drawString(
        36,
        y,
        f"Check Number: {check.check_no}    Check Date: {us_date(check.check_date)}    "
        f"Check Amount: ${money(check.amount)}",
    )
    y -= 24

    c.setFont("Helvetica-Bold", 7.5)
    c.setFillGray(0.92)
    c.rect(32, y - 15, width - 64, 26, stroke=0, fill=1)
    c.setFillGray(0)
    for top, bottom, x0, x1, align in BUTTE_COLS:
        draw = c.drawString if align == "L" else c.drawRightString
        xx = x0 if align == "L" else x1
        if top:
            draw(xx, y, top)
        draw(xx, y - 10, bottom)
    y -= 30
    c.setFont("Helvetica", 7.5)
    for row in check.rows:
        vals = [
            row.property_no,
            row.well_name,
            mmyyyy(row.prod_month),
            row.product.upper(),
            row.interest_type,
            f"{row.volume:,.2f}",
            f"{row.price:.4f}",
            money(row.gross_value),
            f"{row.decimal:.8f}",
            money(row.owner_gross),
            f"({money(row.taxes)})" if row.taxes else "0.00",
            f"({money(row.deductions)})" if row.deductions else "0.00",
            money(round(row.owner_gross - row.taxes - row.deductions, 2)),
        ]
        for (_t, _b, x0, x1, align), v in zip(BUTTE_COLS, vals, strict=True):
            (c.drawString(x0, y, v) if align == "L" else c.drawRightString(x1, y, v))
        y -= 4
        c.setStrokeGray(0.85)
        c.line(32, y, width - 32, y)
        c.setStrokeGray(0)
        y -= 9
    y -= 6
    c.setFont("Helvetica-Bold", 8)
    c.drawString(36, y, "Total")
    c.drawRightString(744, y, money(check.amount))
    c.showPage()
    c.save()


# ----------------------------------------------------------------------- Demo Creek
def deduction_share(i: int) -> float:
    if i <= 11:
        return 0.008 + (0.25 - 0.008) * (i / 11)
    if i <= 13:
        return 0.25 + 0.01 * (i - 11)
    return 0.42


def demo_creek_checks() -> list[Check]:
    wells = [
        {
            "no": "4410",
            "name": "COULEE FEDERAL 7-9H",
            "county": "DUNN",
            "oil": 8200,
            "gas": 15200,
            "ngl": 30000,
        },
        {
            "no": "4411",
            "name": "COULEE FEDERAL 8-9H",
            "county": "DUNN",
            "oil": 7100,
            "gas": 13400,
            "ngl": 26000,
        },
    ]
    dec = 0.0025
    checks = []
    r = random.Random(23)
    for i, ym in enumerate(PROD_MONTHS):
        rows = []
        share = deduction_share(i)
        for w in wells:
            decline = 0.972**i
            for product, base, price in (
                ("oil", w["oil"], OIL[ym] - 2.6),
                ("gas", w["gas"], GAS[ym]),
                ("ngl", w["ngl"], NGL[ym]),
            ):
                row = make_row(w, ym, product, base * decline * r.uniform(0.94, 1.06), price, dec)
                nd_taxes(row)
                total_ded = row.owner_gross * share * r.uniform(0.96, 1.04)
                if product == "oil":
                    parts = {"Transportation": 1.0}
                else:
                    parts = {
                        "Gathering": 0.35,
                        "Compression": 0.2,
                        "Processing": 0.35,
                        "Transportation": 0.1,
                    }
                if ym >= "2025-08":
                    parts = {k: v * 0.8 for k, v in parts.items()}
                    parts["Marketing Fee"] = 0.2
                for label, frac in parts.items():
                    row.charges.append(Charge(label, round(total_ded * frac, 2), "deduction"))
                rows.append(row)
        pay = add_months(ym, 2)
        checks.append(Check("Demo Creek Resources", str(3004501 + i), f"{pay}-28", rows))
    return checks


DEMO_COLUMNS = [
    "Operator", "Owner Number", "Owner Name", "Check Number", "Check Date", "Check Amount",
    "Property Number", "Property Name", "County", "State", "Production Date", "Product",
    "Interest Type", "Owner Decimal", "Gross Volume", "Unit Price", "Gross Value",
    "Owner Gross Value", "Severance Tax", "Gathering", "Compression", "Processing",
    "Transportation", "Marketing Fee", "Owner Net Value",
]  # fmt: skip


def demo_creek_csv(checks: list[Check], path: Path) -> None:
    with path.open("w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(DEMO_COLUMNS)
        for c in checks:
            for row in c.rows:
                ch = {x.label: x.amount for x in row.charges}
                w.writerow([
                    c.operator, "77-30119", OWNER.upper(), c.check_no, c.check_date, f"{c.amount:.2f}",
                    row.property_no, row.well_name, row.county, row.state, mmyyyy(row.prod_month),
                    row.product.upper(), "RI", f"{row.decimal:.8f}", f"{row.volume:.2f}",
                    f"{row.price:.4f}", f"{row.gross_value:.2f}", f"{row.owner_gross:.2f}",
                    f"-{row.taxes:.2f}" if row.taxes else "0.00",
                    *((f"-{ch[k]:.2f}" if ch.get(k) else "0.00") for k in
                      ("Gathering", "Compression", "Processing", "Transportation", "Marketing Fee")),
                    f"{row.net:.2f}",
                ])  # fmt: skip


# --------------------------------------------------------------------- 1099 / bank
def form_1099_pdf(payer: str, tin: str, year: int, royalties: float, path: Path) -> None:
    c = canvas.Canvas(str(path), pagesize=letter, invariant=True)
    c.setTitle(f"Form 1099-MISC {year} - {payer} (fictional sample)")
    width, height = letter
    y = height - 60
    c.setFont("Helvetica-Bold", 12)
    c.drawString(50, y, f"{year} Form 1099-MISC  Miscellaneous Information")
    c.setFont("Helvetica", 8)
    c.drawRightString(width - 50, y, "Copy B For Recipient - FICTIONAL SAMPLE")
    y -= 30
    c.setFont("Helvetica", 9)
    lines = [
        "PAYER'S name, street address, city or town, state, ZIP",
        payer,
        "PO Box 0000, Example ND 58000",
        f"PAYER'S TIN {tin}",
        "RECIPIENT'S name",
        OWNER,
        "",
        "1 Rents $ 0.00",
        f"2 Royalties $ {money(royalties)}",
        "3 Other income $ 0.00",
        "4 Federal income tax withheld $ 0.00",
        "16 State tax withheld $ 0.00",
        "",
        f"For calendar year {year}",
    ]
    for text in lines:
        c.drawString(50, y, text)
        y -= 15
    c.showPage()
    c.save()


def main() -> None:
    if OUT.exists():
        shutil.rmtree(OUT)
    (OUT / "prairie-example-operating").mkdir(parents=True)
    (OUT / "sample-butte-energy").mkdir(parents=True)
    (OUT / "demo-creek-resources").mkdir(parents=True)
    (OUT / "tax-forms").mkdir(parents=True)
    (OUT / "bank").mkdir(parents=True)

    prairie = prairie_checks()
    butte = butte_checks()
    demo = demo_creek_checks()
    for ck in prairie:
        prairie_pdf(
            ck, OUT / "prairie-example-operating" / f"{ck.check_date[:7]}_check-{ck.check_no}.pdf"
        )
    for ck in butte:
        butte_pdf(ck, OUT / "sample-butte-energy" / f"{ck.check_date[:7]}_check-{ck.check_no}.pdf")
    demo_creek_csv(demo, OUT / "demo-creek-resources" / "check-detail-2025-2026.csv")

    def gross_2025(checks: list[Check]) -> float:
        return round(
            sum(r.owner_gross for c in checks if c.check_date.startswith("2025") for r in c.rows), 2
        )

    form_1099_pdf("Prairie Example Operating LLC", "00-0000101", 2025, gross_2025(prairie),
                  OUT / "tax-forms" / "1099-MISC-2025-prairie-example.pdf")  # fmt: skip
    form_1099_pdf("Sample Butte Energy, Inc.", "00-0000202", 2025, gross_2025(butte),
                  OUT / "tax-forms" / "1099-MISC-2025-sample-butte.pdf")  # fmt: skip
    form_1099_pdf("Demo Creek Resources", "00-0000303", 2025, round(gross_2025(demo) + 1842.17, 2),
                  OUT / "tax-forms" / "1099-MISC-2025-demo-creek.pdf")  # fmt: skip

    deposits = []
    for ck in prairie:
        deposits.append(
            (
                add_days(ck.check_date, 3),
                f"MOBILE DEPOSIT CHECK #{ck.check_no} PRAIRIE EXAMPLE OPER",
                ck.amount,
            )
        )
    for ck in butte:
        amt = ck.amount - 100.0 if ck.check_no == "553212" else ck.amount
        deposits.append(
            (
                add_days(ck.check_date, 1),
                f"SAMPLE BUTTE ENE ACH PMT CHECK {ck.check_no}",
                round(amt, 2),
            )
        )
    for ck in demo:
        deposits.append(
            (add_days(ck.check_date, 2), f"DEMO CREEK RES DIRECT DEP CHK {ck.check_no}", ck.amount)
        )
    deposits.sort()
    with (OUT / "bank" / "checking-deposits-2025-2026.csv").open(
        "w", newline="", encoding="utf-8"
    ) as fh:
        w = csv.writer(fh)
        w.writerow(["Date", "Description", "Amount"])
        for d, desc, amt in deposits:
            w.writerow([d, desc, f"{amt:.2f}"])

    (OUT / "README.md").write_text(README, encoding="utf-8")
    print(f"Wrote samples to {OUT}")


def add_days(iso: str, n: int) -> str:
    from datetime import date, timedelta

    return (date.fromisoformat(iso) + timedelta(days=n)).isoformat()


README = """# Sample statements

**Every company, owner, well and number in this folder is fictional.** The files
are generated by `scripts/make_samples.py` to exercise Wellstub's parsers and to
power the app's *Load sample data* button.

| Folder | Format | Read by | What to look for |
|---|---|---|---|
| `prairie-example-operating/` | PDF, block layout | `prairie-example-operating` plugin | November 2025 missing for NORDBY 15-22H; April 2026 check printed $12.40 short |
| `sample-butte-energy/` | PDF, two-line table header | `generic-pdf-table` | decimal cut on BUTTE STATE 3-16H from 09/2025; a low oil price in 05/2026; a $3.00 misprint in 07/2026; a stripper well paying about $1.15 |
| `demo-creek-resources/` | CSV portal export | `generic-table` | deductions climb from under 1% to 42% of gross; a new Marketing Fee from 08/2025 |
| `tax-forms/` | 1099-MISC PDFs | `form-1099-misc` | Demo Creek's 2025 form over-reports royalties by $1,842.17 |
| `bank/` | bank CSV | `bank-deposits` | one Sample Butte ACH payment arrived $100.00 short |

Regenerate with:

```bash
pip install reportlab
python scripts/make_samples.py
```
"""


if __name__ == "__main__":
    main()
