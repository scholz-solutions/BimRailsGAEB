# 2.2 Costs and calculation (50.1, 50.2, 51.1, 51.2, 52)

## Purpose

The process covers the costs of a construction project and the prices of a bill of
quantities:

- **50 Construction cost catalogue**: object-neutral "collections of construction price
  information on building components and building elements", which can be described by
  partial works. Phase numbers ending in 0 are reserved for project-independent
  information.
- **51 Cost determination**: project-related cost determination, "e.g. according to
  DIN 276", exchanged in one of four stages depending on the planning status (see
  [phase transitions](#phase-transitions)).
- **52 Calculation data**: the calculation of a bill of quantities, i.e. how its prices
  come about.

Source: GAEB technical documentation DA XML 3.4 (2026-09), sections 3.3 and 10.
Quotations are translated from German.

## Phases

| Phase | Domain content |
|---|---|
| 50.1 / 50.2 Object-neutral construction cost catalogue (with / without breakdown information) | Construction price information on building components and building elements, without project reference |
| 51.1 / 51.2 Project-related cost determination (with / without breakdown information) | Cost determination for a project in the stages cost estimate, cost calculation, pre-tender estimate or final cost statement |
| 52 Calculation data | Bill of quantities with calculation data (costs per cost type and item); according to the technical documentation for bidding consortia in the bid phase and for catalogues with standard cost rates from construction databases |

50 and 51 themselves are not phases but the shared basis of the variants `.1` and `.2`.

## Phase transitions

### The stages of cost determination (51)

The development of costs from estimate to final statement happens within phase 51.
According to the technical documentation, "depending on the respective planning status
[…] four stages of cost determination can arise and be exchanged":

```mermaid
flowchart LR
    EST["Kostenschätzung<br/>(cost estimate)"] --> CALC["Kostenberechnung<br/>(cost calculation)"]
    CALC --> PRE["Kostenanschlag<br/>(pre-tender estimate)"]
    PRE --> FIN["Kostenfeststellung<br/>(final cost statement)"]
```

| Stage | Purpose according to the GAEB technical documentation | HOAI (German fee regulation for architects and engineers), annex 10.1 (buildings and interiors), basic service |
|---|---|---|
| Kostenschätzung (cost estimate) | for decisions in preliminary planning | work stage 2 preliminary planning: "cost estimate according to DIN 276" |
| Kostenberechnung (cost calculation) | detailed determination of the expected costs | work stage 3 design planning: "cost calculation according to DIN 276 and comparison with the cost estimate" |
| Kostenanschlag (pre-tender estimate) | basis for the award decision and cost control during construction | no term in annex 10.1; in domain terms it corresponds to work stage 6/7 "determining the costs on the basis of bills of quantities priced by the planner" (assignment inferred) |
| Kostenfeststellung (final cost statement) | determination of the costs actually incurred on the basis of the checked final invoice | work stage 8 site supervision: "final cost statement, for example according to DIN 276" |

Notes:

- The technical documentation names DIN 276 and the planning status, not the HOAI. The
  HOAI column comes from the HOAI itself.
- "Kostenanschlag" appears in the HOAI only in annex 14 (structural design, work stage 7,
  special service "contributing to the pre-tender estimate according to DIN 276 …") and
  annex 15 (technical equipment, work stage 8, "cost control … compared with the contract
  prices and the pre-tender estimate").
- For the eligible costs, § 4 (1) HOAI refers to DIN 276-1:2008-12. The schema names
  DIN 276 only as a catalogue type (cost groups, editions 1981 to 2018).
- The stage is not a phase of its own. It can be given via the optional "kind" of the
  cost determination; neither the schema nor the technical documentation maps its
  English values (cost estimate, cost estimation, cost determination, cost planning,
  other) to the four stages.

### Variants .1 and .2

- **.1 (with breakdown information)**: Each element carries only the identifier of its
  own level; the full identifier results together with the parent levels. According to
  the technical documentation common for numeric structures similar to the ordinal
  number (1 / 1.1 / 1.1.1).
- **.2 (without breakdown information)**: Each element carries the full identifier.
  According to the technical documentation common for structures similar to DIN 276
  (300 / 310 / 314).
- In the schema 50.1 also allows no sub-elements; 50.2, 51.1 and 51.2 allow them.

### Construction cost catalogue, cost determination and calculation

- **50 Construction cost catalogue** is project-neutral.
- **51 Project-related cost determination** relates to a project and can additionally
  refer to items of an **existing project BoQ**.
- **52 Calculation data** is always based on an existing bill of quantities.
- The schema provides no reference between 50, 51 and 52.

## Cost determination (50.1, 50.2, 51.1, 51.2)

Cost determination looks at the building not by work but by **costs**: broken down into
cost sections and cost elements, which are linked to BoQ items as needed.

```mermaid
flowchart TB
    CD["Cost determination"] --> CS1["Cost section<br/>e.g. cost group 300"]
    CS1 --> CS2["Cost section<br/>e.g. cost group 330"]
    CS2 --> E1["Cost element<br/>e.g. exterior wall"]
    E1 --> E2["Sub-element<br/>(not in 50.1)"]
    E1 -.reference.-> BOQ["BoQ item / BoQ section"]
    CS2 --> D["Dimension element"]
    CS2 --> CAT["Category element"]
```

GAEB does not describe the domain meaning of dimension and category elements; the table
only lists which information they carry.

| Term | Meaning |
|---|---|
| Cost determination | Kind (named in English in the schema: cost estimate, cost estimation, cost determination, cost planning, other), method (area method, object comparison, element method, other), price level, information status with the underlying documents |
| Cost section | Breakdown level, e.g. cost group; with share and total |
| Cost element | cost-bearing element with quantity, unit, unit price, surcharge, total amount; for catalogue data a price range from/mean/to |
| Dimension element | Element with quantity, unit and surcharge, without price |
| Category element | Element with surcharge, without quantity and price |
| Property | named value with a quantity formula (formula and value), possibly with a reference to a CAD object |
| Reference group | Link of a cost element to BoQ items, BoQ sections (trade/work area for budgeting) or other elements, each optionally with a percentage share and kind of reference (base, alternative, optional); for BoQ items, item values can be overridden; to joint venture members |

## Calculation (52)

The calculation is a bill of quantities that shows **how the prices come about**:

- **Cost types** are defined for the BoQ, according to the technical documentation main
  cost types (allocation areas), e.g. wages, material, equipment, subcontractors. Each
  has a key, a label, a unit and a surcharge in percent.
- Each item receives **cost rates**. Each refers to a cost type and can contain
  quantity, unit, output (e.g. m²/h) and calculation value. According to technical
  documentation 3.3 (2023-01): calculation value = quantity × cost per unit / output.
- Surcharge items have no cost rates.

According to the technical documentation, costs are exchanged accumulated per main cost
type plus surcharge and allocation costs. Calculation data can only be imported into an
existing bill of quantities.

Cost types and cost rates are not limited to the calculation (52). The universal BoQ
data (80) and the bills of quantities within a cost determination (50.x, 51.x) can carry
them as well.

All other content of the bill of quantities (breakdown, item kinds, quantities, prices,
texts) is described by the process [bill of quantities](bill-of-quantities.md). The
BoQs in 52 and in 50.x/51.x can also carry the item kinds of the
[time contract](time-contract.md), 52 also framework contract and call-off order
details.

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | Bills of quantities within the cost determination | A cost determination (50.x, 51.x) can itself contain several BoQs |
| [Bill of quantities](bill-of-quantities.md) | Reference of cost elements to BoQ items and BoQ sections | Reference groups (50.x, 51.x) |
| [Bill of quantities](bill-of-quantities.md) | Reference to items of an existing project BoQ | only in 51.x, via BoQ name and ordinal number |
| [Bill of quantities](bill-of-quantities.md) | Kostenanschlag (pre-tender estimate) | The pre-tender estimate exists twice: as a stage of cost determination (51, broken down by costs) and as phase 82 (BoQ with estimated prices, broken down by work). According to the technical documentation both serve the award decision and cost control during execution. Whether a project BoQ that 51.x refers to is a pre-tender estimate BoQ (82) is not defined by the schema |
| [Bill of quantities](bill-of-quantities.md) | Calculation of a BoQ | 52 is itself a BoQ, extended by cost types and cost rates |
| [Time contract](time-contract.md) | Time contract item kinds | The BoQs in 52 and in 50.x/51.x can contain the item kinds of the time contract, 52 also framework contract and call-off order details |

---

← [2.1 Quantity determination](quantity-determination.md) · [Contents](../README.md) · [2.3 Room book](room-book.md) →
