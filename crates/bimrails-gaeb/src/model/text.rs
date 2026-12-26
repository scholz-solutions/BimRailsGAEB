//! Texts in the HTML subset of GAEB, including the texts of items with their
//! text complements.
//!
//! [`Text`] stands for a whole text as well as for each part of it. The role of
//! the field decides what it may contain:
//!
//! | Role | Text | allows |
//! |---|---|---|
//! | none, or `multiline` | multiline text (`tgMLText`) | paragraphs, divisions, line breaks |
//! | `formatted` | formatted text (`tgFText`) | also lists, tables, images, page breaks |
//! | `detail` | long text of an item (`tgFTextTC`) | also text complements |
//! | `cost` | description of a cost type | the same as without a role |
//! | `parts` | short or long text of a description | texts, text complements, attachments |
//!
//! In a time contract, a `detail` text consists of paragraphs, divisions and text
//! complements. The complements are those of the client and are not inside a
//! paragraph or division. Short texts have none.
//!
//! In a bid, a `detail` text keeps its structure, its attributes and the
//! text complements, but not the text itself.

use std::{fmt, slice};

use bimrails_gaeb_derive::Gaeb;

use super::{CatalogueAssignment, PartyRole, YesNo};

/// A text or a part of it: a paragraph, division, list, list item, table row
/// or table cell.
///
/// The string has one line for each paragraph, division, list item and table row. List
/// items start with `- ` or their number, and a tab separates the cells of a row. A text
/// complement consists of its caption, answer and tail and does not start a new line.
/// Styles, images and attachments are left out, and so are empty lines at the start and
/// end.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Text {
    /// Style sheet of a short or long text.
    #[gaeb(path = "Style", raw, only = "3.2.. @parts", forbidden = "3.2 84")]
    pub style_sheet: Option<String>,
    /// Type of the style sheet.
    #[gaeb(
        path = "Style/@type",
        only = "3.2.. @parts",
        forbidden = "3.2 84",
        values = "text/css",
        requires = "style_sheet"
    )]
    pub style_sheet_type: Option<String>,
    /// Paragraphs, lists, tables and so on, in order.
    #[gaeb(path = "*", required = "3.2.. <List> <OrderedList>")]
    pub content: Vec<TextNode>,
    /// CSS class, only of parts.
    #[gaeb(
        path = "@class",
        only = "3.2.. <Paragraph> <Division> <List> <OrderedList> <ListItem> <rows> <HeaderCell> <Cell> | @cost"
    )]
    pub class: Option<String>,
    /// CSS style.
    #[gaeb(
        path = "@style",
        only = "3.2.. | <Paragraph> <Division> <List> <OrderedList> <ListItem> <rows> <HeaderCell> <Cell>"
    )]
    pub style: Option<String>,
    /// Width of a whole text.
    #[gaeb(
        path = "@textWidth",
        only = "!@parts !<Paragraph> !<Division> !<List> !<OrderedList> !<ListItem> !<rows> !<HeaderCell> !<Cell> !@cost"
    )]
    pub width: Option<String>,
    /// First number of an ordered list.
    #[gaeb(path = "@start", only = "3.2.. <OrderedList>")]
    pub start: Option<String>,
    /// Horizontal alignment of a row or cell.
    #[gaeb(path = "@align", only = "<rows> <HeaderCell> <Cell>")]
    pub align: Option<Align>,
    /// Vertical alignment of a row or cell.
    #[gaeb(path = "@valign", only = "<rows> <HeaderCell> <Cell>")]
    pub vertical_align: Option<VerticalAlign>,
    /// Number of columns a cell spans.
    #[gaeb(path = "@colspan", only = "<Cell>", format = "integer")]
    pub column_span: Option<String>,
    /// Number of rows a cell spans.
    #[gaeb(path = "@rowspan", only = "<Cell>", format = "integer")]
    pub row_span: Option<String>,
}

