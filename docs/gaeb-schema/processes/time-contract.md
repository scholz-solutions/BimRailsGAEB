# Time contract (83Z, 84Z, 86ZR, 86ZE)

In building maintenance, nobody knows in advance what will break and when. So the client
agrees on the conditions once, in a master agreement with a master BoQ (Rahmen-LV), and later
only calls off work from it in individual orders. VOB/A § 4a limits such an agreement to four
years as a rule. There are two procedures:

- **Bid procedure** (Angebotsverfahren): hardly differs from a conventional tender and uses
  the phases 81, 82, 83, 84 and 86 of the [bill of quantities](bill-of-quantities.md).
- **Mark-up/mark-down procedure** (Auf- und Abgebotsverfahren): the client sets the unit
  prices, and the bidders offer a **percentage mark-up or mark-down** on them or leave them
  unchanged. It has phases of its own. It is the exception: VOB/A § 4 allows it only for
  recurring maintenance.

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

This page describes the phases of the time contract. Their schemas of version 3.2 have an
edition of their own, 2014-03 instead of 2013-10.

## Phases

- **83Z Request for bids**: the master BoQ with the unit prices of the client. The client
  also uses it internally to exchange the master BoQ.
- **84Z Bid**: the mark-ups and mark-downs in percent per category or item, and the prices
  that the client leaves open: hourly rates, a mark-up/mark-down on material and the rates of
  the bidder's own markups. It has no texts and no quantities. Within a category of the top
  level, the mark-ups are given on one level only. The schema requires one for every item in
  the file, so that 0 stands for "not on this level".
- **86ZR Award of the master agreement**: the content of 83Z together with that of 84Z.
- **86ZE Individual order**: the ordered quantities. Its items have new ordinal numbers; the
  number in the master BoQ is given as the catalogue number.

| Information | 83Z | 84Z | 86ZR | 86ZE |
|---|:-:|:-:|:-:|:-:|
| Unit prices of the client | ● | – | ● | – |
| Request for mark-up/mark-down | ● | – | – | – |
| Mark-up/mark-down in percent | – | ● | ● | – |
| Hourly rates | – | ● | ● | – |
| Texts | ● | – | ● | – |
| Predicted hours | ● | – | ● | – |
| Predicted material amount | ● | – | ● | ● |
| Ordered quantity | – | – | – | ● |

None of the four phases contains totals. According to the technical documentation, an
individual order also has the texts, unit prices and totals of the items, the contract sum
and the VAT, but the schema has no place for them.

## Item kinds

A time contract has its own item kinds:

- **Hourly work** with a predicted number of hours; the bidder offers the hourly rate
- **Material** with a predicted total amount; the bidder offers a mark-up or mark-down
- **Client markups** with a preset rate
- **Contractor markups**, whose rate the bidder offers, e.g. for work on Sundays

In the individual order, both kinds of markup name the items they apply to.

## Deviations from the bill of quantities

The time contract uses the
[structure of the BoQ](../02-document-structure.md#the-subject-the-bill-of-quantities), but
not everything that the page [bill of quantities](bill-of-quantities.md) describes:

- no lots and lot groups
- no performance descriptions; remarks only in 83Z and 86ZR
- long texts without lists, tables and images; text complements only of the client
- the item kinds above instead of those of the BoQ
