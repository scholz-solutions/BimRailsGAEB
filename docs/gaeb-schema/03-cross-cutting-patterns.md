# 3. Cross-cutting domain patterns

These patterns appear in all transactions and at many levels.

## 3.1 Parties and roles

Parties always appear in a **role**. Every role can have an address (name, street, city,
contact, VAT ID, bank account) and carries role-specific identifiers. The address is
mandatory:

- for the invoice issuer (89, 89B) and the invoice recipient (89)
- for the bidder/contractor in 84, 84Z, 86, 86ZR and 87
- for the client in 83Z, 86, 86ZR and 87
- for the place of execution in 83Z, 86, 86ZE, 86ZR and 87
- in trade for customer, supplier, delivery place and planner

Only the invoice issuer (mandatory), the invoice recipient (optional) and the supplier
in trade (mandatory) have a tax number.

| Transaction | Roles |
|---|---|
| Award | **Client** (with award number, debtor number), **requiring body** (for whom the building is built), **bidder/contractor** (with bidder number, creditor number, industry, employers' liability insurance association), **place of execution**, **place of notification**, **awarding authority** (for framework contracts) |
| Invoice | additionally **invoice issuer** and **invoice recipient** (only 89) |
| Measurement | **Client**, **contractor**, additionally **creator** and **checker** of the quantity determination |
| Trade | **Customer**, **supplier**, **delivery place**, **planner** |
| Cost determination | **Joint venture members** (parties of a joint venture) |
| Item | **Manufacturer** of a product |

## 3.2 Classification via catalogues

Almost every subject – BoQ, section, item, partial quantity, address, measurement row –
can be assigned to one or more **catalogues**:

- cost groups according to DIN 276 (editions 1981 to 2018)
- places (e.g. construction phase, room)
- trades
- cost centres
- BIM objects
- other catalogues of the user

The catalogues used are named **once per transaction** (in the BoQ, in the cost
determination, in the trade transaction, in the measurement); after that only
"catalogue X, entry Y, possibly with a share" is assigned. An assignment can be
proportional, as a percentage (e.g. 60 % cost group 330, 40 % cost group 340) or
absolute as a quantity. For each catalogue it is defined whether assignment is unique,
multiple, percentage and/or absolute. For addresses the catalogue assignment is an
alternative to the ILN.

This allows **evaluations across the work breakdown**: the BoQ is structured by trades,
yet the costs can be summed by cost groups, cost centres or construction phases.

Further classifications:

- **CPV** (EU procurement vocabulary) for BoQ and sections
- **Sustainability indicators**, defined once for the BoQ and rated per item

## 3.3 Totals at every level

Totals exist for the whole BoQ, every lot group, every section and, in cost
determination, for every cost section. In domain terms a total contains:

```text
Sum of the items
− discount (percentage or absolute)   or   lump sum
= net total
  of which per unit price component (wages, materials, …)
+ VAT (possibly split by tax rate)
= gross total
```

## 3.4 Change orders

Changes to the contract are part of the model. The whole BoQ, sections, items, surcharge
items, note texts and execution descriptions can be assigned to a **change order**. A
change order has a number; BoQ, section, item and surcharge item additionally have a
status that represents its life cycle:

```mermaid
stateDiagram-v2
    [*] --> identified
    identified --> announced
    announced --> offered
    offered --> withdrawn
    offered --> rejected
    rejected --> objection
    offered --> accepted_in_principle
    accepted_in_principle --> approved
```

The order of the states is inferred from the domain; GAEB only defines the states. The
award also carries details per change order: number, status, exchange phase of the
change order, creator, justification, date of commissioning, label of the contract BoQ.
The exchange phase has the values CallChangOrder, SupplBid and SupplAgree; the schema
does not explain them, by their names they stand for request, change order bid and
change order agreement.

## 3.5 Variants and alternatives

| Pattern | Level | Meaning |
|---|---|---|
| Base/alternative item | Item | Variants of a work, linked by group number and sequence number |
| Base/alternative section | Section | the same for whole sections |
| Alternative bid | Bid | own phase (85); the bidder proposes a different execution and marks for each section, item, surcharge item, note text and execution description whether it stays the same, is omitted, changed or new. The flag exists in 80–82, 85–87, 52 and in the BoQs of cost determination (50.x, 51.x) |
| Contingency item | Item | Work that may be needed |
| Lead description | Item | shared text, below it sub-descriptions with their own number, quantity and unit price |

For alternatives the model also records which variant was later **commissioned**.

## 3.6 References between subjects

Subjects refer to each other instead of repeating content:

| From | To | Purpose |
|---|---|---|
| Item | other item | Reference or repetition description |
| Item | execution description | shared description text |
| Provision item (typically: extension) | base deployment items | provision of equipment |
| Surcharge item | items | what the surcharge applies to |
| Lot group | lots | grouping |
| Wage change | BoQ, lots, lot groups, items | scope of the wage escalation clause |
| Cost element | BoQ items (possibly proportional), BoQ sections, other cost, category and dimension elements, joint venture members; only in 51 additionally items of an existing project BoQ | link between costs and work |
| Measurement, trade item | BoQ item (via the ordinal number) | reference to the tendered work |

## 3.7 Contract and award frame

The award includes information that is not attached to individual items:

- **Award procedure**: award type, special award type, currency
- **Dates**: bid date, opening date, end of the award period, place of submission,
  start and end of execution
- **Contract**: order number and date, kind and date of acceptance
- **Securities**: warranty duration and end, performance and warranty bond in percent
- **Payment**: cash discount levels
- **Wage escalation**: reference wage, change factor, price reduction in percent, scope
- **Maintenance**: kind of maintenance and treatment, date and time of order handover,
  order right, scheduling
- **Framework contract** (in 81–83, 86, 87, 52, 83Z and 86ZR): percentage
  mark-up/mark-down procedure, label of the construction work, work areas with estimated
  annual value, measure number, term (start and duration in months or end), conclusion
  date, contract version, contract values (total, maximum), order value key, value limit
  and surcharge for very small orders, awarding authority, requiring body
- **Call-off order** (in 81, 82, 52 and 86ZE): contact person, certifier of day-work
  sheets, place of execution

## 3.8 Free additional texts

Where the model has no dedicated place, there are **additional texts** (full version,
optionally also a short version): on the document, the project, the award, the roles of
the award (client, requiring body, bidder/contractor), places, products and articles, in
trade on the transaction and the invoice information, in the invoice (89, 89B) on the
invoice transaction, in cost determination on the details of the cost determination and
the information status, and in the price comparison (84P).

---

← [2.7 Trade](processes/trade.md) · [Contents](README.md)
