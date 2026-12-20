//! An item with its texts and text complements.

use bimrails_gaeb_derive::Gaeb;

use super::{CatalogueAssignment, FormattedText, MultilineText, Yes, YesNo};

/// An item (Position).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Item {
    /// Identifier within the file.
    #[gaeb(attr = "ID", required, format = "id")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(attr = "RNoPart", required, format = "rno_part")]
    pub number: Option<String>,
    /// Quantity.
    #[gaeb(path = "Qty", digits = "11,3")]
    pub quantity: Option<String>,
    /// Unit, e.g. `m2`.
    #[gaeb(
        path = "QU",
        required = "3.2.. 83 85",
        forbidden = "3.2.. 84",
        max_len = "4"
    )]
    pub unit: Option<String>,
    /// Texts.
    #[gaeb(path = "Description")]
    pub description: Option<Description>,
}

/// The texts of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Description {
    /// Identifier.
    #[gaeb(attr = "ID", since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Short and long text, or short text only.
    #[gaeb(one_of, required = "3.1 | 83 84 85 86 87")]
    pub text: Option<DescriptionText>,
}

/// Short and long text, or short text only.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(one_of)]
pub enum DescriptionText {
    /// Short and long text.
    #[gaeb(path = "CompleteText")]
    Complete(CompleteText),
    /// Short text only.
    #[gaeb(path = "OutlineText", forbidden = "84")]
    Outline(OutlineText),
}

/// Short and long text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CompleteText {
    /// Text of the standard text library A.
    #[gaeb(path = "ComplTSA", forbidden = "84")]
    pub standard_text_a: Option<YesNo>,
    /// Text of the standard text library B.
    #[gaeb(path = "ComplTSB", forbidden = "84")]
    pub standard_text_b: Option<YesNo>,
    /// Long text.
    #[gaeb(path = "DetailTxt", required)]
    pub detail: Option<DetailText>,
    /// Short text.
    #[gaeb(path = "OutlineText", forbidden = "84")]
    pub outline: Option<OutlineText>,
}

/// Short text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OutlineText {
    /// Text of the standard text library A.
    #[gaeb(path = "OutlTSA")]
    pub standard_text_a: Option<YesNo>,
    /// The short text.
    #[gaeb(path = "OutlTxt", required)]
    pub text: Option<OutlineBody>,
}

/// Content of a short text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct OutlineBody {
    /// Style sheet.
    #[gaeb(path = "Style", since = "3.2")]
    pub style_sheet: Option<StyleSheet>,
    /// Lines and text complements, in order.
    #[gaeb(children)]
    pub content: Vec<OutlineContent>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
}

/// Part of a short text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum OutlineContent {
    /// Text.
    #[gaeb(name = "TextOutlTxt")]
    Text(MultilineText),
    /// Text complement.
    #[gaeb(name = "TextComplement")]
    Complement(TextComplement),
}

/// Long text of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct DetailText {
    /// Style sheet.
    #[gaeb(path = "Style", since = "3.2", forbidden = "3.2 84")]
    pub style_sheet: Option<StyleSheet>,
    /// Texts, text complements and attachments, in order.
    #[gaeb(children)]
    pub content: Vec<DetailContent>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
}

/// Part of a long text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum DetailContent {
    /// Formatted text.
    #[gaeb(name = "Text", forbidden = "..3.2 84")]
    Text(FormattedText<TextComplement>),
    /// Text complement.
    #[gaeb(name = "TextComplement")]
    Complement(TextComplement),
    /// Name of an attached file.
    #[gaeb(name = "attachment", forbidden = "84")]
    Attachment(String),
}

/// A style sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StyleSheet {
    /// The style sheet.
    #[gaeb(text = "raw")]
    pub content: String,
    /// Its type.
    #[gaeb(attr = "type")]
    pub kind: Option<StyleSheetKind>,
}

/// Type of a style sheet.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum StyleSheetKind {
    /// CSS.
    #[gaeb(value = "text/css")]
    Css,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A part of a text to be completed by the client or the bidder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(name = "TextComplement")]
pub struct TextComplement {
    /// Text before the complement.
    #[gaeb(path = "ComplCaption", required = "3.1 !84", forbidden = "84")]
    pub caption: Option<MultilineText>,
    /// The complement as a number.
    #[gaeb(one_of)]
    pub value: Option<ComplementValue>,
    /// The complement.
    #[gaeb(path = "ComplBody", required)]
    pub body: Option<MultilineText>,
    /// Text after the complement.
    #[gaeb(path = "ComplTail", required = "3.1 !84", forbidden = "84")]
    pub tail: Option<MultilineText>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Identifier.
    #[gaeb(attr = "ID", since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Number of the mark in the text.
    #[gaeb(attr = "MarkLbl", required, format = "integer")]
    pub mark: Option<String>,
    /// Who completes it.
    #[gaeb(attr = "Kind", required)]
    pub kind: Option<ComplementKind>,
    /// Not completed.
    #[gaeb(attr = "Empty")]
    pub empty: Option<Yes>,
    /// Identifier of the STLB-Bau characteristic.
    #[gaeb(attr = "ArtChrIdent", format = "integer")]
    pub characteristic: Option<String>,
}

/// The value of a text complement as a number.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(one_of)]
pub enum ComplementValue {
    /// A decimal number.
    #[gaeb(path = "ComplBodyDec")]
    Decimal(DecimalValue),
    /// An integer.
    #[gaeb(path = "ComplBodyInt")]
    Integer(IntegerValue),
}

/// A decimal number in the attribute `Value`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct DecimalValue {
    /// The number.
    #[gaeb(attr = "Value", format = "decimal")]
    pub value: Option<String>,
}

/// An integer in the attribute `Value`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct IntegerValue {
    /// The number.
    #[gaeb(attr = "Value", format = "integer")]
    pub value: Option<String>,
}

/// Who completes a text complement.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ComplementKind {
    /// The bidder.
    #[gaeb(value = "Bidder")]
    Bidder,
    /// The client.
    #[gaeb(value = "Owner")]
    Owner,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
