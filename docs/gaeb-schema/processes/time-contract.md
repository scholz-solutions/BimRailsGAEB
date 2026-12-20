# 2.5 Time contract (83Z, 84Z, 86ZR, 86ZE)

## Purpose

For recurring work that is not known exactly in advance (e.g. building maintenance), a
framework contract is concluded on the basis of a framework BoQ; individual works are
later called off from it as call-off orders. According to the GAEB technical
documentation (DA XML 3.4, section 5) there are two procedures:

- **Bid procedure**: In its exchange phases it hardly differs from a conventional tender.
  It uses the phases 81, 82, 83, 84 and 86 of the
  [bill of quantities](bill-of-quantities.md) with the framework BoQ; only the call-off
  runs through its own phase 86ZE.
- **Percentage mark-up/mark-down procedure** (Auf- und Abgebotsverfahren): The client
  sets the unit prices; the bidders offer a **percentage mark-up or mark-down** on them
  or leave them unchanged. It has its own phases 83Z, 84Z, 86ZR and 86ZE.

This chapter describes the time contract's own phases.

## Phases

| Phase | Domain step |
|---|---|
| 83Z | Tender of the framework BoQ with preset unit prices; according to the technical documentation also for the internal exchange of the framework BoQ at the client |
| 84Z | Bid: mark-up/mark-down in percent per section or item, plus hourly rates, mark-up/mark-down on material and own surcharge rates |
| 86ZR | Framework order |
| 86ZE | Call-off order with called-off quantities (in both procedures) |

## Phase transitions

```mermaid
flowchart LR
    subgraph BID["Bid procedure"]
        P81["81"] --> P82["82"] --> P83["83"] --> P84["84"] --> P86["86 Framework order"]
    end
    subgraph MUD["Mark-up/mark-down procedure"]
        P83Z["83Z Invitation to tender"] --> P84Z["84Z Bid submission"]
        P84Z --> P86ZR["86ZR Framework order"]
    end
    P86 --> P86ZE["86ZE Call-off order"]
    P86ZR --> P86ZE
```

The phases per procedure are named in the technical documentation. The order is inferred
from the domain, as is the fact that several call-off orders are issued for one
framework order. According to the technical documentation, 86ZR contains the
information of 83Z, extended by the content of the contractor's 84Z.

| Transition | Carried over | Added or removed |
|---|---|---|
| 83Z → 84Z | Ordinal numbers | Bidder supplies mark-up/mark-down in percent, hourly rates, mark-up/mark-down on material, own surcharge rates; no texts, no quantities, no catalogue unit prices |
| 84Z → 86ZR | Mark-up/mark-down and hourly rates | Framework order with catalogue unit prices, description of works and expected hours and material amounts |
| 86ZR → 86ZE | Ordinal numbers; per item the catalogue number (number in the parent BoQ) | called-off quantities; no unit prices, no texts |

## Content

In the mark-up/mark-down procedure the pricing shifts: the unit prices are in the
framework BoQ, the bidder supplies a **mark-up or mark-down in percent** per section or
item. According to the technical documentation, the client gives the estimated annual
value per work area as the basis for calculation. For day work the client sets the
expected hours per wage group, and the bidder offers the charge rate. For material the
client sets an estimated value, to which the bidder adds a surcharge rate. On top come
only the values the catalogue leaves open: hourly rates for day work, a
mark-up/mark-down on material and the rates of the bidder's own surcharges. The bid 84Z
accordingly contains no texts and no quantities.

| Information | 83Z | 84Z | 86ZR | 86ZE |
|---|:-:|:-:|:-:|:-:|
| Catalogue unit prices | ● | – | ● | – |
| Request for mark-up/mark-down | ● | – | – | – |
| Mark-up/mark-down in percent | – | ● | ● | – |
| Hourly rates | – | ● | ● | – |
| Description of works | ● | – | ● | ○² |
| Expected hours, expected material amount | ● | – | ● | ○¹ |
| Called-off quantity | – | – | – | ● |

¹ In the call-off order only the expected material amount; day work gets a quantity
there.

² In the call-off order only the catalogue number (number in the parent BoQ), no short
or long text.

A time contract has its own item kinds:

- **Day work** with expected number of hours; the bidder offers the hourly rate
- **Material** with expected total amount; the bidder offers a mark-up or mark-down
- **Client surcharges** with a preset rate
- **Contractor surcharges**, whose rate the bidder offers

In the call-off order both kinds of surcharge refer to the surcharged items.

### Deviations from the bill of quantities

The time contract uses the BoQ structure from
[chapter 1.3](../01-document-structure.md#13-the-subject-the-bill-of-quantities), but
not everything the process [bill of quantities](bill-of-quantities.md) describes:

- no lots and lot groups; the breakdown has only section and item level
- no execution descriptions; note texts only in 83Z and 86ZR
- its own item kinds named above instead of the item kinds of the BoQ

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | same BoQ structure | The universal BoQ data (80) contain no time contract parts (framework contract and call-off order details, time contract item kinds, mark-up/mark-down) |
| [Bill of quantities](bill-of-quantities.md) | Bid procedure | The bid procedure uses the phases 81, 82, 83, 84 and 86 with the framework BoQ; this is why framework contract details also exist in 81–83 and 86. 87 has them in the schema as well, but the technical documentation does not name 87 for the time contract. Call-off order details also exist in 81 and 82 |
| [Costs and calculation](costs-and-calculation.md) | Time contract item kinds | The BoQs in 52 and in 50.x/51.x can contain the item kinds of the time contract, 52 also framework contract and call-off order details |

The schema provides no reference to files of other processes.

---

← [2.4 Bill of quantities](bill-of-quantities.md) · [Contents](../README.md) · [2.6 Invoice](invoice.md) →
