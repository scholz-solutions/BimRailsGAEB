# 2.3 Room book (61, beta)

## Purpose

The room book breaks a building down **spatially** instead of by work or costs.

## Phases

| Phase | Domain content |
|---|---|
| 61 Room book *(beta)* | Spatial breakdown of a building with building elements and furnishings |

61 is not in the list of phases that the other GAEB schemas share; the room book schema
has its own phase field. It is labelled "Nachtrag" (change order) there, which does not
match the content. The name "room book" comes from the annotation of the content.

## Phase transitions

The process has only one phase.

## Content

```mermaid
flowchart TB
    SITE["Site"] --> BLD["Building"]
    BLD --> ST["Storey"]
    ST --> R["Room"]
    R --> E1["Building element<br/>e.g. wall, door"]
    R --> E2["Furnishing<br/>e.g. table, socket"]
    E1 -.-> C["Catalogue values<br/>e.g. DIN 277, STLB-Bau"]
    E2 -.-> C
    R -.-> C
```

- The levels (up to 10) are defined once and follow IFC.
- Every level carries building elements and furnishings. Both are one shared element,
  distinguished by the IFC element type (e.g. wall, furniture).
- Catalogue references exist on building elements and furnishings and on the levels
  themselves.
- Properties are given via **catalogue references**, as text, number with unit (also as
  a formula) or date.

## Interfaces to other processes

The schema has no reference to other GAEB processes, neither to BoQ items nor to cost
elements. A link only arises indirectly when the same catalogues (e.g. DIN 277,
STLB-Bau) are also used in other processes.

---

← [2.2 Costs and calculation](costs-and-calculation.md) · [Contents](../README.md) · [2.4 Bill of quantities](bill-of-quantities.md) →
