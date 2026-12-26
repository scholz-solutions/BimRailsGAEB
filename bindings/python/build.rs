//! Generates the Python classes from the source of the Rust model, so that no
//! wrappers have to be written by hand.
//!
//! | Rust | Python |
//! |---|---|
//! | struct | immutable class with keyword arguments and `__replace__` |
//! | enum with content | class with a subclass for each variant |
//! | value list | `str`; the documentation of a field names the texts of its list |
//!
//! It also generates the module with all classes, and `functions`, which selects the
//! type of the model that belongs to a class.
//!
//! The wrapper of `Item` is called `PyItem` in Rust and `Item` in Python. The
//! trait `Bridge` in `src/bridge.rs` defines the Python type of each field and
//! converts the values.

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Field, Ident, Item, ItemEnum, ItemStruct, LitStr, Meta, Token, Type, Visibility,
};

const MODEL: &str = "../../crates/bimrails-gaeb/src/model";

/// All enums by name. Those that are value lists have texts for the documentation.
type Enums = HashMap<String, Vec<String>>;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={MODEL}");
    println!("cargo::rerun-if-changed={MODEL}.rs");
    let mut paths = vec![Path::new(MODEL).with_extension("rs")];
    for entry in fs::read_dir(MODEL)? {
        paths.push(entry?.path());
    }
    paths.sort();
    let mut items = Vec::new();
    for path in paths {
        items.extend(syn::parse_file(&fs::read_to_string(path)?)?.items);
    }
    items.retain(|item| match item {
        Item::Struct(ItemStruct { vis, .. }) | Item::Enum(ItemEnum { vis, .. }) => {
            matches!(vis, Visibility::Public(_))
        }
        _ => false,
    });
    let enums = items.iter().filter_map(|item| match item {
        Item::Enum(item) => Some((item.ident.to_string(), texts(item))),
        _ => None,
    });
    let enums: Enums = enums.collect();
    let (mut code, mut names) = (TokenStream::new(), Vec::new());
    for item in &items {
        let (name, class) = match item {
            Item::Struct(item) => (&item.ident, structure(item, &enums)),
            Item::Enum(item) if is_choice(item) => (&item.ident, choice(item)),
            Item::Enum(item) => {
                code.extend(value_list(&item.ident));
                continue;
            }
            _ => continue,
        };
        code.extend(class);
        names.push(name);
    }
    code.extend(module(&names));
    let path = Path::new(&env::var("OUT_DIR")?).join("model.rs");
    fs::write(path, code.to_string())?;
    Ok(())
}

/// Generates a class that wraps a struct of the model. Calculated fields are
/// read-only, and the constructor does not take them.
fn structure(item: &ItemStruct, enums: &Enums) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let getters = item.fields.iter().map(|f| getter(f, enums));
    let given = item.fields.iter().filter(|f| !is_computed(&f.ty));
    let given: Vec<_> = given.collect();
    let fields: Vec<_> = given.iter().map(|f| &f.ident).collect();
    let types: Vec<_> = given.iter().map(|f| &f.ty).collect();
    let names: Vec<_> = given.iter().filter_map(|f| python_name(f)).collect();
    let all_names: Vec<_> = item.fields.iter().filter_map(python_name).collect();
    let methods = methods(&all_names, &names);
    let defaults = given.iter().map(|f| default(&f.ty));
    let empty = if name == "Document" {
        quote!(#name::new(Bridge::from_python(version.clone())?, Bridge::from_python(phase.clone())?))
    } else {
        quote!(#name::default())
    };
    // A struct with only calculated fields gets no constructor.
    let new = (!given.is_empty()).then(|| {
        quote! {
            #[new]
            #[pyo3(signature = (*, #(#names #defaults),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn new(#(#names: <#types as Bridge>::Object),*) -> PyResult<Self> {
                let mut object = #empty;
                #(object.#fields = Bridge::from_python(#names)?;)*
                // The amounts in the fields can be wrong in their new place. This calculates
                // those of a document and removes those of any other part.
                edit(&mut object, |_: &mut #name| {});
                Ok(Self(object))
            }

            /// Returns a copy with changed fields, as `copy.replace` does.
            #[pyo3(signature = (*, #(#names = Replacement::None),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn __replace__(
                &self,
                #(#names: Replacement<<#types as Bridge>::Object>),*
            ) -> PyResult<Self> {
                let mut object = self.0.clone();
                #(#names.put(&mut object.#fields)?;)*
                edit(&mut object, |_: &mut #name| {});
                Ok(Self(object))
            }
        }
    });
    let text = (name == "Text").then(|| {
        quote! {
            /// Makes a text without formatting, with a line break between two lines.
            ///
            /// In `Description.outline` and `Description.detail`, it goes into a
            /// `TextNode.Text`::
            ///
            ///     Text(content=[TextNode.Text(Text.from_str("Brickwork"))])
            #[staticmethod]
            fn from_str(text: &str) -> Self {
                Self(Text::from(text))
            }

            fn __str__(&self) -> String {
                self.0.to_string()
            }
        }
    });
    quote! {
        #(#docs)*
        #[pyclass(frozen, eq, from_py_object, name = #python, module = "bimrails_gaeb")]
        #[derive(Clone, PartialEq)]
        pub struct #class(pub #name);

        #[pymethods]
        impl #class {
            #(#getters)*
            #new
            #text
            #methods
        }

        impl Bridge for #name {
            type Object = #class;

            fn to_python(self) -> #class {
                #class(self)
            }

            fn from_python(value: #class) -> PyResult<Self> {
                Ok(value.0)
            }
        }
    }
}

