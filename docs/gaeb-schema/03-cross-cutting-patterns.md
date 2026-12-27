# Cross-cutting patterns

These patterns appear in several processes and at many levels.

## Parties and roles

Parties always appear in a **role**. Every role can have an address (name, street, city,
contact, VAT ID, bank account) and has identifiers of its own.

| Transaction | Roles |
|---|---|
| Award | **Client** (with award number, debtor number), **requester** (for whom the work is done), **bidder/contractor** (with bidder number, creditor number, industry, employers' liability insurance association), **construction site**, **place to notify**, **awarding agency** (for master agreements) |
| Invoice | additionally **invoice issuer** and **invoice recipient** (only 89) |
| Measurement | **Client**, **contractor**, additionally **creator** and **checker** of the quantity determination |
| Trade | **Customer**, **supplier**, **delivery place**, **planner** |
| Cost determination | **Consortium members** (parties of a joint venture) |
| Item | **Manufacturer** of a product |

The address is mandatory:

- for the invoice issuer (89, 89B) and the invoice recipient (89)
- for the bidder/contractor in 84, 84Z, 86, 86ZR and 87
- for the client in 83Z, 86, 86ZR and 87
- for the construction site in 83Z, 86, 86ZE, 86ZR and 87
- in trade for customer, supplier, delivery place and planner

Only the invoice issuer (mandatory), the invoice recipient (optional) and the supplier
in trade (mandatory) have a tax number.

## Classification by catalogues

Almost every subject – BoQ, category, item, partial quantity, address, measurement row –
can be assigned to one or more **catalogues**:

- cost groups according to DIN 276 (editions 1981 to 2018)
- places (e.g. construction phase, room)
- trades
- cost units
- BIM objects
- other catalogues of the user

This allows **evaluations across the breakdown of the work**: the BoQ is structured by
trades, yet the costs can be summed by cost groups, cost units or construction phases. A
BIM object is identified by its GUID.

The catalogues used are named **once per transaction** (in the BoQ, in the cost
determination, in the trade transaction, in the measurement). After that, an assignment only
says "catalogue X, entry Y", possibly with a share in percent (e.g. 60 % cost group 330, 40 %
cost group 340) or a quantity. For each catalogue it is defined which kinds of assignment
are allowed.

Further classifications:

- **CPV** (EU procurement vocabulary) for BoQ and categories
- **Sustainability indicators**, defined once for the BoQ and rated per item

## Totals at every level

Totals exist for the whole BoQ, every lot group and every category, and for a cost
determination and its sections. A total contains:

```text
Sum of the items
− discount (percentage or absolute)   or   lump sum
= net total
  of which per unit price component (wages, materials, …)
+ VAT (possibly split by tax rate)
= gross total
```

A discount is distributed to the tax rates in proportion to their sums. What rounding leaves
over goes to the largest sum, or to the one with the higher rate if several are the largest.

## Change orders

The whole BoQ, categories, items, markup items, remarks and performance descriptions can
be assigned to a **change order** (Nachtrag) by its number. 0 stands for the main contract and
999 for all work ordered so far. BoQ, category, item and markup
item also have a status. The status of an item takes precedence over that of the change
order.

During construction, it often turns out that other or more work is needed. The contract does
not have a price for it, so the contractor makes an offer (BGB § 650b). Change orders are
exchanged in the same phases as the main contract:

| Phase | Step | Status of the items |
|---|---|---|
| 83 | the client asks the contractor for a bid on the change order | filed (angemeldet) |
| 84 | the contractor bids | offered (angeboten) |
| 85 | the contractor announces a change order without being asked | not defined |
| 86 | the client decides | withdrawn (zurückgezogen), rejected (abgelehnt), objection to the rejection (Widerspruch zur Ablehnung), accepted in principle (sachlich anerkannt) or approved (genehmigt) |
| 87 | the contractor confirms, possibly in a changed form | not defined |
| 89 | invoice | only approved items may be billed |

This is what the technical documentation says. The schemas of 84 and 85 have no fields for the
number and the status, though. In the other phases there is an eighth status, identified
(erkannt), which the documentation does not assign to a phase.

The award information also describes each change order: number, status, exchange phase,
initiator, reasons, date of the award and name of the contract BoQ. The exchange phase has
the values `CallChangOrder`, `SupplBid` and `SupplAgree`. GAEB does not explain them; by
their names they stand for request, change order bid and change order agreement.

GAEB says only for the invoice which status counts. For the other phases, we derive it from
who writes the file for whom. The contractor offers all work of the change order in the bid,
so all of it counts there. In the order, the client says what is ordered, and the contractor
confirms this. Only approved work is ordered, so nothing else counts: not what is accepted
in principle, and not what the contractor still demands with an objection.

**Conditions of the main contract:** the parties usually negotiate the conditions once, for the
main contract, and a change order refers to them. GAEB does not say what this means for the
files. We distinguish two cases:

- **Cash discount (Skonto):** a condition for the payment of invoices, and not a part of the
  price. One invoice bills the main contract and its change orders together, so the cash
  discounts of the main contract apply to all of it.
- **Discount on the prices (Nachlass):** it does
  [not apply to change orders](https://deegryl.de/gilt-ein-vertraglich-vereinbarter-nachlass-auch-fuer-nachtraege/)
  by itself, according to BGB § 650c and to the prevailing opinion on VOB/B. The parties can
  agree otherwise. Each order therefore contains its own discount.

## Variants and alternatives

| Pattern | Level | Meaning |
|---|---|---|
| Base and alternative | Item, category | Variants of a work, linked by a group number; within the group, the base has the number 0 and the alternatives 1 to 9. GAEB also records which variant was **awarded**. |
| Provisional item | Item | Work that may be needed |
| Alternative bid | Bid | A phase of its own (85), in which the bidder proposes a different execution |

The page on the [bill of quantities](processes/bill-of-quantities.md) describes them in
detail.

## References between subjects

Subjects refer to each other instead of repeating content:

| From | To | Purpose |
|---|---|---|
| Repetition description | item with the full text (reference description) | shared description text |
| Item | performance description | shared description text |
| Item for the extended use of plant | items for the base period | use of provided plant |
| Markup item | items | what the markup applies to |
| Lot group | lots | grouping |
| Wage change | BoQ, lots, lot groups, items | scope of the wage escalation clause |
| Cost element | items and categories of a BoQ, other elements, consortium members | link between costs and work |
| Measurement, trade item | BoQ item, by its ordinal number | reference to the tendered work |

## Contract and award frame

The award contains information that is not attached to individual items:

- **Award procedure**: award type, special award type, currency
- **Dates**: bid date, opening date, end of the award period, place of submission,
  start and end of execution
- **Contract**: order number and date, kind and date of acceptance
- **Securities**: warranty duration and end, performance and warranty bond in percent
- **Payment**: up to three cash discounts (Skonto), each with a percentage and a number of days or a
  date. The bidder offers them (84, 85), and the order contains them (86, 87). Since 3.2, the
  tender (83) has no field for them. In the invoice (89), they are the terms of payment.
- **Wage escalation**: reference wage, change factor, price reduction in percent, scope
- **Maintenance**: kind of maintenance and treatment, date and time of order handover,
  who orders for whom, urgency
- **Master agreement** (in 81–83, 86, 87, 52, 83Z and 86ZR): whether it is a
  markup/markdown procedure, label of the construction work, work areas with estimated
  annual value, measure number, term (start and duration in months or end), conclusion date,
  contract version, contract values (total, maximum), number of agreements and share of the
  orders per agreement, value limit and surcharge for very small orders, awarding agency,
  requester
- **Call order** (in 81, 82, 52 and 86ZE): contact person, certifier of the hours
  worked, place of the work

## Additional texts

Where GAEB has no field, there are **additional texts**, each with a full version and
optionally a short one. They exist for the document, the project, the award, the parties and
places of an award or invoice, products and articles, in trade for the transaction, and in a
cost determination for its header and its information status.
