//! Formatted text: the small HTML subset of `tgFText`, `tgMLText` and the
//! position text variant `tgFTextTC`.
//!
//! The type parameter `C` is what a text may contain besides formatting:
//! [`NoComplement`] for formatted and multiline text, [`TextComplement`](super::TextComplement) for
//! the long text of an item. Rules marked `tc` apply to the latter only; in
//! phase 84 it keeps no text of its own, only its structure, its attributes
//! and the text complements.

use bimrails_gaeb_derive::Gaeb;

/// No content besides formatting; has no values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum NoComplement {}

/// Formatted text (`tgFText`; with `C = TextComplement` `tgFTextTC`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct FormattedText<C = NoComplement> {
    /// Paragraphs, lists, tables and so on, in order.
    #[gaeb(children)]
    pub content: Vec<Block<C>>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
    /// Width of the text.
    #[gaeb(attr = "textWidth")]
    pub text_width: Option<String>,
}

impl<C> Default for FormattedText<C> {
    fn default() -> Self {
        Self {
            content: Vec::new(),
            style: None,
            text_width: None,
        }
    }
}

/// Part of a formatted text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum Block<C = NoComplement> {
    /// Paragraph.
    #[gaeb(name = "p")]
    Paragraph(Paragraph<C>),
    /// Division.
    #[gaeb(name = "div")]
    Division(Line<C>),
    /// Text.
    #[gaeb(name = "span", forbidden = "84 tc")]
    Span(Span),
    /// Unordered list.
    #[gaeb(name = "ul")]
    List(List<C>),
    /// Ordered list.
    #[gaeb(name = "ol")]
    OrderedList(OrderedList<C>),
    /// Table.
    #[gaeb(name = "table")]
    Table(Table<C>),
    /// Line break.
    #[gaeb(name = "br", forbidden = "84 tc")]
    LineBreak,
    /// Page break.
    #[gaeb(name = "page", forbidden = "84 tc")]
    PageBreak,
    /// Image.
    #[gaeb(name = "Image", forbidden = "84 tc")]
    Image(Image),
    /// Text complement.
    #[gaeb(delegate, since = "3.2")]
    Complement(C),
}

/// Multiline text without lists, tables and images (`tgMLText`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct MultilineText {
    /// Lines and text, in order.
    #[gaeb(children)]
    pub content: Vec<LineBlock>,
    /// CSS style.
    #[gaeb(attr = "style", since = "3.2")]
    pub style: Option<String>,
    /// Width of the text.
    #[gaeb(attr = "textWidth")]
    pub text_width: Option<String>,
}

/// Part of a multiline text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum LineBlock {
    /// Paragraph of text and line breaks.
    #[gaeb(name = "p")]
    Paragraph(Line),
    /// Division.
    #[gaeb(name = "div")]
    Division(Line),
    /// Text.
    #[gaeb(name = "span")]
    Span(Span),
    /// Line break.
    #[gaeb(name = "br")]
    LineBreak,
}

/// A paragraph (`tgp`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct Paragraph<C = NoComplement> {
    /// Text, line breaks and images, in order.
    #[gaeb(children)]
    pub content: Vec<Inline<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
}

/// Part of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum Inline<C = NoComplement> {
    /// Text.
    #[gaeb(name = "span", forbidden = "84 tc")]
    Span(Span),
    /// Line break.
    #[gaeb(name = "br", forbidden = "84 tc")]
    LineBreak,
    /// Image.
    #[gaeb(name = "image", forbidden = "84 tc")]
    Image(Image),
    /// Text complement.
    #[gaeb(delegate, since = "3.2")]
    Complement(C),
}

/// Text and line breaks: a division (`tgdiv`) or a paragraph of a multiline text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct Line<C = NoComplement> {
    /// Text and line breaks, in order.
    #[gaeb(children)]
    pub content: Vec<LineContent<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
}

/// Part of a line.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum LineContent<C = NoComplement> {
    /// Text.
    #[gaeb(name = "span", forbidden = "84 tc")]
    Span(Span),
    /// Line break.
    #[gaeb(name = "br", forbidden = "84 tc")]
    LineBreak,
    /// Text complement.
    #[gaeb(delegate, since = "3.2")]
    Complement(C),
}

/// A piece of text (`tgspan`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Span {
    /// The text, white space kept.
    #[gaeb(text = "raw")]
    pub text: String,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
}

/// An unordered list (`tgul`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct List<C = NoComplement> {
    /// Entries, in order.
    #[gaeb(children, min = "3.2..: 1")]
    pub entries: Vec<ListEntry<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
}

/// An ordered list (`tgol`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct OrderedList<C = NoComplement> {
    /// Entries, in order.
    #[gaeb(children, min = "3.2..: 1")]
    pub entries: Vec<ListEntry<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
    /// First number.
    #[gaeb(attr = "start", since = "3.2")]
    pub start: Option<String>,
}

/// Entry of a list; in 3.1 a list may also hold lists directly.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum ListEntry<C = NoComplement> {
    /// List item.
    #[gaeb(name = "li")]
    Item(ListItem<C>),
    /// Unordered list.
    #[gaeb(name = "ul", until = "3.1")]
    List(List<C>),
    /// Ordered list.
    #[gaeb(name = "ol", until = "3.1")]
    OrderedList(OrderedList<C>),
}

/// A list item (`tgli`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct ListItem<C = NoComplement> {
    /// Content, in order.
    #[gaeb(children)]
    pub content: Vec<ItemContent<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
}

