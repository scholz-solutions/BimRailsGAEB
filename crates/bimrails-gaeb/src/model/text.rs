//! Texts: the small HTML subset of GAEB, and the texts of items with their
//! text complements.
//!
//! One [`Text`] serves all places. What it may contain depends on the place,
//! given by the role of the field:
//!
//! | Role | Text | allows |
//! |---|---|---|
//! | none | multiline text (`tgMLText`) | paragraphs, divisions, line breaks |
//! | `formatted` | formatted text (`tgFText`) | also lists, tables, images, page breaks |
//! | `detail` | long text of an item (`tgFTextTC`) | also text complements |
//!
//! In phase 84 a `detail` text keeps no text of its own, only its structure,
//! its attributes and the text complements.

use bimrails_gaeb_derive::Gaeb;

use super::{CatalogueAssignment, YesNo};

/// A multiline or formatted text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Text {
    /// Paragraphs, lists, tables and so on, in order.
    #[gaeb(children)]
    pub content: Vec<TextNode>,
    /// CSS style.
    #[gaeb(path = "@style", since = "3.2")]
    pub style: Option<String>,
    /// Width of the text.
    #[gaeb(path = "@textWidth")]
    pub text_width: Option<String>,
}

/// Part of a text; the rules say which part may contain which.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum TextNode {
    /// Paragraph.
    #[gaeb(path = "p", only = "!<p> !<div> !<ul> !<ol>")]
    Paragraph(TextBlock),
    /// Division.
    #[gaeb(path = "div", only = "!<p> !<div> !<ul> !<ol>")]
    Division(TextBlock),
    /// Text.
    #[gaeb(path = "span", only = "!<ul> !<ol>", forbidden = "84 @detail")]
    Span(Span),
    /// Unordered list; in 3.1 lists are nested directly, since 3.2 in
    /// list items.
    #[gaeb(
        path = "ul",
        only = "@formatted @detail !<p> !<div> !<li> !<td> !<th> !<ul> !<ol> | 3.2.. <li> <td> <th> | 3.1 <ul> <ol>"
    )]
    List(TextBlock),
    /// Ordered list.
    #[gaeb(
        path = "ol",
        only = "@formatted @detail !<p> !<div> !<li> !<td> !<th> !<ul> !<ol> | 3.2.. <li> <td> <th> | 3.1 <ul> <ol>"
    )]
    OrderedList(TextBlock),
    /// Entry of a list.
    #[gaeb(path = "li", only = "<ul> <ol>")]
    ListItem(TextBlock),
    /// Table.
    #[gaeb(
        path = "table",
        only = "@formatted @detail !<p> !<div> !<li> !<ul> !<ol>"
    )]
    Table(Table),
    /// Line break.
    #[gaeb(path = "br", only = "!<ul> !<ol>", forbidden = "84 @detail")]
    LineBreak,
    /// Page break.
    #[gaeb(
        path = "page",
        only = "@formatted @detail !<p> !<div> !<li> !<td> !<th> !<ul> !<ol>",
        forbidden = "84 @detail"
    )]
    PageBreak,
    /// Image.
    #[gaeb(
        path = "<p>: image | Image",
        only = "@formatted @detail !<div> !<li> !<td> !<th> !<ul> !<ol>",
        forbidden = "84 @detail"
    )]
    Image(Image),
    /// Text complement.
    #[gaeb(path = "TextComplement", only = "3.2.. @detail !<ul> !<ol>")]
    Complement(TextComplement),
}

/// A paragraph, division, list or list item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TextBlock {
    /// Content, in order.
    #[gaeb(children, min = "3.2.. <ul> <ol>: 1")]
    pub content: Vec<TextNode>,
    /// CSS class.
    #[gaeb(path = "@class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(path = "@style")]
    pub style: Option<String>,
    /// First number of an ordered list.
    #[gaeb(path = "@start", only = "3.2.. <ol>")]
    pub start: Option<String>,
}

/// A piece of text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Span {
    /// The text, white space kept.
    #[gaeb(path = ".", raw)]
    pub text: String,
    /// CSS class.
    #[gaeb(path = "@class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(path = "@style")]
    pub style: Option<String>,
}