impl Text {
    /// The same text in one line and without formatting.
    pub(crate) fn unformatted(&self) -> Self {
        let text = match &self.content[..] {
            // A line break inside a span is only white space.
            [TextNode::Span(span)] => span.text.clone(),
            _ => self.to_string().replace('\n', " "),
        };
        Self {
            content: TextNode::plain(text.trim_ascii()).into_iter().collect(),
            ..Self::default()
        }
    }
}

impl TextNode {
    /// A piece of text without formatting, unless it is empty.
    fn plain(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| {
            Self::Span(Span {
                text: text.to_owned(),
                ..Span::default()
            })
        })
    }
}

/// Makes a text without formatting, with a line break between two lines.
///
/// In [`Description::outline`] and [`Description::detail`], it goes into a
/// [`TextNode::Text`].
///
/// # Examples
///
/// ```
/// use bimrails_gaeb::model::{Text, TextNode};
///
/// let title = Text::from("Masonry");
/// let outline = Text {
///     content: vec![TextNode::Text(Text::from("Brickwork\n24 cm"))],
///     ..Text::default()
/// };
/// assert_eq!(outline.to_string(), "Brickwork\n24 cm");
/// ```
impl From<&str> for Text {
    fn from(text: &str) -> Self {
        let mut content = Vec::new();
        for (number, line) in text.lines().enumerate() {
            content.extend((number > 0).then_some(TextNode::LineBreak));
            content.extend(TextNode::plain(line));
        }
        Self {
            content,
            ..Self::default()
        }
    }
}

/// Formats the text for reading, as described at [`Text`].
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&readable(&self.content))
    }
}

fn readable(nodes: &[TextNode]) -> String {
    let mut text = String::new();
    read(nodes, &mut text);
    text.trim_matches('\n').to_owned()
}

/// Appends the nodes to a readable text.
fn read(nodes: &[TextNode], text: &mut String) {
    for (index, node) in nodes.iter().enumerate() {
        match node {
            // The schemas say that every white space in it stands for a space.
            TextNode::Span(span) => *text += &span.text.replace(['\t', '\n', '\r'], " "),
            TextNode::LineBreak | TextNode::PageBreak => text.push('\n'),
            TextNode::Text(inner) => read(&inner.content, text),
            TextNode::Paragraph(inner) | TextNode::Division(inner) | TextNode::ListItem(inner) => {
                push_line(text, &inner.to_string());
            }
            TextNode::List(list) | TextNode::OrderedList(list) => {
                let start = list.start.as_ref().and_then(|start| start.parse().ok());
                let mut number: i64 = start.unwrap_or(1);
                for item in &list.content {
                    let mark = match (node, item) {
                        // Before 3.2, a nested list follows the item it belongs to.
                        (_, TextNode::List(_) | TextNode::OrderedList(_)) => "  ".to_owned(),
                        (TextNode::OrderedList(_), _) => {
                            let mark = format!("{number}. ");
                            number = number.saturating_add(1);
                            mark
                        }
                        _ => "- ".to_owned(),
                    };
                    let item = readable(slice::from_ref(item)).replace('\n', "\n  ");
                    push_line(text, &(mark + &item));
                }
            }
            TextNode::Table(table) => {
                for row in &table.rows {
                    push_line(text, &row.to_string());
                }
            }
            TextNode::HeaderCell(cell) | TextNode::Cell(cell) => {
                if index > 0 {
                    text.push('\t');
                }
                *text += &cell.to_string().replace('\n', " ");
            }
            TextNode::Complement(complement) => read_complement(complement, text),
            TextNode::Image(_) | TextNode::Attachment(_) => {}
        }
    }
}

fn read_complement(complement: &TextComplement, text: &mut String) {
    let [caption, body, tail] = [&complement.caption, &complement.body, &complement.tail]
        .map(|part| part.as_ref().map_or(&[][..], |part| &part.content));
    read(caption, text);
    let start = text.len();
    read(body, text);
    // The body repeats the number.
    let is_answered = !text[start..].trim().is_empty();
    if let (false, Some(ComplementValue::Decimal(number) | ComplementValue::Integer(number))) =
        (is_answered, &complement.value)
    {
        *text += number;
    }
    read(tail, text);
}

