# 2.6 Invoice (89, 89B)

## Purpose

Billing of the executed work between contractor and client.

## Phases

| Phase | Domain step | From → to |
|---|---|---|
| 89 Invoice (Rechnung) | Billing of the executed work | Contractor → client |
| 89B Invoice information (Rechnungsinformationen) | Invoice information as a supplement to an XRechnung or ZUGFeRD invoice (optionally BoQ with billing data and reference to the invoice number) | Contractor → client |

The directions are inferred from the domain; GAEB itself only defines which content a
phase has. The structure of the invoice transaction is shown in
[chapter 1.2](../01-document-structure.md#invoice-89-89b).

## Phase transitions

89 and 89B do not follow each other but are two forms of billing: 89 is the complete
invoice with invoice header, invoice components, payment terms and payments. 89B
contains only the front part of it up to the invoice issuer; its invoice header is
optional and contains only the service period and the reference to the invoice number.
89B supplements an invoice that is transmitted as XRechnung or ZUGFeRD.

## Content

| Quantity | Meaning |
|---|---|
| Billed quantity | the quantity billed in the invoice |

The item also carries **audit notes** (only in the invoice, 89 and 89B).

The billed quantity is also present in the schema in phases 80–82, 52 and in the bills
of quantities of cost determination (50.x, 51.x), but there, according to the
annotation, it is intended only for phase 88, which does not exist in 3.4.

### Deviations from the bill of quantities

The BoQ of the invoice is optional in 89 and 89B. It follows the process
[bill of quantities](bill-of-quantities.md) with these deviations:

- no tendered quantity, no expected quantity, no partial quantities; the billed quantity
  takes their place
- no unit price above 110 %
- no bidder comment, no sustainability data
- no omitted items or sections

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | Items being billed | BoQ with the same ordinal numbers; that it is the contract BoQ (86) is inferred from the domain |
| [Quantity determination](quantity-determination.md) | Measurement | The invoice can contain the measurement per item; 89 additionally a note on the quantity determination |

---

← [2.5 Time contract](time-contract.md) · [Contents](../README.md) · [2.7 Trade](trade.md) →