/// A table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Table {
    /// Rows.
    #[gaeb(
        path = "tr",
        role = "@formatted: formatted | @detail: detail",
        min = "1"
    )]
    pub rows: Vec<TableRow>,
    /// CSS class.
    #[gaeb(path = "@class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(path = "@style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(path = "@align", values = "left center right")]
    pub align: Option<Align>,
    /// Border width.
    #[gaeb(path = "@border", format = "integer")]
    pub border: Option<String>,
    /// Cell padding.
    #[gaeb(path = "@cellpadding")]
    pub cell_padding: Option<String>,
    /// Which sides of the frame are drawn.
    #[gaeb(path = "@frame")]
    pub frame: Option<Frame>,
    /// Height.
    #[gaeb(path = "@height")]
    pub height: Option<String>,
    /// Width.
    #[gaeb(path = "@width")]
    pub width: Option<String>,
    /// Organization of the table; `TAB` is based on tabulators.
    #[gaeb(path = "@org", values = "TAB")]
    pub organization: Option<String>,
}

/// A table row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TableRow {
    /// Cells, in order.
    #[gaeb(children)]
    pub cells: Vec<TableCell>,
    /// CSS class.
    #[gaeb(path = "@class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(path = "@style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(path = "@align")]
    pub align: Option<Align>,
    /// Vertical alignment.
    #[gaeb(path = "@valign")]
    pub vertical_align: Option<VerticalAlign>,
}

/// A header or data cell of a table row.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TableCell {
    /// Header cell; without text complements.
    #[gaeb(path = "th", role = "formatted", forbidden = "84 @detail")]
    Header(Cell),
    /// Data cell.
    #[gaeb(path = "td")]
    Data(Cell),
}

/// Content of a table cell.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Cell {
    /// Content, in order.
    #[gaeb(children)]
    pub content: Vec<TextNode>,
    /// CSS class.
    #[gaeb(path = "@class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(path = "@style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(path = "@align")]
    pub align: Option<Align>,
    /// Number of columns spanned.
    #[gaeb(path = "@colspan", only = "<td>", format = "integer")]
    pub column_span: Option<String>,
    /// Number of rows spanned.
    #[gaeb(path = "@rowspan", only = "<td>", format = "integer")]
    pub row_span: Option<String>,
    /// Vertical alignment.
    #[gaeb(path = "@valign")]
    pub vertical_align: Option<VerticalAlign>,
}

/// An embedded image.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Image {
    /// The encoded image data, white space kept.
    #[gaeb(path = ".", raw)]
    pub data: String,
    /// Horizontal alignment.
    #[gaeb(path = "@align")]
    pub align: Option<Align>,
    /// Border width.
    #[gaeb(path = "@border", format = "integer")]
    pub border: Option<String>,
    /// Horizontal space.
    #[gaeb(path = "@hspace")]
    pub horizontal_space: Option<String>,
    /// Vertical space.
    #[gaeb(path = "@vspace")]
    pub vertical_space: Option<String>,
    /// Width.
    #[gaeb(path = "@width")]
    pub width: Option<String>,
    /// Media type.
    #[gaeb(path = "@Type", required)]
    pub kind: Option<ImageType>,
    /// File name.
    #[gaeb(path = "@Name")]
    pub name: Option<String>,
    /// Encoding of the data.
    #[gaeb(path = "@Encoding", values = "base64")]
    pub encoding: Option<String>,
}