/// Appends a line that does not share its place with other text.
fn push_line(text: &mut String, line: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    *text += line;
    text.push('\n');
}

/// A part of a text. Which parts are allowed depends on the text around them.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(
    fields = "@parts: Text Complement Attachment | <Paragraph>: Span Image LineBreak Complement | <Division>: Span LineBreak Complement | <List> <OrderedList>: ListItem List OrderedList | <ListItem>: Paragraph Division Span List OrderedList LineBreak Complement | <rows>: HeaderCell Cell | <HeaderCell> <Cell>: Paragraph Division Span List OrderedList Table LineBreak Complement"
)]
pub enum TextNode {
    /// Text of a description. In a short text, only paragraphs, divisions and
    /// line breaks are allowed in it.
    #[gaeb(
        path = "<outline>: TextOutlTxt | Text",
        role = "<detail>: detail | multiline",
        only = "@parts",
        forbidden = "..3.2 84"
    )]
    Text(Text),
    /// Paragraph.
    #[gaeb(path = "p")]
    Paragraph(Text),
    /// Division.
    #[gaeb(path = "div")]
    Division(Text),
    /// Text with one style.
    #[gaeb(path = "span", bare, forbidden = "84 @detail")]
    Span(Span),
    /// Unordered list. A nested list is a child of the outer list in 3.1, and
    /// of a list item since 3.2.
    #[gaeb(
        path = "ul",
        only = "3.1 @formatted @detail !<ListItem> !<Cell> !<HeaderCell> | 3.2.. @formatted @detail !<List> !<OrderedList>",
        forbidden = "83Z 86ZR @detail"
    )]
    List(Text),
    /// Ordered list.
    #[gaeb(
        path = "ol",
        only = "3.1 @formatted @detail !<ListItem> !<Cell> !<HeaderCell> | 3.2.. @formatted @detail !<List> !<OrderedList>",
        forbidden = "83Z 86ZR @detail"
    )]
    OrderedList(Text),
    /// Entry of a list.
    #[gaeb(path = "li", only = "<List> <OrderedList>")]
    ListItem(Text),
    /// Table.
    #[gaeb(
        path = "table",
        only = "@formatted @detail",
        forbidden = "83Z 86ZR @detail"
    )]
    Table(Table),
    /// Header cell of a table row; cannot contain text complements.
    #[gaeb(
        path = "th",
        role = "formatted",
        only = "<rows>",
        forbidden = "84 @detail"
    )]
    HeaderCell(Text),
    /// Data cell of a table row.
    #[gaeb(path = "td", only = "<rows>")]
    Cell(Text),
    /// Line break.
    #[gaeb(path = "br", forbidden = "84 @detail")]
    LineBreak,
    /// Page break.
    #[gaeb(
        path = "page",
        only = "@formatted @detail",
        forbidden = "84 83Z 86ZR @detail"
    )]
    PageBreak,
    /// Image.
    #[gaeb(
        path = "<Paragraph>: image | Image",
        only = "@formatted @detail",
        forbidden = "84 83Z 86ZR @detail"
    )]
    Image(Image),
    /// Text complement.
    #[gaeb(
        path = "TextComplement",
        only = "@parts | 3.2.. @detail",
        forbidden = "83Z 86ZR @parts | 83Z 86ZR <Paragraph> <Division>"
    )]
    Complement(Box<TextComplement>),
    /// Name of a file attached to a long text.
    #[gaeb(path = "attachment", only = "<detail> @parts", forbidden = "84 Z")]
    Attachment(String),
}

/// A piece of text with one style.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Span {
    /// The text, including its white space.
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
    #[gaeb(path = "tr", role = "@formatted: formatted | detail", required)]
    pub rows: Vec<Text>,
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

/// An embedded image.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Image {
    /// The encoded image data, including white space.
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
    /// Format of the image.
    #[gaeb(path = "@Type", required)]
    pub format: Option<FileFormat>,
    /// File name.
    #[gaeb(path = "@Name")]
    pub name: Option<String>,
    /// Encoding of the data.
    #[gaeb(path = "@Encoding", values = "base64")]
    pub encoding: Option<String>,
}

