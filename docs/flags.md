# What Wellstub checks

Every import re-runs these checks over the whole ledger. Each flag says what
was found, what it costs, and gives a question to send the operator. Thresholds
marked ⚙ can be changed in *Settings*. Flags keep their status (open, asked,
resolved, dismissed) and your notes across re-imports.

| Check | Severity | Fires when | Default |
|---|---|---|---|
| Decimal interest changed | High (cut) / Medium (raise) | the decimal paid on a well changes from one month to the next | any change over 0.000000005 |
| Missing month | Medium | a well was paid before and after a month, but not for it | - |
| Payments stopped | Medium | a well's payments stop while the operator keeps paying your other wells | ⚙ 3 months |
| Check doesn't match statement | High | the printed check amount differs from the sum of the statement's lines | ⚙ $0.05 |
| Deposit doesn't match check | High | the bank deposit carrying a check's number differs from the statement | ⚙ $0.05 |
| Check never deposited | Medium | bank records cover the weeks after a check, but nothing matches its number or amount | 45 days |
| 1099 doesn't match statements | High | 1099-MISC box 2 matches none of: gross, gross less deductions, or net, for checks dated that year | ⚙ $1.00 |
| Deductions jumped | Medium | an operator's deductions rise by a number of percentage points of gross in one month | ⚙ 8 points |
| Deductions creeping up | High | the deduction share is well above its low of the past 12 months | ⚙ 10 points |
| Deductions high | Medium | deductions reach the alert level (and each further 10 points), when not already creeping | ⚙ 30% of gross |
| New deduction | Medium | a deduction category appears after at least three months without it | - |
| Statement arithmetic | Medium | volume x price ≠ value, value x decimal ≠ your share, or gross less charges ≠ net | ⚙ 1% |
| Low price | Low | a well is paid much less per unit than the operator's other wells for the same product and month | ⚙ 25% below |

## Notes on each check

**Decimal interest changed.** Your decimal (net revenue interest) should only
change after something you'd know about: a sale or inheritance, a new unit,
a division order. The flag shows the old and new decimal and the monthly effect
in dollars. Prior-period reversals are ignored: the decimal for a month comes
from its largest positive line.

**Missing month / payments stopped.** Gaps often mean a shut-in well or money
held in suspense (for example over a title question). Import every statement
for the period first; a missing statement looks like a missing month.

**1099 doesn't match.** Operators report royalties by check date, so a 1099
for 2025 covers checks dated in 2025, whatever the production month. Some
report gross royalties, others gross less deductions; Wellstub accepts any of
gross, gross less deductions, or net. An over-reported 1099 means paying tax on
money you did not receive.

**Deductions.** The share is post-production deductions divided by your gross,
per operator and production month. Many leases limit or prohibit these
deductions; the flags are a prompt to compare your statements with your lease.

**Statement arithmetic.** Rounding is allowed for. A flag here usually means a
misprint or a manual adjustment that the statement doesn't explain.

**Low price.** Compares each well's realized price to the median of the
operator's other wells for the same product and month, and only flags the
lower-paid well.

Wellstub reads statements as printed and points out what looks wrong; it is
not legal, tax or accounting advice.
