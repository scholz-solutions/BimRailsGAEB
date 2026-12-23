# 2.1 Quantity determination (31)

## Purpose

Quantity determination documents the measurement, i.e. **what was actually executed**,
for the items of a bill of quantities.

## Phases

| Phase | Name in the schema | Domain step | From → to |
|---|---|---|---|
| 31 | Mengenermittlung (quantity determination) | Measurement of the executed work | Contractor ↔ client |

The direction is inferred from the domain; GAEB itself only defines which content the
phase has.

## Phase transitions

The process has only one phase. Transitions exist only to other processes (see
[interfaces](#interfaces-to-other-processes)).

## Content

- Header: measurement procedure according to REB, label of order and construction
  measure, service period, creator, checker
- Reference to the BoQ via BoQ name/ID and the ordinal numbers
- per item: measurement rows (calculation formulas) and the quantity determined from them
- Measurement rows can be assigned to catalogues (e.g. construction phase, room)

| Quantity | Meaning |
|---|---|
| Measured quantity | Result of the quantity determination on site |

The item carries the **measurement** (quantity determination rows).

The measurement information in the BoQ header (measurement procedure according to REB,
creator, checker, label of order and construction measure, service period) and the
measurement on the item are not limited to quantity determination. The phases 80–87 of
the [bill of quantities](bill-of-quantities.md) and the [invoice](invoice.md) (89, 89B)
can carry them as well.

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | Reference to the BoQ being measured | optionally BoQ name and BoQ ID, plus the ordinal numbers of the items |
| [Invoice](invoice.md) | Measurement as the basis for billing | The invoice (89, 89B) can itself contain the measurement per item; 89 additionally a note on the quantity determination |

---

← [2. Processes and phases](../02-processes-and-phases.md) · [Contents](../README.md) · [2.2 Costs and calculation](costs-and-calculation.md) →