/// Horizontal alignment; not every place knows all of them.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Align {
    /// Left.
    #[gaeb(value = "left")]
    Left,
    /// Centered.
    #[gaeb(value = "center")]
    Center,
    /// Right.
    #[gaeb(value = "right")]
    Right,
    /// Justified.
    #[gaeb(value = "justify")]
    Justify,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Vertical alignment of a row or cell.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum VerticalAlign {
    /// Bottom.
    #[gaeb(value = "bottom")]
    Bottom,
    /// Middle.
    #[gaeb(value = "middle")]
    Middle,
    /// Top.
    #[gaeb(value = "top")]
    Top,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Sides of a table frame.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Frame {
    /// All sides.
    #[gaeb(value = "box")]
    Box,
    /// Top and bottom.
    #[gaeb(value = "hsides")]
    HorizontalSides,
    /// None.
    #[gaeb(value = "void")]
    Void,
    /// Left and right.
    #[gaeb(value = "vsides")]
    VerticalSides,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Media type of an image.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ImageType {
    /// JPEG.
    #[gaeb(value = "image/jpeg")]
    Jpeg,
    /// GIF.
    #[gaeb(value = "image/gif")]
    Gif,
    /// PNG.
    #[gaeb(value = "image/png")]
    Png,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// An additional text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct AdditionalText {
    /// Short text.
    #[gaeb(path = "OutlineAddText")]
    pub outline: Option<Text>,
    /// Long text.
    #[gaeb(path = "DetailAddText", role = "formatted", required)]
    pub detail: Option<Text>,
}

/// The short and long text of an item, markup item, remark, performance
/// description or sub-description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Description {
    /// Identifier; kept from phase 83 to 84.
    #[gaeb(path = "@ID", key, since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Key of the standard text library STLB-Bau.
    #[gaeb(path = "STLBBau", forbidden = "84", excludes = "standard_number")]
    pub stlb_bau: Option<StlbBau>,
    /// Number of the standard text (Standardleistungsnummer).
    #[gaeb(path = "StLNo", forbidden = "84", format = "numeric", max_len = "17")]
    pub standard_number: Option<String>,
    /// The library of the standard text.
    #[gaeb(path = "StLNo/@Type", requires = "standard_number")]
    pub standard_library: Option<StandardLibrary>,
    /// Number in the catalogue the text comes from.
    #[gaeb(path = "WICNo", forbidden = "84", max_len = "40")]
    pub catalogue_number: Option<String>,
    /// The long text is of the standard text library A.
    #[gaeb(path = "CompleteText/ComplTSA", forbidden = "84", requires = "detail")]
    pub standard_text_a: Option<YesNo>,
    /// The long text is of the standard text library B.
    #[gaeb(path = "CompleteText/ComplTSB", forbidden = "84", requires = "detail")]
    pub standard_text_b: Option<YesNo>,
    /// Long text.
    #[gaeb(
        path = "CompleteText/DetailTxt",
        required = "84",
        either = "3.1 | 83 85 86 87: outline"
    )]
    pub detail: Option<ItemText>,
    /// The short text is of the standard text library A.
    #[gaeb(
        path = "+CompleteText: CompleteText/OutlineText/OutlTSA | OutlineText/OutlTSA",
        forbidden = "84",
        requires = "outline"
    )]
    pub outline_standard_text_a: Option<YesNo>,
    /// Short text.
    #[gaeb(
        path = "+CompleteText: CompleteText/OutlineText/OutlTxt | OutlineText/OutlTxt",
        forbidden = "84"
    )]
    pub outline: Option<ItemText>,
    /// Comment for the submission.
    #[gaeb(
        path = "SubmissionComment",
        since = "3.2",
        forbidden = "83 84 85 86 87"
    )]
    pub submission_comment: Option<Text>,
    /// Assignments to catalogues, only of performance descriptions.
    #[gaeb(path = "CtlgAssign", only = "3.3.. @performance", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// The short or the long text of a description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct ItemText {
    /// Style sheet.
    #[gaeb(path = "Style", raw, since = "3.2", forbidden = "3.2 84")]
    pub style_sheet: Option<String>,
    /// Type of the style sheet.
    #[gaeb(path = "Style/@type", values = "text/css", requires = "style_sheet")]
    pub style_sheet_type: Option<String>,
    /// Texts, text complements and attachments, in order.
    #[gaeb(children)]
    pub content: Vec<TextPart>,
    /// CSS style.
    #[gaeb(path = "@style", since = "3.2")]
    pub style: Option<String>,
}

/// Part of a short or long text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[allow(
    clippy::large_enum_variant,
    reason = "variants mirror the XML elements"
)]
pub enum TextPart {
    /// Formatted text; in a short text only multiline text.
    #[gaeb(
        path = "<OutlTxt>: TextOutlTxt | Text",
        role = "<DetailTxt>: detail",
        forbidden = "..3.2 84"
    )]
    Text(Text),
    /// Text complement.
    #[gaeb(path = "TextComplement")]
    Complement(TextComplement),
    /// Name of an attached file, only in long texts.
    #[gaeb(path = "attachment", only = "<DetailTxt>", forbidden = "84")]
    Attachment(String),
}

