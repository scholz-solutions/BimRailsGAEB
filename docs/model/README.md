# Model

This page shows the types of the crate `bimrails-gaeb` and how they relate. The same types
serve all versions (3.1 to 3.4) and all supported phases of GAEB DA XML.

- [Entities](#entities): the most important types and their relations
- [Whole model](#whole-model): all types with their fields and their place in the XML
- [Value objects](#value-objects), [choices](#choices) and [value lists](#value-lists):
  what each type means

The colours in the diagrams stand for the kind of a type:

- An **entity** (blue) has a key (`PK`). Other parts of the document, or the document of
  the next phase, use the key to refer to it.
- A **value object** (grey) has no key. It belongs to the object that contains it.
- The **root** (green) is the document, which contains everything else.

A solid line means that the upper object contains the lower one. A dashed line is a
reference: a foreign key (`FK`) contains the key of an entity.

Fields of the type `Amount` are calculated from other fields. Fields without a place are
not in the XML. The phases 31, 50, 51 and 89 have some elements in other places;
the diagrams show those of the phases 52 and 80 to 87, and those of orders and invoices,
which only the phases for them have.

This page is written by hand. Please update it when you change the model.

## Entities

The diagram includes relations that go through value objects.

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef value fill:#f1f3f5,stroke:#868e96,color:#1b1b1b
    BillOfQuantities:::entity {
        String id PK "@ID"
    }
    Catalogue:::entity {
        String id PK "CtlgID"
    }
    Category:::entity {
        String id PK "@ID"
    }
    ChangeOrder:::entity {
        String number PK "CONo"
    }
    ConsortiumMember:::entity {
        String id PK "@ID"
    }
    CostDetermination:::entity {
        String id PK "@ID"
    }
    CostElement:::entity {
        String id PK "@ID"
    }
    CostSection:::entity {
        String id PK "@ID"
    }
    CostType:::entity {
        String key PK "@Key"
    }
    Description:::entity {
        String id PK "@ID"
    }
    Document:::root {
    }
    Item:::entity {
        String id PK "@ID"
    }
    LotGroup:::entity {
        String id PK "@ID"
    }
    MarkupItem:::entity {
        String id PK "@ID"
    }
    MaterialItem:::entity {
        String id PK "@ID"
    }
    OrderItem:::entity {
        String id PK "@ID"
    }
    PerformanceDescription:::entity {
        String id PK "@ID"
    }
    Project:::entity {
        String id PK "PrjID"
    }
    RawMaterialPrice:::entity {
        String id PK "Kind/@ID"
    }
    Remark:::entity {
        String id PK "@ID"
    }
    SubDescription:::entity {
        String number PK "SubDNo"
    }
    SustainabilityIndicatorInfo:::entity {
        String key PK "@Key"
    }
    TextComplement:::entity {
        String id PK "@ID"
        String mark PK "@MarkLbl"
    }
    BillOfQuantities ||--o{ Catalogue : has
    BillOfQuantities ||--o{ Category : has
    BillOfQuantities ||--o{ CostType : has
    BillOfQuantities ||--o{ Item : has
    BillOfQuantities ||--o{ LotGroup : has
    BillOfQuantities ||--o{ MarkupItem : has
    BillOfQuantities ||--o{ MaterialItem : has
    BillOfQuantities ||--o{ PerformanceDescription : has
    BillOfQuantities ||--o{ Remark : has
    BillOfQuantities ||--o{ SustainabilityIndicatorInfo : has
    Category ||--o{ Category : has
    Category ||--o{ Item : has
    Category ||--o{ MarkupItem : has
    Category ||--o{ MaterialItem : has
    Category ||--o{ PerformanceDescription : has
    Category ||--o{ Remark : has
    CostDetermination ||--o{ BillOfQuantities : has
    CostDetermination ||--o{ Catalogue : has
    CostDetermination ||--o{ ConsortiumMember : has
    CostDetermination ||--o{ CostElement : has
    CostDetermination ||--o{ CostSection : has
    CostElement }o..o{ Category : refers
    CostElement }o..o{ ConsortiumMember : refers
    CostElement ||--o{ CostElement : has
    CostElement }o..o{ CostElement : refers
    CostElement ||--o| Description : has
    CostElement }o..o{ Item : refers
    CostSection ||--o{ CostElement : has
    CostSection ||--o{ CostSection : has
    Description ||--o{ TextComplement : has
    Document ||--o| BillOfQuantities : has
    Document }o..o{ BillOfQuantities : refers
    Document }o..o{ Category : refers
    Document ||--o{ Catalogue : has
    Document ||--o{ ChangeOrder : has
    Document ||--o| CostDetermination : has
    Document }o..o{ Item : refers
    Document }o..o{ LotGroup : refers
    Document ||--o{ OrderItem : has
    Document ||--o| Project : has
    Document ||--o{ RawMaterialPrice : has
    Document }o..o{ RawMaterialPrice : refers
    Item }o..o{ CostType : refers
    Item ||--o| Description : has
    Item }o..o{ Item : refers
    Item }o..o| MarkupItem : refers
    Item }o..o| PerformanceDescription : refers
    Item ||--o{ SubDescription : has
    Item }o..o{ SustainabilityIndicatorInfo : refers
    LotGroup }o..o{ Category : refers
    MarkupItem ||--o| Description : has
    MarkupItem }o..o{ Item : refers
    MarkupItem }o..o| MarkupItem : refers
    MarkupItem }o..o| PerformanceDescription : refers
    MaterialItem ||--o| Description : has
    OrderItem ||--o| Description : has
    OrderItem }o..o| OrderItem : refers
    OrderItem }o..o{ RawMaterialPrice : refers
    PerformanceDescription ||--o{ Description : has
    Remark ||--o| Description : has
    SubDescription ||--o| Description : has
```

To keep the diagram readable, references to these two types are listed here instead:

- `Catalogue` is referred to by `BillOfQuantities`, `Category`, `CostDetermination`, `CostElement`, `CostSection`, `Description`, `Document`, `Item`, `LotGroup`, `MarkupItem`, `MaterialItem`, `OrderItem`, `PerformanceDescription`, `Project`, `Remark`, `SubDescription`, `TextComplement`.
- `ChangeOrder` is referred to by `BillOfQuantities`, `Category`, `Item`, `MarkupItem`, `PerformanceDescription`, `Remark`.

| Type | Key | Meaning |
|---|---|---|
| `BillOfQuantities` | `id` (`@ID`) | A bill of quantities (Leistungsverzeichnis). |
| `Catalogue` | `id` (`CtlgID`) | A catalogue that catalogue assignments refer to. |
| `Category` | `id` (`@ID`) | A category, e.g. a lot, section or title. |
| `ChangeOrder` | `number` (`CONo`) | A change order (Nachtrag). |
| `ConsortiumMember` | `id` (`@ID`) | A member of a consortium (Arbeitsgemeinschaft), or a single company. |
| `CostDetermination` | `id` (`@ID`) | The costs of a construction project (Kostenermittlung), or a construction cost catalogue (Baukostenkatalog). |
| `CostElement` | `id` (`@ID`) | A building element, e.g. an outer wall. |
| `CostSection` | `id` (`@ID`) | A section of a cost determination, e.g. a cost group (Kostengruppe). |
| `CostType` | `key` (`@Key`) | A cost type of the cost approaches (Kostenart), e.g. wages. |
| `Description` | `id` (`@ID`) | The short and long text of an item, markup item, remark, performance description or sub-description. |
| `Item` | `id` (`@ID`) | An item (Position). |
| `LotGroup` | `id` (`@ID`) | A lot group (Losgruppe): lots that are awarded together. |
| `MarkupItem` | `id` (`@ID`) | A markup item (Zuschlagsposition): a markup in percent on other items. |
| `MaterialItem` | `id` (`@ID`) | Material that is paid by its cost (Materialposition). |
| `OrderItem` | `id` (`@ID`) | An article of an order. |
| `PerformanceDescription` | `id` (`@ID`) | A performance description (Ausführungsbeschreibung) that items refer to. |
| `Project` | `id` (`PrjID`) | A project. |
| `RawMaterialPrice` | `id` (`Kind/@ID`) | The daily price of a raw material (DEL-Notierung), e.g. of copper. |
| `Remark` | `id` (`@ID`) | A remark (Hinweistext): text without quantity and price. |
| `SubDescription` | `number` (`SubDNo`) | A sub-description (Unterbeschreibung) of a leading description. |
| `SustainabilityIndicatorInfo` | `key` (`@Key`) | A sustainability indicator that items use. |
| `TextComplement` | `id` (`@ID`), `mark` (`@MarkLbl`) | A part of a text to be completed by the client or the bidder. |

## Whole model

The text behind a field is its place in the XML. If the place depends on a condition, it
is written as `condition: path`.

Two things are simplified. Choices do not appear; their content is connected directly to
the object that has the choice. `AdditionalText`, `Address`, `CatalogueAssignment` and
`Text` are used in so many places that they appear as fields instead of lines.

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef value fill:#f1f3f5,stroke:#868e96,color:#1b1b1b
    AdditionalText:::value {
        Text detail "DetailAddText"
        Text outline "OutlineAddText"
    }
    Address:::value {
        String name "Name1"
        String name2 "Name2"
        String name3 "Name3"
        String name4 "Name4"
        String street "Street"
        String postal_code "PCode"
        String city "City"
        String country "Country"
        String location_number "ILN"
        String contact "Contact"
        String phone "Phone"
        String fax "Fax"
        String email "Email"
        String vat_id "VATID"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Alternative:::value {
        String group "<Category>: ALNBGroupNo | ALNGroupNo"
        String number "<Category>: ALNBSerNo | ALNSerNo"
        Acceptance accepted "Accepted"
    }
    Article:::value {
        String brand "Brand"
        String number "ArtNo"
        String quantity "Qty"
        String unit "QU"
        AdditionalText[] additional_texts "AddText"
        Text outline "ArtOutline"
    }
    Attachment:::value {
        String name "Name"
        String text "Text"
        String description "Descrip"
        FileFormat format "Type"
        String data "Data"
    }
    AuditNote:::value {
        AuditStatus status "State"
        String date "CheckDate"
        String text "Annotation"
    }
    AwardInfo:::value {
        String bill_id "BoQID"
        Procedure procedure "Cat"
        SpecialAward special "SpecialType"
        String bid_date "BidDate"
        String opening_date "OpenDate"
        String opening_time "OpenTime"
        String award_period_end "EvalEnd"
        String submission_place "SubmLoc"
        String construction_start "CnstStart"
        String construction_end "CnstEnd"
        String contract_number "ContrNo"
        String contract_date "ContrDate"
        String acceptance_kind "AcceptType"
        String acceptance_date "AcceptDate"
        String warranty_duration "WarrDur"
        WarrantyUnit warranty_unit "WarrUnit"
        String warranty_end "WarrEnd"
        String performance_bond "PerformPcnt"
        String warranty_bond "WarrantPcnt"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Bank:::value {
        String name "LblBank"
        String bank_code "BRNo"
        String account_number "AcctNo"
        String bic "BIC"
        String iban "IBAN"
    }
    BillOfQuantities:::entity {
        String id PK "@ID"
        String name "BoQInfo/Name"
        String title "BoQInfo/LblBoQ"
        String date "BoQInfo/Date"
        TextCompleteness outline_completeness "BoQInfo/OutlCompl"
        String unit_price_components "BoQInfo/NoUPComps"
        String time_unit "BoQInfo/LblTime"
        CatalogueAssignment[] catalogue_assignments "BoQInfo/CtlgAssign"
    }
    Breakdown:::value {
        BreakdownKind kind "Type"
        String label "LblBoQBkdn"
        String length "Length"
        YesNo numeric "Num"
        Align alignment "Alignment"
    }
    CashDiscount:::value {
        String date "CashDiscDate"
        String percent "DiscountPcnt"
    }
    Catalogue:::entity {
        String id PK "CtlgID"
        CatalogueKind kind "CtlgType"
        String name "CtlgName"
        AssignmentKind assignment "CtlgAssignType"
    }
    CatalogueAssignment:::value {
        String catalogue_id FK "CtlgID"
        String code "CtlgCode"
        String quantity "Quantity"
        QuantityKind quantity_kind "Quantity/@Type"
    }
    Category:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        YesNo not_applicable "NotApplBoQ"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        YesNo markup_requested "BidUpDownReq"
        String markup "BidUpDownPct"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text label "LblTx"
    }
    ChangeOrder:::entity {
        String number PK "CONo"
        ChangeOrderPhase phase "COPhase"
        ChangeOrderStatus status "COStatus"
        PartyRole initiator "COInit"
        String contract_bill "RefBoQCOInfo"
        String date "CODate"
        Text reasons "COReas"
    }
    ChangeOrderMark:::value {
        String number FK "CONo"
        ChangeOrderStatus status "COStatus"
    }
    Communication:::value {
        String question "Question"
        String response "Response"
    }
    ComponentLabel:::value {
        String name "."
        ComponentKind kind "@Type"
    }
    ConsortiumMember:::entity {
        String id PK "@ID"
        String description "Description"
        Address address "Address"
    }
    ContractParty:::value {
        String data_processing_number "DPNo"
        String award_number "AwardNo"
        String account_number "<owner>: AcctRecNo | AcctsPayNo"
        String bidder_number "BidderNo"
        CountryKind country_kind "CntryType"
        String country "CntryName"
        Sector sector "SectorType"
        Preference preference "PrefBidType"
        Subcontracting subcontracting "SCType"
        AdditionalText[] additional_texts "AddText"
        Address address "Address"
    }
    CostApproach:::value {
        String cost_type FK "@Key"
        String quantity "CostApproachQty"
        String unit "CostApproachQU"
        String performance "Performance"
        String value "Value"
        String cost_per_unit
    }
    CostBasis:::value {
        String date "Date"
        AdditionalText[] documents "AddText"
    }
    CostDetermination:::entity {
        String id PK "@ID"
        String name "ECInfo/Name"
        String title "ECInfo/LblEC"
        CostDeterminationKind kind "ECInfo/ECType"
        CostMethod method "ECInfo/ECMethod"
        String date "ECInfo/Date"
        String price_date "ECInfo/DateOfPrice"
        CatalogueAssignment[] catalogue_assignments "ECInfo/CtlgAssign"
        AdditionalText[] additional_texts "ECInfo/AddText"
    }
    CostElement:::entity {
        String id PK "@ID"
        String number "@ElePart"
        String full_number "EleNo"
        String catalogue_id "CatID"
        YesNo bill_element "BillElement"
        String quantity "Qty"
        String unit "QU"
        String markup "Markup"
        String total "IT"
        Text label "Descr"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text remark "Remark"
    }
    CostReference:::value {
        String id FK "@IDRef"
        ReferenceKind kind "@Type"
        String portion "Portion"
    }
    CostSection:::entity {
        String id PK "@ID"
        String number "@ElePart"
        String full_number "EleNo"
        String portion "Portion"
        Text label "Descr"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    CostType:::entity {
        String key PK "@Key"
        String unit "CostTypeUnit"
        String markup "Markup"
        Amount total
        Text description "CostDescription"
    }
    CpvCode:::value {
        String code "CPVNo"
        String text "CPVText"
    }
    Creation:::value {
        String date "Date"
        String time "Time"
        String software "ProgSystem"
        String converter "ProgName"
        String certificate "Certific"
    }
    Currency:::value {
        String code "@iso +code: Cur/@ISO | Cur"
        String label "CurLbl"
    }
    Description:::entity {
        String id PK "@ID"
        String standard_number "StLNo"
        StandardLibrary standard_library "StLNo/@Type"
        String catalogue_number "WICNo"
        YesNo standard_text_a "CompleteText/ComplTSA"
        YesNo standard_text_b "CompleteText/ComplTSB"
        YesNo outline_standard_text_a "+detail: CompleteText/OutlineText/OutlTSA | OutlineText/OutlTSA"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text detail "CompleteText/DetailTxt"
        Text outline "+detail: CompleteText/OutlineText/OutlTxt | OutlineText/OutlTxt"
        Text submission_comment "SubmissionComment"
    }
    Dimensions:::value {
        String unit "UM"
        String height "Height"
        String width "Width"
        String length "Length"
    }
    Document:::root {
        Version version "GAEBInfo/."
        Phase phase "Award/DP"
        String white_space "@xml:space"
        AdditionalText[] additional_texts "AddText"
        AdditionalText[] award_texts "Award/AddText"
    }
    DueDate:::value {
        String date "@offer: OfferFixedPriceDate | DeliveryDate"
        String time "@offer: OfferFixedPriceTime | DeliveryTime"
        String week "@offer: OfferFixedPriceWeek | DeliveryWeek"
    }
    Image:::value {
        String data "."
        Align align "@align"
        String border "@border"
        String horizontal_space "@hspace"
        String vertical_space "@vspace"
        String width "@width"
        FileFormat format "@Type"
        String name "@Name"
        String encoding "@Encoding"
    }
    IndividualOrder:::value {
        String contact "InfoPerson"
        String attestor "AttestPerson"
        Text location "CnstSiteLoc"
    }
    Insurance:::value {
        String name "InsAsName"
        String since "InsAsDate"
        String number "InsAsNo"
    }
    Invoice:::value {
        String number "@trade @previous: InvoiceNo | InvoiceHeader/InvoiceNo"
        String reference_number "InvoiceHeader/RefInvoiceNo"
        String date "@trade @previous: InvoiceDate | InvoiceHeader/InvoiceDate"
        InvoiceKind kind "@previous: InvoiceType | InvoiceHeader/InvoiceType"
        YesNo credit_note "InvoiceHeader/CreditNote"
        Settlement settlement "InvoiceHeader/SettlementType"
        String sequence_number "InvoiceHeader/SequentialNo"
        String service_start "InvoiceHeader/ServiceProvisionStartDate"
        String service_end "InvoiceHeader/ServiceProvisionEndDate"
        String budget_item "BudgetDept"
        String booking_number "BookingNo"
        String quantity_determination_note "QuantityDeterminationRemark"
        String legal_text "StandardText"
        String value_date "ValutaDate"
        AdditionalText[] additional_texts "@trade: AddText"
        String vat_amount "TotalVAT"
        String total_net "Total"
        String total_gross "@trade: InvoiceTotalsGross | TotalGross"
    }
    InvoiceShare:::value {
        InvoiceShareKind kind "InvoiceShareType"
        String label "Description"
        String amount "Total"
        String percent "Percent"
        YesNo counterclaim "CounterClaim"
    }
    InvoiceTotal:::value {
        String vat_percent "VATRate"
        String total "ItemTotal"
    }
    Item:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        String index "@RNoIndex"
        YesNo quantity_to_be_determined "QtyTBD"
        String quantity "Qty"
        String predicted_quantity "PredQty"
        String billed_quantity "BillQty"
        String unit "QU"
        Amount total "IT"
        String vat "VAT"
        PriceInfo price_info "PriceInfo"
        String time_quantity "TimeQu"
        YesNo leading_description "SumDescr"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        YesNo markup_requested "BidUpDownReq"
        String markup "BidUpDownPct"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text[] bidder_comments "BidComm"
    }
    ItemFlags:::value {
        Provisional provisional "Provis"
        YesNo provisional_accepted "ProvisAccpt"
        YesNo lump_sum "LumpSumItem"
        YesNo not_applicable "NotAppl"
        YesNo not_offered "NotOffered"
        YesNo hourly "HourIt"
        YesNo key "KeyIt"
        YesNo price_breakdown "UPBkdn"
        YesNo markup "MarkupIt"
    }
    LifeCycleStage:::value {
        String key "@Key"
        String value "@Value"
    }
    LotGroup:::entity {
        String id PK "@ID"
        String number "LotGrNo"
        String[] lots FK "RefLotNo/@IDRef"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Maintenance:::value {
        MaintenanceKind kind "MaintType"
        MaintenanceProcess process "ProcessType"
        String handover_date "ContrTransDate"
        String handover_time "ContrTransTime"
        OrderLaw law "ContrLaw"
        Urgency urgency "Deadline"
    }
    MarkedQuantity:::value {
        String item FK "RefItem/@IDRef"
        String quantity "SubQty"
    }
    MarkupItem:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        String index "@RNoIndex"
        String[] items FK "RefItem/@IDRef"
        MarkupKind kind "MarkupType"
        Amount marked_total "ITMarkup"
        String markup "Markup"
        String discount_percent "DiscountPcnt"
        Amount total "IT"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    MasterAgreement:::value {
        YesNo bidding_up_down "BidUpDown"
        String number "MastAgrNo"
        String start "MastAgrBeg"
        String duration "MastAgrDur"
        String end "MastAgrEnd"
        String date "MastAgrDate"
        String version "MastAgrVers"
        String total_value "TotContrVal"
        String minimum_value "MinContrVal"
        String minimum_markup "MinContrAwd"
        String maximum_value "MaxContrVal"
        String order_share "ContrValCode/Percent"
        String agreement_count "ContrValCode/Number"
        Address awarding_agency "AwardAgencyAdr"
        Text description "Descrip"
        Text label "MastAgrLbl"
        Text requester "CostResponsible"
    }
    MaterialItem:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        String index "@RNoIndex"
        String predicted_total "PredIT"
        String markup "BidUpDownPct"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    NamedAddress:::value {
        String number "@trade: IDNo | <requesters>: RequestIDNo | <construction>: CnstSiteIDNo | NotifSiteIDNo"
        String name "<requesters>: RequestName | <construction>: CnstSiteName | NotifSiteName"
        AdditionalText[] additional_texts "AddText"
        Address address "Address"
        String tax_number "TaxNo"
        String registration_number "RegNo"
    }
    Order:::value {
        InquiryKind inquiry_kind "OrderInfo/Inquiry"
        CallOff call_off "OrderInfo/CallOrder"
        String repeated_order_number "OrderInfo/RepOrder"
        String inquiry_number "OrderInfo/InquiryNo"
        String quotation_number "OrderInfo/OfferNo"
        String order_number "OrderInfo/PartNo"
        String confirmation_number "OrderInfo/OrderConfNo"
        String opening_date "OrderInfo/TenderDate"
        DeliveryKind delivery_kind "OrderInfo/DeliveryType"
        String fixed_price_date "OrderInfo/FixedPriceDate"
        String shipment "OrderInfo/ModeOfShipment"
        AdditionalText additional_text "OrderInfo/AddText"
        String vat "OrderInfo/VAT"
        String special_payment_period "OrderInfo/SpecialPayTime"
        String customer_reference "OrderInfo/CustomerReferenceNo"
        String supplier_reference "OrderInfo/SupplierReferenceNo"
        String delivery_note_number "OrderInfo/DeliveryNo"
        String delivery_note_date "OrderInfo/DeliveryNoteVoucherDate"
        String actual_delivery_date "OrderInfo/ProvisionDate"
        CatalogueAssignment[] catalogue_assignments "OrderInfo/CtlgAssign"
    }
    OrderItem:::entity {
        String id PK "@ID"
        OrderItemKind kind "ItemChara"
        OrderItemRole role "ItemType"
        String repeated_item FK "RepOrder"
        DeliveryStatus delivery_status "DeliveryChara"
        YesNo service "Service"
        String gtin "EAN"
        String article_number_issuer "ArtNoID"
        String article_number "ArtNo"
        String other_article_number_issuer "SupplierArtNoID"
        String other_article_number "SupplierArtNo"
        String customer_article_number "3.1: CustumerArtNo | CustomerArtNo"
        String catalogue_article_number "CatalogArtNo"
        String catalogue_number "CatalogNo"
        String quantity "Qty"
        String unit "QU"
        String unit_code "QU/@ISO"
        YesNo in_stock "StorageGoods"
        Text[] bidder_comments "BidComm"
        String list_price "OfferPrice"
        String net_price "NetPrice"
        String price_basis "PriceBasis"
        String price_unit "AQU"
        Address[] delivery_addresses "Address"
        String shipment "ModeOfShipment"
        DeliveryKind delivery_kind "KindOfDate"
        PriceSource price_source "PriceChara"
        String vat "VAT"
        String actual_delivery_date "ProvisionDate"
        YesNo needs_clarification "TechnClarification"
        String order_item_number "OrderPosNo"
        String country_of_origin "CountryOfOrigin"
        YesNo cash_discount_allowed "Discountable"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    OrderItemReference:::value {
        String customer_number "3.1: Costumer | Customer"
        String customer_sub_number "3.1: CostumerSubNo | CustomerSubNo"
        CatalogueAssignment[] customer_assignments "CustomerCtlgAssign"
        String supplier_number "Supplier"
        String supplier_sub_number "SupplierSubNo"
        CatalogueAssignment[] supplier_assignments "SupplierCtlgAssign"
    }
    Payment:::value {
        String vat_amount "TotalVAT"
        String cash_discount "DiscountAmt"
        String cash_discount_vat "DiscountVATAmt"
        String total_net "Total"
        String date "PaymentDate"
        InvoiceKind invoice_kind "InvoiceType"
        String invoice_number "InvoiceNo"
        String number "PaymentNo"
        String note "PaymentNote"
    }
    PaymentDays:::value {
        String days "@Days"
        DayKind kind "@TypeOfDays"
    }
    PerformanceDescription:::entity {
        String id PK "@ID"
        String number "PerfNo"
        String label "PerfLbl"
        String change_order_number FK "CONo"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Price:::value {
        String unit "UP"
        String above_110 "UP110"
        String[] components "UPComp#"
        String discount_percent "DiscountPcnt"
    }
    PriceModification:::value {
        String kind "Type"
        String quantity "SubQty"
        String threshold "Threshold"
        String name "Name"
        String raw_material_price FK "3.1 +raw_material_price: Quotation/@ID | Quotation/@IDRef"
        PriceChange change "*"
    }
    PriceRange:::value {
        String from "@wage: UPWgFrom | UPFrom"
        String average "@wage: UPWgAvg | UPAvg"
        String to "@wage: UPWgTo | UPTo"
    }
    Product:::value {
        AdditionalText[] additional_texts "AddText"
        Address manufacturer "Address"
    }
    Project:::entity {
        String name "NamePrj"
        String id PK "PrjID"
        String title "LblPrj"
        YesNo bid_comments_allowed "BidCommPerm"
        YesNo alternative_bids_allowed "AlterBidPerm"
        String unit_price_decimals "UPFracDig"
        AdditionalText[] additional_texts "AddText"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text description "Descrip"
    }
    ProjectItemReference:::value {
        String bill "BoQName"
        String number "BoQItemRNo"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Property:::value {
        String id "@ID"
        String name "Name"
        String formula "ArithmeticQuantityApproach"
        String value "ValueQuantityApproach"
        String unit "QU"
        PropertySource source "Type"
        String cad_id "CAD_ID"
        Text label "LblProp"
    }
    QuantityDetermination:::value {
        String quantity "Qty"
    }
    QuantityDeterminationInfo:::value {
        String id "@ID"
        QuantityMethod method "MethodDescription"
        String order "OrdDescr"
        String project "ProjDescr"
        String service_start "ServiceProvisionStartDate"
        String service_end "ServiceProvisionEndDate"
        Address checker "Profiler"
        Address creator "Creator"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    QuantityDeterminationLine:::value {
        String takeoff "QTakeoff/@Row"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    QuantitySplit:::value {
        String percent "QtyPcnt"
        String quantity "Qty"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    RawMaterialPrice:::entity {
        String id PK "Kind/@ID"
        String from "PriceFrom"
        String to "PriceTo"
        String conversion_factor "ConversionRate"
    }
    RawMaterialShare:::value {
        Metal material "Resource"
        String quantity "@metal: BaseValue | Base"
        String unit "@metal: BU | UnitBase"
        String base_price "BaseDELQuotation"
        String current_price "CurDELQuotation"
    }
    ReferenceGroup:::value {
        String title "Title"
    }
    Remark:::entity {
        String id PK "@ID"
        String change_order_number FK "CONo"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Site:::value {
    }
    Span:::value {
        String text "."
        String class "@class"
        String style "@style"
    }
    StlbBau:::value {
        String catalogue "STLBBauCtlg/CtlgName"
        String version "STLBBauCtlg/VersDate"
        String work_category "STLBBauCtlg/WCtg"
        String group "STLBBauCtlg/Group"
        String cost_group "STLBBauCtlg/CostGrp"
    }
    StlbCharacteristic:::value {
        String characteristic "ArtChrIdent"
        String index "ArtChIdx"
        String value "ChVIdent"
        YesNo in_outline "OutlTextPart"
    }
    SubDescription:::entity {
        String number PK "SubDNo"
        YesNo quantity_requested "QtySpec"
        YesNo quantity_to_be_determined "QtyTBD"
        String quantity "Qty"
        String unit "QU"
        YesNo unit_price_requested "UPSpec"
        YesNo price_breakdown "UPBkdn"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    SustainabilityIndicator:::value {
        String key FK "@Key"
        String value "@Value"
        String unit "@UoM"
        String conversion_factor "@ConversionFactor"
        String source "Source"
        String comment "Comment"
    }
    SustainabilityIndicatorInfo:::entity {
        String key PK "@Key"
        String description "IndicatorInfo/Desc"
    }
    Table:::value {
        String class "@class"
        String style "@style"
        Align align "@align"
        String border "@border"
        String cell_padding "@cellpadding"
        Frame frame "@frame"
        String height "@height"
        String width "@width"
        String organization "@org"
        Text[] rows "tr"
    }
    Text:::value {
        String style_sheet "Style"
        String style_sheet_type "Style/@type"
        String[] content_attachment "attachment"
        String class "@class"
        String style "@style"
        String width "@textWidth"
        String start "@start"
        Align align "@align"
        VerticalAlign vertical_align "@valign"
        String column_span "@colspan"
        String row_span "@rowspan"
        Text[] content
    }
    TextComplement:::entity {
        String value_decimal "ComplBodyDec/@Value"
        String value_integer "ComplBodyInt/@Value"
        String id PK "@ID"
        String mark PK "@MarkLbl"
        PartyRole completed_by "@Kind"
        YesNo empty "@Empty"
        String characteristic "@ArtChrIdent"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text body "ComplBody"
        Text caption "ComplCaption"
        Text tail "ComplTail"
    }
    TextSource:::value {
        TextReference kind "RefDescr"
        String item FK "RefRNo/@IDRef"
        String performance_description FK "RefPerfNo/@IDRef"
    }
    Totals:::value {
        Amount total "Total"
        String discount_percent "DiscountPcnt"
        String discount_amount "DiscountAmt"
        Amount total_after_discount "TotAfterDisc"
        String lump_sum "TotalLSUM"
        String vat "VAT"
        Amount total_net "TotalNet"
        Amount[] total_net_components "TotalNetUpComp/UpComp#"
        Amount vat_amount "VATAmount"
        Amount total_gross "TotalGross"
    }
    Usage:::value {
        HoldOutKind kind "HoldOutType"
        String duration "UseDur"
        TimeUnit duration_unit "UseDurLblTime"
        String[] base_items FK "RefBaseItem/@IDRef"
    }
    UserValue:::value {
        String name "Name"
        String value "Value"
    }
    VatPart:::value {
        Amount total_net "TotalNetPart"
        Amount vat_amount "VATAmount"
        String vat_percent "@VATPcnt"
    }
    WageChange:::value {
        String reference_wage "LblRefWage"
        String price_reduction "RedPriceComp"
    }
    WageChangeGroup:::value {
        String[] parts_billofquantities FK "RefBoQ/@IDRef"
        String[] parts_lot FK "RefLotNo/@IDRef"
        String[] parts_lotgroup FK "RefLotGrNo/@IDRef"
        String[] parts_item FK "RefItem/@IDRef"
        String factor "WgChangeRate"
    }
    Weight:::value {
        String value "@total: TotalWeight | @metal: WeigthPartValue | Weight"
        String unit "@metal: WPU | UW"
    }
    Address ||--o{ Bank : banks
    AwardInfo ||--o{ CashDiscount : cash_discounts
    AwardInfo ||--o{ ChangeOrder : change_orders
    AwardInfo ||--o| Currency : currency
    AwardInfo ||--o| Maintenance : maintenance
    AwardInfo ||--o| MasterAgreement : master_agreement
    BillOfQuantities ||--o{ Attachment : attachments
    BillOfQuantities ||--o{ Breakdown : breakdown
    BillOfQuantities ||--o{ Catalogue : catalogues
    BillOfQuantities ||--o{ Category : content
    BillOfQuantities ||--o| ChangeOrderMark : change_order
    BillOfQuantities ||--o{ ComponentLabel : component_labels
    BillOfQuantities ||--o{ CostType : cost_types
    BillOfQuantities ||--o{ CpvCode : cpv_codes
    BillOfQuantities ||--o{ Item : content
    BillOfQuantities ||--o{ LotGroup : lot_groups
    BillOfQuantities ||--o{ MarkupItem : content
    BillOfQuantities ||--o{ MaterialItem : content
    BillOfQuantities ||--o{ PerformanceDescription : content
    BillOfQuantities ||--o| QuantityDeterminationInfo : quantity_determination
    BillOfQuantities ||--o{ Remark : content
    BillOfQuantities ||--o{ SustainabilityIndicatorInfo : sustainability_indicators
    BillOfQuantities ||--|| Totals : totals
    CashDiscount ||--o| PaymentDays : days
    CatalogueAssignment }o..o| Catalogue : catalogue_id
    Category ||--o| Alternative : alternative
    Category ||--o{ Category : content
    Category ||--o| ChangeOrderMark : change_order
    Category ||--o{ CpvCode : cpv_codes
    Category ||--o{ Item : content
    Category ||--o{ MarkupItem : content
    Category ||--o{ MaterialItem : content
    Category ||--o{ PerformanceDescription : content
    Category ||--o{ Remark : content
    Category ||--|| Totals : totals
    ChangeOrderMark }o..o| ChangeOrder : number
    ContractParty ||--o| Insurance : insurance
    CostApproach }o..o| CostType : cost_type
    CostDetermination ||--o{ BillOfQuantities : bills_of_quantities
    CostDetermination ||--o{ Breakdown : breakdown
    CostDetermination ||--o{ Catalogue : catalogues
    CostDetermination ||--o{ ConsortiumMember : consortium_members
    CostDetermination ||--o| CostBasis : basis
    CostDetermination ||--o{ CostElement : content
    CostDetermination ||--o{ CostSection : content
    CostDetermination ||--o| Currency : currency
    CostDetermination ||--|| Totals : totals
    CostElement ||--o{ CostElement : elements
    CostElement ||--o| Description : description
    CostElement ||--o| Price : price
    CostElement ||--o| PriceRange : price_range
    CostElement ||--o{ Property : properties
    CostElement ||--o{ ReferenceGroup : reference_groups
    CostReference }o..o| Category : id
    CostReference }o..o| CostElement : id
    CostReference }o..o| Item : id
    CostReference ||--o| Item : item
    CostSection ||--o{ CostElement : content
    CostSection ||--o{ CostSection : content
    CostSection ||--o{ Property : properties
    CostSection ||--|| Totals : totals
    Description ||--o| StlbBau : stlb_bau
    Document ||--o| AwardInfo : award
    Document ||--o| BillOfQuantities : bill_of_quantities
    Document ||--o| ContractParty : contractor
    Document ||--o| ContractParty : owner
    Document ||--o| CostDetermination : cost_determination
    Document ||--o| Creation : creation
    Document ||--o| IndividualOrder : individual_order
    Document ||--o| Invoice : invoice
    Document ||--o{ NamedAddress : requesters
    Document ||--o| Order : order
    Document ||--o| Project : project
    Document ||--o{ Site : sites
    Document ||--o| WageChange : wage_change
    Invoice ||--o{ AuditNote : audit_notes
    Invoice ||--o{ CashDiscount : cash_discounts
    Invoice ||--o| Currency : currency
    Invoice ||--o{ Invoice : previous_invoices
    Invoice ||--o{ InvoiceShare : shares
    Invoice ||--o{ InvoiceTotal : totals
    Invoice ||--o| NamedAddress : issuer
    Invoice ||--o| NamedAddress : recipient
    Invoice ||--o{ Payment : payments
    Item ||--o| Alternative : alternative
    Item ||--o{ AuditNote : audit_notes
    Item ||--o| ChangeOrderMark : change_order
    Item ||--o{ CostApproach : cost_approaches
    Item ||--o| Description : description
    Item ||--o| ItemFlags : flags
    Item ||--o| Price : price
    Item ||--o| PriceRange : price_range
    Item ||--o| PriceRange : wage_range
    Item ||--o| Product : product
    Item ||--o| QuantityDetermination : quantity_determination
    Item ||--o{ QuantitySplit : quantity_splits
    Item ||--o{ SubDescription : sub_descriptions
    Item ||--o{ SustainabilityIndicator : sustainability
    Item ||--o| TextSource : text_source
    Item ||--o| Usage : usage
    LotGroup }o..o{ Category : lots
    LotGroup ||--|| Totals : totals
    MarkedQuantity }o..o| Item : item
    MarkupItem ||--o| Alternative : alternative
    MarkupItem ||--o{ AuditNote : audit_notes
    MarkupItem ||--o| ChangeOrderMark : change_order
    MarkupItem ||--o| Description : description
    MarkupItem }o..o{ Item : items
    MarkupItem ||--o| ItemFlags : flags
    MarkupItem ||--o{ MarkedQuantity : marked_quantities
    MarkupItem ||--o| TextSource : text_source
    MaterialItem ||--o| Description : description
    Order ||--o{ Breakdown : customer_breakdown
    Order ||--o{ Breakdown : supplier_breakdown
    Order ||--o{ CashDiscount : cash_discounts
    Order ||--o{ Catalogue : catalogues
    Order ||--o| Currency : currency
    Order ||--o| DueDate : delivery
    Order ||--o| DueDate : quotation_due
    Order ||--o| Invoice : invoice
    Order ||--o| NamedAddress : customer
    Order ||--o| NamedAddress : delivery_place
    Order ||--o| NamedAddress : invoice_recipient
    Order ||--o| NamedAddress : planner
    Order ||--o| NamedAddress : supplier
    Order ||--o{ OrderItem : items
    Order ||--o{ PriceModification : price_modifications
    Order ||--o{ RawMaterialPrice : raw_material_prices
    Order ||--o| Weight : total_weight
    OrderItem ||--o| Description : description
    OrderItem ||--o| Dimensions : dimensions
    OrderItem ||--o| DueDate : delivery
    OrderItem }o..o| OrderItem : repeated_item
    OrderItem ||--o{ OrderItemReference : references
    OrderItem ||--o{ PriceModification : price_modifications
    OrderItem ||--o{ RawMaterialShare : raw_materials
    OrderItem ||--o{ UserValue : user_values
    OrderItem ||--o| Weight : weight
    PerformanceDescription }o..o| ChangeOrder : change_order_number
    PerformanceDescription ||--o{ Description : descriptions
    PriceModification }o..o| RawMaterialPrice : raw_material_price
    Product ||--|{ Article : articles
    Project ||--o{ Communication : communication
    Project ||--o| Currency : currency
    QuantityDetermination ||--o{ QuantityDeterminationLine : lines
    RawMaterialPrice ||--o| Currency : currency
    RawMaterialPrice ||--o{ RawMaterialShare : shares
    RawMaterialPrice ||--o| Weight : weight
    RawMaterialShare ||--o| Weight : weight
    ReferenceGroup }o..o{ ConsortiumMember : references
    ReferenceGroup ||--o{ CostReference : references
    ReferenceGroup ||--o{ ProjectItemReference : references
    Remark }o..o| ChangeOrder : change_order_number
    Remark ||--o| Description : description
    Site ||--o| NamedAddress : construction
    Site ||--o| NamedAddress : notification
    StlbBau ||--o{ StlbCharacteristic : characteristics
    SubDescription ||--o| Description : description
    SubDescription ||--o| Price : price
    SustainabilityIndicator ||--o{ LifeCycleStage : stages
    SustainabilityIndicator }o..o| SustainabilityIndicatorInfo : key
    Text ||--o{ Image : content
    Text ||--o{ Span : content
    Text ||--o{ Table : content
    Text ||--o{ TextComplement : content
    TextSource }o..o| Item : item
    TextSource }o..o| MarkupItem : item
    TextSource }o..o| PerformanceDescription : performance_description
    Totals ||--o{ VatPart : vat_parts
    Usage }o..o{ Item : base_items
    WageChange ||--|{ WageChangeGroup : groups
    WageChangeGroup }o..o{ BillOfQuantities : parts
    WageChangeGroup }o..o{ Category : parts
    WageChangeGroup }o..o{ Item : parts
    WageChangeGroup }o..o{ LotGroup : parts
```

## Value objects

| Type | Held by | Meaning |
|---|---|---|
| `AdditionalText` | `Article`, `ContractParty`, `CostBasis`, `CostDetermination`, `Document`, `Invoice`, `NamedAddress`, `Order`, `Product`, `Project` | An additional text. |
| `Address` | `ConsortiumMember`, `ContractParty`, `MasterAgreement`, `NamedAddress`, `OrderItem`, `Product`, `QuantityDeterminationInfo` | A postal address with contact data. |
| `Alternative` | `Category`, `Item`, `MarkupItem` | Position of a category or item in a group of a base and its alternatives. |
| `Article` | `Product` | An article of a product. |
| `Attachment` | `BillOfQuantities` | A file that belongs to a quantity takeoff, e.g. a photo or a drawing. |
| `AuditNote` | `Invoice`, `Item`, `MarkupItem` | The result of an audit (Prüfvermerk) of an invoice or one of its items. |
| `AwardInfo` | `Document` | Information about the award. |
| `Bank` | `Address` | A bank account. |
| `Breakdown` | `BillOfQuantities`, `CostDetermination`, `Order` | One level of the ordinal number (Ordnungszahl), or of the number of a cost element. |
| `CashDiscount` | `AwardInfo`, `Invoice`, `Order` | A cash discount (Skonto). |
| `CatalogueAssignment` | `Address`, `AwardInfo`, `BillOfQuantities`, `Category`, `CostDetermination`, `CostElement`, `CostSection`, `Description`, `Item`, `LotGroup`, `MarkupItem`, `MaterialItem`, `Order`, `OrderItem`, `OrderItemReference`, `PerformanceDescription`, `Project`, `ProjectItemReference`, `QuantityDeterminationInfo`, `QuantityDeterminationLine`, `QuantitySplit`, `Remark`, `SubDescription`, `TextComplement` | Assignment to an entry of a catalogue. |
| `ChangeOrderMark` | `BillOfQuantities`, `Category`, `Item`, `MarkupItem` | The change order (Nachtrag) a part of a bill belongs to. |
| `Communication` | `Project` | A question of one party and the answer of the other. |
| `ComponentLabel` | `BillOfQuantities` | Name and kind of a unit price component. |
| `ContractParty` | `Document` | A party of the contract: the client (Auftraggeber), or the bidder or contractor (Bieter, Auftragnehmer). |
| `CostApproach` | `Item` | A cost approach (Kostenansatz): the costs of one cost type per unit of the item. |
| `CostBasis` | `CostDetermination` | The information that a cost determination is based on. |
| `CostReference` | `ReferenceGroup` | A reference of a cost element to a part of the same file. |
| `CpvCode` | `BillOfQuantities`, `Category` | A code of the Common Procurement Vocabulary. |
| `Creation` | `Document` | When and with which software a document was created. |
| `Currency` | `AwardInfo`, `CostDetermination`, `Invoice`, `Order`, `Project`, `RawMaterialPrice` | A currency. |
| `Dimensions` | `OrderItem` | The dimensions of an article. |
| `DueDate` | `Order`, `OrderItem` | A date by which something is due, given as a day or a calendar week. |
| `Image` | `Text` | An embedded image. |
| `IndividualOrder` | `Document` | Information about an individual order of a master agreement (Einzelauftrag). |
| `Insurance` | `ContractParty` | Membership in the employers' liability insurance association. |
| `Invoice` | `Document`, `Invoice`, `Order` | An invoice (Rechnung) for construction work, or of a supplier in an `Order`. |
| `InvoiceShare` | `Invoice` | An amount that leads to the total of an invoice (Rechnungsanteil), such as the price of the work, a retention or a subtotal. |
| `InvoiceTotal` | `Invoice` | The sum of the items with one VAT rate, as stated by the supplier. |
| `ItemFlags` | `Item`, `MarkupItem` | Flags that say what kind of item it is. |
| `LifeCycleStage` | `SustainabilityIndicator` | The value of an indicator in one stage of the life cycle. |
| `Maintenance` | `AwardInfo` | Information about a maintenance award. |
| `MarkedQuantity` | `MarkupItem` | The quantity of an item that a markup applies to. |
| `MasterAgreement` | `AwardInfo` | A master agreement (Rahmenvertrag). |
| `NamedAddress` | `Document`, `Invoice`, `Order`, `Site` | A place or party with its address, e.g. a construction site (Ausführungsort), a party for whom the work is done (Bedarfsträger) or a supplier. |
| `Order` | `Document` | A transaction between a trade business and a wholesaler: a price inquiry, a quotation, a purchase order or its confirmation. |
| `OrderItemReference` | `OrderItem` | The ordinal numbers of an article in the bills of quantities of customer and supplier. |
| `Payment` | `Invoice` | A payment that was made (geleistete Zahlung). |
| `PaymentDays` | `CashDiscount` | A period of payment in days. |
| `Price` | `CostElement`, `Item`, `SubDescription` | The unit price of an item, a sub-description or a cost element. |
| `PriceModification` | `Order`, `OrderItem` | A discount (Nachlass) or surcharge (Zuschlag) on an item or a whole order. |
| `PriceRange` | `CostElement`, `Item` | The range of the unit price or of its wage part in a catalogue. |
| `Product` | `Item` | An offered product. |
| `ProjectItemReference` | `ReferenceGroup` | A reference to an item of a bill of quantities in another file. |
| `Property` | `CostElement`, `CostSection` | A property of a section or an element, e.g. an area. |
| `QuantityDetermination` | `Item` | The quantity determination of an item. |
| `QuantityDeterminationInfo` | `BillOfQuantities` | Information about the quantity determination (Mengenermittlung). |
| `QuantityDeterminationLine` | `QuantityDetermination` | A line of a quantity determination. |
| `QuantitySplit` | `Item` | A part of the quantity of an item. |
| `RawMaterialShare` | `OrderItem`, `RawMaterialPrice` | The weight of a raw material in a quantity of an article (Rohstoffanteil), e.g. 144 kg of copper in 1000 m of cable. |
| `ReferenceGroup` | `CostElement` | References that belong together. |
| `Site` | `Document` | A construction site and the place to notify about it. |
| `Span` | `Text` | A piece of text with one style. |
| `StlbBau` | `Description` | Key of a text of the standard text library STLB-Bau. |
| `StlbCharacteristic` | `StlbBau` | A characteristic of an STLB-Bau text and its chosen value. |
| `SustainabilityIndicator` | `Item` | A sustainability indicator of an item. |
| `Table` | `Text` | A table. |
| `Text` | `AdditionalText`, `Article`, `Category`, `ChangeOrder`, `CostElement`, `CostSection`, `CostType`, `Description`, `IndividualOrder`, `Item`, `MasterAgreement`, `OrderItem`, `Project`, `Property`, `Table`, `Text`, `TextComplement` | A text or a part of it: a paragraph, division, list, list item, table row or table cell. |
| `TextSource` | `Item`, `MarkupItem` | The item or performance description that the text of an item refers to. |
| `Totals` | `BillOfQuantities`, `Category`, `CostDetermination`, `CostSection`, `LotGroup` | The totals of a bill, a category, a lot group or a cost determination, and the agreed discounts. |
| `Usage` | `Item` | Use of provided plant (Vorhalteleistung). |
| `UserValue` | `OrderItem` | A value for which GAEB has no field. |
| `VatPart` | `Totals` | Net total and VAT of one VAT rate. |
| `WageChange` | `Document` | A change of the wages (Lohnänderung) and the prices it applies to. |
| `WageChangeGroup` | `WageChange` | Parts of a bill and the factor of the wage change for them. |
| `Weight` | `Order`, `OrderItem`, `RawMaterialPrice`, `RawMaterialShare` | A weight. |

## Choices

A choice contains one of several types.

| Type | Meaning | Variants |
|---|---|---|
| `ComplementValue` | The value of a text complement as a number; empty if not completed yet. | `Decimal`, `Integer` |
| `Content` | The content of a bill or category: either categories or items. | `Categories`, `Items` |
| `CostEntry` | An entry of a cost determination or of one of its sections. | `Section`, `Element`, `Dimension`, `Category` |
| `Entry` | An entry of the content of a bill or category. | `Category`, `Item`, `MarkupItem`, `MasterAgreementItems`, `Remark`, `PerformanceDescription` |
| `MasterAgreementItem` | An item for a master agreement (Rahmenvertrag). `MasterAgreementItems` holds a list of them. | `Hourly`, `Material`, `ClientMarkup`, `ContractorMarkup` |
| `PriceChange` | How a price changes. | `DiscountPercent`, `DiscountAmount`, `MarkupPercent`, `MarkupAmount`, `Factor` |
| `Reference` | What a reference of a cost element refers to. | `Item`, `ItemCategory`, `Element`, `Category`, `Dimension`, `ConsortiumMember`, `ProjectItem` |
| `TextNode` | A part of a text. | `Text`, `Paragraph`, `Division`, `Span`, `List`, `OrderedList`, `ListItem`, `Table`, `HeaderCell`, `Cell`, `LineBreak`, `PageBreak`, `Image`, `Complement`, `Attachment` |
| `WageChangePart` | A part of a bill a wage change applies to. | `BillOfQuantities`, `Lot`, `LotGroup`, `Item` |

## Value lists

A value list contains one of several fixed texts.

| Type | Meaning | Variants |
|---|---|---|
| `Acceptance` | Which of a base and its alternatives is awarded (Beauftragt). | `AlternativeAccepted`, `BaseRejected` |
| `Align` | Horizontal alignment. | `Left`, `Center`, `Right`, `Justify` |
| `AlternativeBidStatus` | Status of a part of an alternative bid (Nebenangebot). | `Identical`, `Modified`, `New`, `NotApplicable` |
| `AssignmentKind` | How the entries of a catalogue are assigned. | `Unique`, `Multi`, `Percentaged`, `Absolute`, `PercentagedOrAbsolute` |
| `AuditStatus` | Whether an invoice or an item is approved. | `Approved`, `PartiallyApproved`, `NotApproved` |
| `BreakdownKind` | Kind of a level of a number. | `Lot`, `Level`, `Item`, `Index` |
| `CallOff` | Whether goods can be called off (Abrufauftrag), or how an order does it. | `Allowed`, `CallOrder`, `FromCallOrder`, `FromQuotation`, `CreateFromQuotation` |
| `CatalogueKind` | Kind of a catalogue. | `CostGroupDin276_1981`, `CostGroupDin276_1993`, `CostGroupDin276_2006`, `CostGroupDin276_2008`, `CostGroupDin276_2018`, `Locality`, `WorkCategory`, `CostUnit`, `Bim`, `Miscellaneous` |
| `ChangeOrderPhase` | Exchange phase of a change order. | `Request`, `Bid`, `Agreement` |
| `ChangeOrderStatus` | Status of a change order. | `Filed`, `Offered`, `FormallyAcknowledged`, `Recognised`, `ObjectionToRejection`, `Approved`, `Rejected`, `Withdrawn` |
| `ComponentKind` | What a unit price component holds. | `Wages`, `Materials`, `Plant`, `Miscellaneous`, `Unknown` |
| `CostDeterminationKind` | Kind of a cost determination. | `Estimate`, `Estimation`, `Determination`, `Planning`, `OtherKind` |
| `CostMethod` | Method of a cost determination. | `Areas`, `Comparison`, `Elements`, `OtherMethod` |
| `CountryKind` | Kind of a country. | `EuropeanEconomicArea`, `OtherState` |
| `DayKind` | Which days count. | `WorkingDays`, `WeekDays`, `CalendarDays` |
| `DeliveryKind` | Kind of a delivery. | `Fixed`, `Delivery`, `Collection`, `DropShipment` |
| `DeliveryStatus` | Whether and how an item is delivered. | `NotDelivered`, `Addition`, `Change`, `Alternative`, `PartlyRestFollows`, `PartlyRestCancelled` |
| `FileFormat` | Format of a file: an image in a text, or an attachment. | `Jpeg`, `Gif`, `Png`, `Bmp`, `Pdf` |
| `Frame` | Sides of a table frame. | `Box`, `HorizontalSides`, `Void`, `VerticalSides` |
| `HoldOutKind` | Kind of the provision of plant. | `Base`, `Extension`, `Rent`, `Dismantling` |
| `InquiryKind` | Why a customer inquires about prices. | `Project`, `ImmediateNeeds`, `Exhibition` |
| `InvoiceKind` | Kind of an invoice. | `Interim`, `Final`, `PartialFinal`, `AdvancePayment`, `Single`, `Draft`, `Audited` |
| `InvoiceShareKind` | Kind of an amount in an invoice. | `BasicAmount`, `PerformanceRetention`, `DefectsRetention`, `Security`, `ContractPenalty`, `ConstructionSign`, `Electricity`, `Water`, `Cleaning`, `BuildersRiskInsurance`, `ConstructionWithholdingTax`, `OtherDeduction`, `PaymentsReceived`, `PreviousInvoices`, `Outstanding`, `Subtotal`, `SmallOrderSurcharge`, `PercentageAdjustment`, `Discount`, `Vat` |
| `MaintenanceKind` | Kind of maintenance. | `Maintenance`, `Repair`, `Modernisation`, `Warranty`, `Cancellation` |
| `MaintenanceProcess` | How a maintenance order is processed. | `StandardContract`, `InsuranceClaim`, `FlatInspection`, `InvoiceToTenant`, `ThirdPartyBill` |
| `MarkupKind` | Which items a markup applies to. | `AllInCategory`, `Marked`, `Listed` |
| `Metal` | A metal in an article. | `Aluminium`, `Lead`, `Chromium`, `Gold`, `Cadmium`, `Copper`, `Magnesium`, `Nickel`, `Platinum`, `Silver`, `Tungsten`, `Zinc`, `Tin`, `Brass` |
| `OrderItemKind` | Whether an item of an order is an alternative or provisional. | `Normal`, `Alternative`, `Provisional` |
| `OrderItemRole` | The role of an item of an order. | `Set`, `PartOfSet`, `Article`, `LumpSum` |
| `OrderLaw` | Who orders maintenance for whom. | `OwnerForOwner`, `OwnerForThirdParty`, `ThirdPartyForThirdParty` |
| `PartyRole` | The role of a party in an award. | `Owner`, `Bidder`, `Contractor` |
| `Phase` | Exchange phase. | `QuantityDetermination`, `CostCatalogue1`, `CostCatalogue2`, `CostDetermination1`, `CostDetermination2`, `Calculation`, `Catalogue`, `TenderSpecification`, `CostEstimate`, `RequestForBids`, `Bid`, `AlternativeBid`, `ContractAward`, `TimeContractRequest`, `TimeContractBid`, `TimeContractAward`, `TimeContractOrder`, `OrderConfirmation`, `Invoice`, `InvoiceSupplement`, `PriceInquiry`, `PriceQuotation`, `PurchaseOrder`, `PurchaseOrderConfirmation` |
| `Preference` | Why a bidder is preferred. | `WorkshopForDisabled`, `WorkshopForBlind`, `DisplacedPerson`, `Refugee`, `Persecutee`, `OtherReason` |
| `PriceInfo` | How the price of a maintenance item is meant. | `Approximately`, `LumpSum`, `Scope`, `UpTo` |
| `PriceSource` | How the net price of an article was found (Preiskennzeichen). | `ListPrice`, `HiddenDiscounts`, `NetPriceOnly` |
| `Procedure` | Kind of the award procedure (Vergabeart). | `OpenProcedure`, `ClosedProcedure`, `NegotiatedProcedure`, `NegotiatedProcedureOpen`, `CompetitiveDialogue`, `InnovationPartnership`, `OpenCall`, `SelectiveCall`, `SelectiveCallAfterCompetition`, `NegotiatedContract`, `InternationalNato` |
| `PropertySource` | Where the value of a property comes from. | `Manual`, `Cad` |
| `Provisional` | Kind of a provisional item. | `WithTotal`, `WithoutTotal` |
| `QuantityKind` | Kind of a catalogue quantity. | `Absolute`, `Percent` |
| `QuantityMethod` | Method of the quantity determination. | `Reb23003_1979`, `Reb23003_2009` |
| `ReferenceKind` | Kind of a reference. | `Base`, `Alternative`, `Optional` |
| `Sector` | Sector of a bidder. | `Industry`, `Crafts`, `Dealer`, `Utility`, `OtherSector` |
| `Settlement` | Which work the invoices of a series contain. | `Accumulated`, `Periodic` |
| `SpecialAward` | Special kind of an award. | `Maintenance`, `MasterAgreement`, `MaintenanceMasterAgreement` |
| `StandardLibrary` | Library of a standard text. | `StLB`, `StLK`, `StlbBauZ` |
| `Subcontracting` | Whether work is done by the bidder or by subcontractors. | `InHouse`, `LackOfCapacity`, `DespiteCapacity` |
| `TextCompleteness` | Which texts a bill of quantities contains. | `All`, `Outline`, `Detail` |
| `TextReference` | How an item uses another item's text. | `Reference`, `Repetition` |
| `TimeUnit` | A time unit. | `Minute`, `Hour`, `Day`, `Week`, `Month` |
| `Urgency` | Urgency of a maintenance order. | `Immediately`, `Rush`, `AsArranged` |
| `Version` | Version and edition of the GAEB DA XML standard. | `V3_1_2007`, `V3_1_2009`, `V3_2`, `V3_3_2021`, `V3_3_2023`, `V3_4` |
| `VerticalAlign` | Vertical alignment of a row or cell. | `Bottom`, `Middle`, `Top` |
| `WarrantyUnit` | Unit of the duration of a warranty. | `Months`, `Years` |
| `YesNo` | Yes or no. | `Yes`, `No` |