/// The methods that every class has, for all its fields and those of the constructor.
fn methods(fields: &[Ident], given: &[Ident]) -> TokenStream {
    let pickle = (!given.is_empty()).then(|| {
        quote! {
            fn __getnewargs_ex__<'py>(slf: &Bound<'py, Self>) -> PyResult<((), Bound<'py, PyDict>)> {
                Ok(((), fields(slf.as_any(), &[#(stringify!(#given)),*])?))
            }
        }
    });
    quote! {
        fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
            repr(slf.as_any(), &[#(stringify!(#fields)),*])
        }

        // Nobody can change the object, so it is its own copy.
        fn __copy__(slf: Py<Self>) -> Py<Self> {
            slf
        }

        fn __deepcopy__(slf: Py<Self>, _memo: &Bound<'_, PyAny>) -> Py<Self> {
            slf
        }

        #pickle
    }
}

/// The name of a field in Python. A keyword gets a trailing underscore, as in PEP 8.
fn python_name(field: &Field) -> Option<Ident> {
    let name = field.ident.as_ref()?;
    Some(if name == "class" {
        format_ident!("class_")
    } else {
        name.clone()
    })
}

fn getter(field: &Field, enums: &Enums) -> TokenStream {
    let (name, python, docs) = (&field.ident, python_name(field), docs(&field.attrs));
    let (mut ty, mut value) = (field.ty.to_token_stream(), quote!(self.0.#name));
    if is_computed(&field.ty) {
        (ty, value) = (quote!(<#ty as std::ops::Deref>::Target), quote!((*#value)));
    }
    let texts = allowed_texts(field, enums).map(|texts| {
        let texts = format!("Texts in GAEB: `{}`.", texts.join("`, `"));
        quote!(#[doc = ""] #[doc = #texts])
    });
    quote! {
        #(#docs)*
        #texts
        #[getter]
        fn #python(&self) -> <#ty as Bridge>::Object {
            #value.clone().to_python()
        }
    }
}

/// The texts in the annotation of a field, or else those of its value list.
fn allowed_texts(field: &Field, enums: &Enums) -> Option<Vec<String>> {
    // With a condition, they do not apply everywhere, e.g. `Z: Yes`.
    let own = option(&field.attrs, "values").filter(|values| !values.contains(':'));
    let own = own.map(|values| values.split_whitespace().map(str::to_owned).collect());
    own.or_else(|| {
        let texts = enums.get(names(&field.ty).last()?)?;
        (!texts.is_empty()).then(|| texts.clone())
    })
}

/// The names in a type, e.g. `Option` and `Text`.
fn names(ty: &Type) -> Vec<String> {
    let text = ty.to_token_stream().to_string();
    let names = text.split(|c: char| !c.is_alphanumeric());
    names
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn is_computed(ty: &Type) -> bool {
    names(ty).first().is_some_and(|name| name == "Computed")
}

/// The default value of a constructor parameter, if the field may be missing.
fn default(ty: &Type) -> Option<TokenStream> {
    match names(ty).first()?.as_str() {
        "Option" if !matches!(ty, Type::Array(_)) => Some(quote!(= None)),
        "String" | "Version" | "Phase" => None,
        _ => Some(quote!(= <#ty as Default>::default().to_python())),
    }
}

/// Converts a value list, which is a `str` in Python and has no class.
fn value_list(name: &Ident) -> TokenStream {
    // The `code` of a version consists of two texts.
    let text = if name == "Version" {
        quote!(self.to_string())
    } else {
        quote!(self.code().to_owned())
    };
    quote! {
        impl Bridge for #name {
            type Object = String;

            fn to_python(self) -> String {
                #text
            }

            fn from_python(value: String) -> PyResult<Self> {
                value.parse().map_err(error)
            }
        }
    }
}

/// Generates a class for a choice, with a subclass for each variant. The content of a
/// variant is the field `value`.
fn choice(item: &ItemEnum) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let value = [format_ident!("value")];
    let methods = methods(&value, &value);
    let (mut variants, mut to_python, mut from_python) = (Vec::new(), Vec::new(), Vec::new());
    for variant in &item.variants {
        let (ident, docs) = (&variant.ident, self::docs(&variant.attrs));
        if let Some(Field { ty, .. }) = variant.fields.iter().next() {
            variants.push(quote!(#(#docs)* #ident { value: <#ty as Bridge>::Object }));
            to_python.push(quote!(#name::#ident(value) => #class::#ident {
                value: value.to_python(),
            }));
            from_python.push(quote!(#class::#ident { value } => {
                Self::#ident(Bridge::from_python(value)?)
            }));
        } else {
            // PyO3 does not allow unit variants next to variants with content.
            variants.push(quote!(#(#docs)* #ident {}));
            to_python.push(quote!(#name::#ident => #class::#ident {}));
            from_python.push(quote!(#class::#ident {} => Self::#ident));
        }
    }
    quote! {
        #(#docs)*
        #[pyclass(frozen, eq, from_py_object, name = #python, module = "bimrails_gaeb")]
        #[derive(Clone, PartialEq)]
        pub enum #class { #(#variants),* }

        #[pymethods]
        impl #class {
            /// What the variant contains. Variants without content do not have it.
            // Each variant with content has a getter of its own. This one tells type
            // checkers that a value of any variant can have it.
            #[getter]
            fn value(&self) -> PyResult<Py<PyAny>> {
                Err(PyAttributeError::new_err("the variant has no content"))
            }

            #methods
        }

        impl Bridge for #name {
            type Object = #class;

            fn to_python(self) -> #class {
                match self { #(#to_python),* }
            }

            fn from_python(value: #class) -> PyResult<Self> {
                Ok(match value { #(#from_python),* })
            }
        }
    }
}

/// Generates the module, and `functions`, which returns those for the class of the model
/// that `is` accepts. `kind` is for the error if there is none.
fn module(names: &[&Ident]) -> TokenStream {
    let classes: Vec<_> = names.iter().map(|name| format_ident!("Py{name}")).collect();
    quote! {
        /// Native extension module `bimrails_gaeb._core`.
        #[pymodule]
        mod _core {
            #[pymodule_export]
            use super::{#(#classes),*};
            #[pymodule_export]
            use crate::functions::{
                PyNotice, convert, edit, find_all, from_xml, insert_entry, move_entry, notices,
                remove_entry, renumber, take_over_bid, to_xml,
            };
        }

        pub fn functions<'py>(
            kind: &Bound<'py, PyType>,
            is: impl Fn(&Bound<'py, PyType>) -> bool,
        ) -> PyResult<Functions<'py>> {
            let py = kind.py();
            let all = [#((py.get_type::<#classes>(), Functions::of::<#names>())),*];
            let found = all.into_iter().find(|(class, _)| is(class));
            found.map(|(_, functions)| functions).ok_or_else(|| {
                PyTypeError::new_err(format!("{kind} is no class of the model"))
            })
        }
    }
}

/// Whether the variants are elements and not texts.
fn is_choice(item: &ItemEnum) -> bool {
    let mut variants = item.variants.iter();
    variants.any(|variant| option(&variant.attrs, "path").is_some())
}

/// The texts of a value list. A choice has none, and `Version` has them in another form.
fn texts(item: &ItemEnum) -> Vec<String> {
    let texts = item
        .variants
        .iter()
        .filter_map(|v| option(&v.attrs, "value"));
    texts.collect()
}

/// The text of an option in `#[gaeb(name = "…")]`. If it depends on the place, as in
/// `@file: jpeg | image/jpeg`, this is the last one.
fn option(attributes: &[Attribute], name: &str) -> Option<String> {
    let gaeb = attributes.iter().filter(|a| a.path().is_ident("gaeb"));
    let options = gaeb.filter_map(|attribute| {
        let options = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        options.ok()
    });
    let option = options
        .flatten()
        .find(|option| option.path().is_ident(name))?;
    let value = &option.require_name_value().ok()?.value;
    let text = syn::parse2::<LitStr>(value.to_token_stream()).ok()?.value();
    Some(text.rsplit('|').next()?.trim().to_owned())
}

fn docs(attributes: &[Attribute]) -> Vec<&Attribute> {
    let docs = attributes.iter().filter(|a| a.path().is_ident("doc"));
    docs.collect()
}