/// Horizontal alignment. Not every element allows all of these.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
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
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}

/// Format of a file: an image in a text, or an attachment (role `file`).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum FileFormat {
    /// JPEG image.
    #[gaeb(value = "@file: jpeg | image/jpeg", alias = "jpg")]
    Jpeg,
    /// GIF image.
    #[gaeb(value = "@file: gif | image/gif")]
    Gif,
    /// PNG image.
    #[gaeb(value = "@file: png | image/png")]
    Png,
    /// Bitmap image, only as an attachment.
    #[gaeb(value = "@file: bmp | image/bmp", only = "@file")]
    Bmp,
    /// PDF document, only as an attachment.
    #[gaeb(value = "@file: pdf | application/pdf", only = "@file")]
    Pdf,
    /// A value outside the schema.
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
#[gaeb(
    fields = "83Z 86ZR: stlb_bau standard_number standard_library client_complements detail outline_client_complements outline | 86ZE: catalogue_number"
)]
pub struct Description {
    /// Identifier. It is the same in tender and bid.
    #[gaeb(path = "@ID", since = "3.2", format = "3.2: text 36")]
    pub id: Option<String>,
    /// Key of the standard text library STLB-Bau.
    #[gaeb(path = "STLBBau", forbidden = "84", excludes = "standard_number")]
    pub stlb_bau: Option<Box<StlbBau>>,
    /// Number of the standard text (Standardleistungsnummer).
    #[gaeb(path = "StLNo", forbidden = "84", format = "digits 17")]
    pub standard_number: Option<String>,
    /// The library of the standard text.
    #[gaeb(path = "StLNo/@Type", forbidden = "84", requires = "standard_number")]
    pub standard_library: Option<Box<StandardLibrary>>,
    /// Number in the catalogue the text comes from. In a call order,
    /// it is the ordinal number in the bill of the time contract.
    #[gaeb(
        path = "WICNo",
        forbidden = "84",
        format = "86ZE: ordinal 40 | text 40",
        required = "86ZE"
    )]
    pub catalogue_number: Option<String>,
    /// The long text has text complements of the client.
    #[gaeb(path = "CompleteText/ComplTSA", forbidden = "84", requires = "detail")]
    pub client_complements: Option<YesNo>,
    /// The long text has text complements of the bidder.
    #[gaeb(path = "CompleteText/ComplTSB", forbidden = "84", requires = "detail")]
    pub bidder_complements: Option<YesNo>,
    /// Long text.
    #[gaeb(
        path = "CompleteText/DetailTxt",
        role = "parts",
        required = "Z | 84 | 3.1 !+outline | !80 !81 !82 !93 !94 !96 !97 !+outline"
    )]
    pub detail: Option<Text>,
    /// The short text has text complements of the client.
    // Time contracts have a single place for short texts. `+outline` only matters for
    // reading: without the text in that place, the others are tried too.
    #[gaeb(
        path = "Z +outline: CompleteText/OutlineText/OutlTSA | +detail: CompleteText/OutlineText/OutlTSA | OutlineText/OutlTSA",
        forbidden = "84",
        requires = "outline"
    )]
    pub outline_client_complements: Option<YesNo>,
    /// Short text.
    #[gaeb(
        path = "Z +outline: CompleteText/OutlineText/OutlTxt | +detail: CompleteText/OutlineText/OutlTxt | OutlineText/OutlTxt",
        role = "parts",
        forbidden = "84",
        required = "Z"
    )]
    pub outline: Option<Text>,
    /// Comment on a bid in a price comparison (84P). The schemas also allow it in a
    /// catalogue, a specification and a cost estimate, but GAEB does not intend it there.
    #[gaeb(
        path = "SubmissionComment",
        since = "3.2",
        forbidden = "50 51 52 83 84 85 86 87 89"
    )]
    pub submission_comment: Option<Box<Text>>,
    /// Assignments to catalogues, only of performance descriptions.
    #[gaeb(path = "CtlgAssign", only = "3.3.. @performance", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A part of a text to be completed by the client or the bidder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct TextComplement {
    /// Text before the complement.
    #[gaeb(path = "ComplCaption", forbidden = "84", required = "3.1")]
    pub caption: Option<Text>,
    /// The complement as a number, which `body` repeats as a text.
    #[gaeb(path = "*")]
    pub value: Option<ComplementValue>,
    /// The complement. It is an empty text as long as nobody has completed it.
    #[gaeb(path = "ComplBody", required, expected = "84 +completed_by=Bidder")]
    pub body: Option<Text>,
    /// Text after the complement.
    #[gaeb(path = "ComplTail", forbidden = "84", required = "3.1")]
    pub tail: Option<Text>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
    /// Identifier. It is the same in tender and bid.
    #[gaeb(path = "@ID", since = "3.2", format = "3.2: text 36")]
    pub id: Option<String>,
    /// Number of the mark in the text.
    #[gaeb(path = "@MarkLbl", format = "integer", required)]
    pub mark: Option<String>,
    /// Who completes it.
    #[gaeb(
        path = "@Kind",
        values = "Z: Owner | Bidder Owner",
        essential = "Z",
        required
    )]
    pub completed_by: Option<PartyRole>,
    /// Marks a complement that has not been filled in. Clear it together with setting
    /// `body`.
    #[gaeb(path = "@Empty", values = "Yes")]
    pub empty: Option<YesNo>,
    /// Identifier of the STLB-Bau characteristic.
    #[gaeb(path = "@ArtChrIdent", format = "integer")]
    pub characteristic: Option<String>,
}

