# 2.5 Time contract (83Z, 84Z, 86ZR, 86ZE)

## Purpose

For recurring work that is not known exactly in advance (e.g. building maintenance), the
client concludes a master agreement on the basis of a master BoQ (Rahmen-LV) and later
orders individual works from it. According to the GAEB technical documentation (DA XML
3.4, section 5) there are two procedures:

- **Bid procedure**: In its exchange phases it hardly differs from a conventional tender.
  It uses the phases 81, 82, 83, 84 and 86 of the
  [bill of quantities](bill-of-quantities.md) with the master BoQ; only the individual
  orders have their own phase 86ZE.
- **Percentage mark-up/mark-down procedure** (Auf- und Abgebotsverfahren): The client
  sets the unit prices; the bidders offer a **percentage mark-up or mark-down** on them
  or leave them unchanged. It has its own phases 83Z, 84Z, 86ZR and 86ZE.

This chapter describes the time contract's own phases. Their schemas of version 3.2 have
an edition of their own, 2014-03 instead of 2013-10.

## Phases

| Phase | Step |
|---|---|
| 83Z | Tender of the master BoQ with preset unit prices; according to the technical documentation also for the internal exchange of the master BoQ at the client |
| 84Z | Bid: mark-up/mark-down in percent per category or item, plus hourly rates, mark-up/mark-down on material and own markup rates |
| 86ZR | Award of the master agreement |
| 86ZE | Individual order with ordered quantities (in both procedures) |

## Phase transitions

```mermaid
flowchart LR
    subgraph BID["Bid procedure"]
        P81["81"] --> P82["82"] --> P83["83"] --> P84["84"] --> P86["86 Award of the master agreement"]
    end
    subgraph MUD["Mark-up/mark-down procedure"]
        P83Z["83Z Request for bids"] --> P84Z["84Z Bid"]
        P84Z --> P86ZR["86ZR Award of the master agreement"]
    end
    P86 --> P86ZE["86ZE Individual order"]
    P86ZR --> P86ZE
```

The phases per procedure are named in the technical documentation. That several individual
orders follow one master agreement is inferred. According to the technical documentation,
86ZR contains the information of 83Z, extended by the content of the contractor's 84Z.

| Transition | Carried over | Added or removed |
|---|---|---|
| 83Z → 84Z | Ordinal numbers | Bidder supplies mark-up/mark-down in percent, hourly rates, mark-up/mark-down on material, own markup rates; no texts, no quantities, no catalogue unit prices |
| 84Z → 86ZR | Mark-up/mark-down and hourly rates | Award of the master agreement with catalogue unit prices, description of works and predicted hours and material amounts |
| 86ZR → 86ZE | Ordinal numbers; per item the catalogue number (number in the parent BoQ) | ordered quantities; no unit prices, no texts |

## Content

In the mark-up/mark-down procedure the pricing shifts: the unit prices are in the master
BoQ, the bidder supplies a **mark-up or mark-down in percent** per category or item.
According to the technical documentation, the client gives the estimated annual value per
work area as the basis for calculation. For hourly work the client sets the predicted
hours per wage group, and the bidder offers the charge rate. For material the client sets
an estimated value, to which the bidder adds a markup rate. On top come only the values
the catalogue leaves open: hourly rates, a mark-up/mark-down on material and the rates of
the bidder's own markups. The bid 84Z accordingly contains no texts and no quantities.

| Information | 83Z | 84Z | 86ZR | 86ZE |
|---|:-:|:-:|:-:|:-:|
| Catalogue unit prices | ● | – | ● | – |
| Request for mark-up/mark-down | ● | – | – | – |
| Mark-up/mark-down in percent | – | ● | ● | – |
| Hourly rates | – | ● | ● | – |
| Description of works | ● | – | ● | ○² |
| Predicted hours, predicted material amount | ● | – | ● | ○¹ |
| Ordered quantity | – | – | – | ● |

¹ In the individual order only the predicted material amount; hourly work gets a quantity
there.

² In the individual order only the catalogue number (number in the parent BoQ), no short
or long text.

A time contract has its own item kinds:

- **Hourly work** with predicted number of hours; the bidder offers the hourly rate
- **Material** with predicted total amount; the bidder offers a mark-up or mark-down
- **Client markups** with a preset rate
- **Contractor markups**, whose rate the bidder offers

In the individual order both kinds of markup refer to the items they apply to.

None of the four phases contains totals. According to the technical documentation, an
individual order names the contract sum, the VAT and the total of each item, but the
schema has no place for them.

### Deviations from the bill of quantities

The time contract uses the BoQ structure from
[chapter 1.3](../01-document-structure.md#13-the-subject-the-bill-of-quantities), but
not everything the process [bill of quantities](bill-of-quantities.md) describes:

- no lots and lot groups; the breakdown has only category and item level
- no performance descriptions; remarks only in 83Z and 86ZR
- long texts without lists, tables and images; text complements only of the client
- its own item kinds named above instead of the item kinds of the BoQ

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | same BoQ structure | The universal BoQ data (80) contain no time contract parts (master agreement and individual order details, time contract item kinds, mark-up/mark-down) |
| [Bill of quantities](bill-of-quantities.md) | Bid procedure | The bid procedure uses the phases 81, 82, 83, 84 and 86 with the master BoQ; this is why master agreement details also exist in 81–83 and 86. 87 has them in the schema as well, but the technical documentation does not name 87 for the time contract. Individual order details also exist in 81 and 82 |
| [Costs and calculation](costs-and-calculation.md) | Time contract item kinds | The BoQs in 52 and in 50.x/51.x can contain the item kinds of the time contract, 52 also master agreement and individual order details |

---

← [2.4 Bill of quantities](bill-of-quantities.md) · [Contents](../README.md) · [2.6 Invoice](invoice.md) →
