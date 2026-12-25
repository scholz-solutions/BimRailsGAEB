# Costs and calculation (50.1, 50.2, 51.1, 51.2, 52)

This process covers the costs of a construction project and the prices of a bill of
quantities. The schemas provide no reference between the phases.

| Phase | Content |
|---|---|
| 50 Construction cost catalogue (Baukostenkatalog) | Prices of building components and elements, independent of a project. The elements can be described by items of a BoQ. |
| 51 Cost determination (Kostenermittlung) | The costs of a project, e.g. according to DIN 276, the German standard for building costs, in one of [four stages](#the-stages-of-a-cost-determination) |
| 52 Calculation data (Kalkulationsdaten) | How the prices of a BoQ come about. The members of a consortium exchange them while they prepare a bid, and databases provide standard costs in this way. |

Phases 50 and 51 have two variants, which differ in the numbers of sections and elements:

- **.1**: each has only the part of the number for its own level; the full number results
  together with the levels above. This is common for numbers such as 1 / 1.1 / 1.1.1.
- **.2**: each has the full number. This is common for the cost groups of DIN 276, such as
  300 / 310 / 314.

## Cost determination (50, 51)

A cost determination looks at the building not by work but by **costs**. It consists of cost
sections and cost elements, which are linked to BoQ items as needed.

```mermaid
flowchart TB
    CD["Cost determination"] --> CS1["Cost section<br/>e.g. cost group 300"]
    CS1 --> CS2["Cost section<br/>e.g. cost group 330"]
    CS2 --> E1["Cost element<br/>e.g. exterior wall"]
    E1 --> E2["Sub-element<br/>(not in 50.1)"]
    E1 -.reference.-> BOQ["BoQ item / BoQ category"]
    CS2 --> D["Dimension element"]
    CS2 --> CAT["Category element"]
```

| Term | Content |
|---|---|
| Cost determination | Kind, method (by area, by comparison with other buildings, by elements, other), price level, information status with the underlying documents |
| Cost section | Breakdown level, e.g. cost group; with share and total |
| Cost element | Element with quantity, unit, unit price, markup and total; for catalogue data a price range from/mean/to |
| Dimension element | Element with quantity, unit and markup, without price |
| Category element | Element with markup, without quantity and price |
| Property | Named value with a formula and its result, possibly with a reference to a CAD object |

GAEB does not explain what dimension and category elements are for.

A cost determination can contain several BoQs. A cost element can refer to their items and
categories, to other elements and to members of a consortium. All but the last can have a
share in percent and a kind (base, alternative, optional). A reference to an item can also
replace values of the item. Only in 51, an element can refer to an item of the project's BoQ
in another file, by the BoQ name and the ordinal number.

### The stages of a cost determination

The planning status decides which of four stages a cost determination has. All of them use
phase 51.

| Stage | Purpose |
|---|---|
| Kostenschätzung (rough estimate) | for decisions in preliminary planning |
| Kostenberechnung (cost calculation) | detailed determination of the expected costs |
| Kostenanschlag (cost estimate) | basis for the award decision and cost control during construction |
| Kostenfeststellung (final cost statement) | determination of the costs actually incurred on the basis of the checked final invoice |

The cost determination has no field for the stage. Its optional kind seems to be meant for
it, but GAEB does not say which of the English values (cost estimate, cost estimation, cost
determination, cost planning, other) stands for which stage.

The Kostenanschlag exists twice: as a stage of cost determination, broken down by costs, and
as [phase 82](bill-of-quantities.md#phases), a BoQ with estimated prices, broken down by
work.

## Calculation (52)

The calculation is a bill of quantities that shows **how the prices come about**:

- **Cost types** are defined once for the BoQ, e.g. wages, material, plant, subcontractors.
  Each has a key, a label, a unit and a markup in percent.
- Each item can have any number of **cost approaches**. Each refers to a cost type and can
  contain quantity, unit, output (e.g. m²/h) and calculation value:
  calculation value = quantity × cost per unit / output.
- Markup items have no cost approaches.

A receiver can only import calculation data into a BoQ that it already has.

Cost types and cost approaches also exist in the universal BoQ data (80) and in the BoQs of a
cost determination (50, 51). The BoQs of 50 to 52 can also contain the item kinds of the
[time contract](time-contract.md).
