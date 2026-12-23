//! Descriptions of the types of the model, made by `#[derive(Gaeb)]` for the
//! generated documentation.

/// What a type is in the XML.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An element or a part of one.
    Struct,
    /// One of several elements.
    Choice,
    /// One of several texts.
    Values,
    /// A text.
    Text,
    /// The element says it all.
    Nothing,
}

/// A type of the model.
pub(crate) struct Type {
    pub(crate) name: &'static str,
    pub(crate) doc: &'static str,
    pub(crate) kind: Kind,
    pub(crate) parts: Vec<Part>,
}

/// A field of a struct or a variant of an enum.
pub(crate) struct Part {
    pub(crate) name: &'static str,
    /// Path in the XML, or the text of a value.
    pub(crate) path: &'static str,
    pub(crate) key: bool,
    /// Names of the entities whose key this is.
    pub(crate) refers: &'static [&'static str],
    pub(crate) required: bool,
    pub(crate) many: bool,
    pub(crate) target: fn() -> Type,
}

pub(crate) trait Describe {
    fn describe() -> Type;
}

/// The type of a field: a described type or a container of one.
pub(crate) trait Target {
    const MANY: bool = false;
    fn target() -> Type;
}

impl<T: Describe> Target for T {
    fn target() -> Type {
        T::describe()
    }
}

impl<T: Describe> Target for Option<T> {
    fn target() -> Type {
        T::describe()
    }
}

impl<T: Describe> Target for Vec<T> {
    const MANY: bool = true;
    fn target() -> Type {
        T::describe()
    }
}

impl<T: Describe, const N: usize> Target for [Option<T>; N] {
    const MANY: bool = true;
    fn target() -> Type {
        T::describe()
    }
}

impl Describe for String {
    fn describe() -> Type {
        plain("String", Kind::Text)
    }
}

impl Describe for () {
    fn describe() -> Type {
        plain("()", Kind::Nothing)
    }
}

impl Describe for crate::Version {
    fn describe() -> Type {
        plain("Version", Kind::Text)
    }
}

impl Describe for crate::Content {
    fn describe() -> Type {
        let part = |name, path| Part {
            name,
            path,
            key: false,
            refers: &[],
            required: false,
            many: true,
            target: crate::Entry::describe,
        };
        Type {
            name: "Content",
            doc: "The content of a bill or category: a list of categories, or of items.",
            kind: Kind::Choice,
            parts: vec![part("Categories", "."), part("Items", "Itemlist")],
        }
    }
}

fn plain(name: &'static str, kind: Kind) -> Type {
    Type {
        name,
        doc: "",
        kind,
        parts: Vec::new(),
    }
}