/// A part of a text to be completed by the client or the bidder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TextComplement {
    /// Text before the complement.
    #[gaeb(path = "ComplCaption", required = "3.1 !84", forbidden = "84")]
    pub caption: Option<Text>,
    /// The complement as a number.
    #[gaeb(children)]
    pub value: Option<ComplementValue>,
    /// The complement.
    #[gaeb(path = "ComplBody", required)]
    pub body: Option<Text>,
    /// Text after the complement.
    #[gaeb(path = "ComplTail", required = "3.1 !84", forbidden = "84")]
    pub tail: Option<Text>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Identifier; kept from phase 83 to 84.
    #[gaeb(path = "@ID", key, since = "3.2", max_len = "3.2: 36")]
    pub id: Option<String>,
    /// Number of the mark in the text.
    #[gaeb(path = "@MarkLbl", key, required, format = "integer")]
    pub mark: Option<String>,
    /// Who completes it.
    #[gaeb(path = "@Kind", required)]
    pub kind: Option<ComplementKind>,
    /// Not completed.
    #[gaeb(path = "@Empty", values = "Yes")]
    pub empty: Option<YesNo>,
    /// Identifier of the STLB-Bau characteristic.
    #[gaeb(path = "@ArtChrIdent", format = "integer")]
    pub characteristic: Option<String>,
}

/// The value of a text complement as a number.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ComplementValue {
    /// A decimal number.
    #[gaeb(path = "ComplBodyDec")]
    Decimal(Number),
    /// An integer.
    #[gaeb(path = "ComplBodyInt")]
    Integer(Number),
}

/// A number in the attribute `Value`; empty if not completed yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Number {
    /// The number.
    #[gaeb(path = "@Value", format = "<ComplBodyDec>: decimal | integer")]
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

/// Key of a text of the standard text library STLB-Bau.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbBau {
    /// Name of the catalogue.
    #[gaeb(path = "STLBBauCtlg/CtlgName", required, max_len = "10")]
    pub catalogue: Option<String>,
    /// Version of the catalogue, e.g. `2024-04`.
    #[gaeb(path = "STLBBauCtlg/VersDate", format = "year_month")]
    pub version: Option<String>,
    /// Work category (Leistungsbereich).
    #[gaeb(path = "STLBBauCtlg/WCtg", max_len = "3")]
    pub work_category: Option<String>,
    /// Identifier of the group.
    #[gaeb(path = "STLBBauCtlg/Group", required, format = "integer")]
    pub group: Option<String>,
    /// Cost group.
    #[gaeb(path = "STLBBauCtlg/CostGrp", max_len = "20")]
    pub cost_group: Option<String>,
    /// The chosen characteristics.
    #[gaeb(path = "STLBBauID")]
    pub characteristics: Vec<StlbCharacteristic>,
}

/// A characteristic of an STLB-Bau text and its chosen value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbCharacteristic {
    /// Identifier of the characteristic.
    #[gaeb(path = "ArtChrIdent", required, format = "integer")]
    pub characteristic: Option<String>,
    /// Index of the characteristic; not for text complements.
    #[gaeb(path = "ArtChIdx", format = "integer")]
    pub index: Option<String>,
    /// Identifier of the value; not for text complements.
    #[gaeb(path = "ChVIdent", format = "integer")]
    pub value: Option<String>,
    /// The characteristic is part of the short text.
    #[gaeb(path = "OutlTextPart", values = "Yes")]
    pub in_outline: Option<YesNo>,
}

/// Library of a standard text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum StandardLibrary {
    /// Standardleistungsbuch.
    #[gaeb(value = "StLB")]
    StLB,
    /// Standardleistungskatalog.
    #[gaeb(value = "StLK")]
    StLK,
    /// STLB-Bau for time contracts.
    #[gaeb(value = "STLB-BauZ")]
    StlbBauZ,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