/// Part of a list item.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum ItemContent<C = NoComplement> {
    /// Paragraph.
    #[gaeb(name = "p")]
    Paragraph(Paragraph<C>),
    /// Division.
    #[gaeb(name = "div")]
    Division(Line<C>),
    /// Text.
    #[gaeb(name = "span", forbidden = "84 tc")]
    Span(Span),
    /// Line break.
    #[gaeb(name = "br", forbidden = "84 tc")]
    LineBreak,
    /// Nested unordered list.
    #[gaeb(name = "ul", since = "3.2")]
    List(List<C>),
    /// Nested ordered list.
    #[gaeb(name = "ol", since = "3.2")]
    OrderedList(OrderedList<C>),
    /// Text complement.
    #[gaeb(delegate, since = "3.2")]
    Complement(C),
}

/// A table (`tgtable`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct Table<C = NoComplement> {
    /// Rows.
    #[gaeb(children, min = "1")]
    pub rows: Vec<TableRow<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(attr = "align")]
    pub align: Option<TableAlign>,
    /// Border width.
    #[gaeb(attr = "border", format = "integer")]
    pub border: Option<String>,
    /// Cell padding.
    #[gaeb(attr = "cellpadding")]
    pub cell_padding: Option<String>,
    /// Which sides of the frame are drawn.
    #[gaeb(attr = "frame")]
    pub frame: Option<Frame>,
    /// Height.
    #[gaeb(attr = "height")]
    pub height: Option<String>,
    /// Width.
    #[gaeb(attr = "width")]
    pub width: Option<String>,
    /// Organization of the table.
    #[gaeb(attr = "org")]
    pub organization: Option<TableOrganization>,
}

/// A cell of a table row.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum TableRowContent<C = NoComplement> {
    /// Header cell.
    #[gaeb(name = "th", forbidden = "84 tc")]
    Header(HeaderCell),
    /// Data cell.
    #[gaeb(name = "td")]
    Data(DataCell<C>),
}

/// A table row (`tgtr`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(name = "tr")]
pub struct TableRow<C = NoComplement> {
    /// Cells, in order.
    #[gaeb(children)]
    pub cells: Vec<TableRowContent<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(attr = "align")]
    pub align: Option<Align>,
    /// Vertical alignment.
    #[gaeb(attr = "valign")]
    pub vertical_align: Option<VerticalAlign>,
}

/// A header cell (`tgth`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct HeaderCell {
    /// Content, in order.
    #[gaeb(children)]
    pub content: Vec<CellContent>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(attr = "align")]
    pub align: Option<Align>,
    /// Vertical alignment.
    #[gaeb(attr = "valign")]
    pub vertical_align: Option<VerticalAlign>,
}

/// A data cell (`tgtd`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct DataCell<C = NoComplement> {
    /// Content, in order.
    #[gaeb(children)]
    pub content: Vec<CellContent<C>>,
    /// CSS class.
    #[gaeb(attr = "class", since = "3.2")]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(attr = "style")]
    pub style: Option<String>,
    /// Horizontal alignment.
    #[gaeb(attr = "align")]
    pub align: Option<Align>,
    /// Number of columns spanned.
    #[gaeb(attr = "colspan", format = "integer")]
    pub column_span: Option<String>,
    /// Number of rows spanned.
    #[gaeb(attr = "rowspan", format = "integer")]
    pub row_span: Option<String>,
    /// Vertical alignment.
    #[gaeb(attr = "valign")]
    pub vertical_align: Option<VerticalAlign>,
}

/// Part of a table cell.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(choice)]
pub enum CellContent<C = NoComplement> {
    /// Paragraph.
    #[gaeb(name = "p")]
    Paragraph(Paragraph<C>),
    /// Division.
    #[gaeb(name = "div")]
    Division(Line<C>),
    /// Text.
    #[gaeb(name = "span", forbidden = "84 tc")]
    Span(Span),
    /// Line break.
    #[gaeb(name = "br", forbidden = "84 tc")]
    LineBreak,
    /// Nested table.
    #[gaeb(name = "table")]
    Table(Table<C>),
    /// Unordered list.
    #[gaeb(name = "ul", since = "3.2")]
    List(List<C>),
    /// Ordered list.
    #[gaeb(name = "ol", since = "3.2")]
    OrderedList(OrderedList<C>),
    /// Text complement.
    #[gaeb(delegate, since = "3.2")]
    Complement(C),
}

/// An embedded image (`tgImage`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Image {
    /// The encoded image data, white space kept.
    #[gaeb(text = "raw")]
    pub data: String,
    /// Horizontal alignment.
    #[gaeb(attr = "align")]
    pub align: Option<Align>,
    /// Border width.
    #[gaeb(attr = "border", format = "integer")]
    pub border: Option<String>,
    /// Horizontal space.
    #[gaeb(attr = "hspace")]
    pub horizontal_space: Option<String>,
    /// Vertical space.
    #[gaeb(attr = "vspace")]
    pub vertical_space: Option<String>,
    /// Width.
    #[gaeb(attr = "width")]
    pub width: Option<String>,
    /// Media type.
    #[gaeb(attr = "Type", required)]
    pub kind: Option<ImageType>,
    /// File name.
    #[gaeb(attr = "Name")]
    pub name: Option<String>,
    /// Encoding of the data.
    #[gaeb(attr = "Encoding")]
    pub encoding: Option<ImageEncoding>,
}

/// Horizontal alignment of a table.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TableAlign {
    /// Left.
    #[gaeb(value = "left")]
    Left,
    /// Centered.
    #[gaeb(value = "center")]
    Center,
    /// Right.
    #[gaeb(value = "right")]
    Right,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// Horizontal alignment of a row, cell or image.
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

/// Organization of a table.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum TableOrganization {
    /// Tabulator based.
    #[gaeb(value = "TAB")]
    Tab,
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

/// Encoding of image data.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ImageEncoding {
    /// Base64.
    #[gaeb(value = "base64")]
    Base64,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