/// The value of a text complement as a number; empty if not completed yet.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum ComplementValue {
    /// A decimal number.
    #[gaeb(path = "ComplBodyDec/@Value", wrapper, format = "number")]
    Decimal(String),
    /// An integer.
    #[gaeb(path = "ComplBodyInt/@Value", wrapper, format = "integer")]
    Integer(String),
}

/// Key of a text of the standard text library STLB-Bau.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbBau {
    /// Name of the catalogue.
    #[gaeb(path = "STLBBauCtlg/CtlgName", format = "text 10", required)]
    pub catalogue: Option<String>,
    /// Version of the catalogue, e.g. `2024-04`.
    #[gaeb(path = "STLBBauCtlg/VersDate", format = "month")]
    pub version: Option<String>,
    /// Work category (Leistungsbereich).
    #[gaeb(path = "STLBBauCtlg/WCtg", format = "text 3")]
    pub work_category: Option<String>,
    /// Identifier of the group.
    #[gaeb(path = "STLBBauCtlg/Group", format = "integer", required)]
    pub group: Option<String>,
    /// Cost group.
    #[gaeb(path = "STLBBauCtlg/CostGrp", format = "text 20")]
    pub cost_group: Option<String>,
    /// The chosen characteristics.
    #[gaeb(path = "STLBBauID")]
    pub characteristics: Vec<StlbCharacteristic>,
}

/// A characteristic of an STLB-Bau text and its chosen value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct StlbCharacteristic {
    /// Identifier of the characteristic.
    #[gaeb(path = "ArtChrIdent", format = "integer", required)]
    pub characteristic: Option<String>,
    /// Index of the characteristic; not for text complements.
    #[gaeb(path = "ArtChIdx", format = "integer")]
    pub index: Option<String>,
    /// Identifier of the value; not for text complements.
    #[gaeb(path = "ChVIdent", format = "integer")]
    pub value: Option<String>,
    /// The characteristic is part of the short text.
    #[gaeb(path = "OutlTextPart", forbidden = "3.1 93 94 96 97", values = "Yes")]
    pub in_outline: Option<YesNo>,
}

/// Library of a standard text.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum StandardLibrary {
    /// Standardleistungsbuch.
    #[gaeb(value = "StLB")]
    Stlb,
    /// Standardleistungskatalog.
    #[gaeb(value = "StLK")]
    Stlk,
    /// STLB-Bau for time contracts.
    #[gaeb(value = "STLB-BauZ")]
    StlbBauZ,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}
