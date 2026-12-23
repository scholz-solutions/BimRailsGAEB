//! Generates the Python classes from the source of the Rust model, so that
//! nobody has to write and update a wrapper for each type.
//!
//! | Rust | Python |
//! |---|---|
//! | struct | immutable class with keyword arguments and `__replace__` |
//! | enum with content | class with a subclass for each variant |
//! | enum with `#[gaeb(value)]` | `str`, the text of the XML |
//! | other enum | enum class |
//!
//! `src/bridge.rs` converts the values of the fields.

use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::visit_mut::{self, VisitMut};
use syn::{
    Attribute, Field, Fields, Ident, Item, ItemEnum, ItemStruct, Type, TypePath, Variant,
    Visibility,
};

/// Match arms to Python and from Python.
type Arms = (TokenStream, TokenStream);

const MODEL: &str = "../../crates/bimrails-gaeb/src/model";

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
    items.retain(is_public_type);
    let mut names = Names(items.iter().filter_map(name).cloned().collect());
    let classes = items.iter_mut().map(|item| match item {
        Item::Struct(item) => structure(item, &mut names),
        Item::Enum(item) if is_value_list(item) => value_list(&item.ident),
        Item::Enum(item) => enumeration(item),
        _ => TokenStream::new(),
    });
    let code = quote!(#(#classes)*).to_string();
    fs::write(Path::new(&env::var("OUT_DIR")?).join("model.rs"), code)?;
    Ok(())
}

fn is_public_type(item: &Item) -> bool {
    match item {
        Item::Struct(ItemStruct { vis, .. }) | Item::Enum(ItemEnum { vis, .. }) => {
            matches!(vis, Visibility::Public(_))
        }
        _ => false,
    }
}

fn name(item: &Item) -> Option<&Ident> {
    match item {
        Item::Struct(item) => Some(&item.ident),
        Item::Enum(item) => Some(&item.ident),
        _ => None,
    }
}

/// The types of the model; puts their crate in front of them, as the classes
/// have the same names.
struct Names(HashSet<Ident>);

impl VisitMut for Names {
    fn visit_type_path_mut(&mut self, path: &mut TypePath) {
        visit_mut::visit_type_path_mut(self, path);
        if let Some(name) = path.path.get_ident().filter(|name| self.0.contains(name)) {
            *path = syn::parse_quote!(bimrails_gaeb::#name);
        }
    }
}

/// A class around a struct of the model.
fn structure(item: &mut ItemStruct, names: &mut Names) -> TokenStream {
    names.visit_item_struct_mut(item);
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let getters = item.fields.iter().map(getter);
    let (new, replace) = (constructor(item), replace(item));
    quote! {
        #(#docs)*
        #[pyo3::pyclass(frozen, eq, from_py_object, module = "bimrails_gaeb")]
        #[derive(Clone, PartialEq)]
        pub struct #name(pub bimrails_gaeb::#name);

        #[pyo3::pymethods]
        impl #name {
            #(#getters)*
            #new
            #replace

            fn __repr__(&self) -> String {
                format!("{:?}", self.0)
            }
        }

        impl Bridge for bimrails_gaeb::#name {
            type Object = #name;

            fn to_python(self) -> #name {
                #name(self)
            }

            fn from_python(value: #name) -> pyo3::PyResult<Self> {
                Ok(value.0)
            }
        }
    }
}

fn constructor(item: &ItemStruct) -> TokenStream {
    let name = &item.ident;
    let signature = item.fields.iter().map(parameter);
    let fields = item.fields.iter().map(|f| &f.ident);
    let types = item.fields.iter().map(|f| &f.ty);
    let python: Vec<_> = item.fields.iter().map(python_name).collect();
    quote! {
        #[new]
        #[pyo3(signature = (*, #(#signature),*))]
        #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
        fn new(#(#python: <#types as Bridge>::Object),*) -> pyo3::PyResult<Self> {
            Ok(Self(bimrails_gaeb::#name {
                #(#fields: Bridge::from_python(#python)?),*
            }))
        }
    }
}

fn replace(item: &ItemStruct) -> TokenStream {
    let fields = item.fields.iter().map(|f| &f.ident);
    let python = item.fields.iter().map(python_name);
    quote! {
        /// Returns a copy with changed fields, as `copy.replace` does.
        #[pyo3(signature = (**changes))]
        fn __replace__(
            &self,
            changes: Option<pyo3::Bound<'_, pyo3::types::PyDict>>,
        ) -> pyo3::PyResult<Self> {
            let changes = Changes(changes);
            let mut copy = self.0.clone();
            #(changes.apply(stringify!(#python), &mut copy.#fields)?;)*
            changes.finish()?;
            Ok(Self(copy))
        }
    }
}

fn getter(field: &Field) -> TokenStream {
    let (name, python, ty) = (&field.ident, python_name(field), &field.ty);
    let docs = docs(&field.attrs);
    quote! {
        #(#docs)*
        #[getter]
        fn #python(&self) -> <#ty as Bridge>::Object {
            self.0.#name.clone().to_python()
        }
    }
}

/// The parameter of the constructor; what may be missing has a default.
fn parameter(field: &Field) -> TokenStream {
    let name = python_name(field);
    let ty = &field.ty;
    match quote!(#ty).to_string().split(' ').next() {
        Some("Option") => quote!(#name = None),
        Some("Vec") => quote!(#name = Tuple::default()),
        Some(array) if array.starts_with('[') => quote!(#name = Tuple::default()),
        _ => quote!(#name),
    }
}

/// The name of a field; a keyword of Python gets an underscore, as PEP 8 says.
fn python_name(field: &Field) -> Option<Ident> {
    field.ident.as_ref().map(|name| {
        if name == "class" || name == "from" {
            format_ident!("{name}_")
        } else {
            name.clone()
        }
    })
}

/// An enum of its own, with the classes as content.
fn enumeration(item: &ItemEnum) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let is_plain = item.variants.iter().all(|v| v.fields == Fields::Unit);
    let class = if is_plain {
        quote! {
            #[pyo3::pyclass(frozen, eq, hash, from_py_object, module = "bimrails_gaeb")]
            #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        }
    } else {
        quote! {
            #[pyo3::pyclass(frozen, eq, from_py_object, module = "bimrails_gaeb")]
            #[derive(Clone, PartialEq)]
        }
    };
    // `PyO3` gives a plain enum a `repr`.
    let repr = (!is_plain).then(|| enum_repr(name));
    let arms = item.variants.iter().map(|v| variant(name, v, is_plain));
    let (variants, conversions): (Vec<_>, Vec<_>) = arms.unzip();
    let (to_python, from_python): (Vec<_>, Vec<_>) = conversions.into_iter().unzip();
    quote! {
        #(#docs)*
        #class
        pub enum #name { #(#variants),* }

        #repr

        impl Bridge for bimrails_gaeb::#name {
            type Object = #name;

            fn to_python(self) -> #name {
                match self { #(#to_python),* }
            }

            fn from_python(value: #name) -> pyo3::PyResult<Self> {
                Ok(match value { #(#from_python),* })
            }
        }
    }
}

/// The variant for Python, and the arms that convert it to Python and back.
fn variant(name: &Ident, item: &Variant, is_plain: bool) -> (TokenStream, Arms) {
    let (ident, docs) = (&item.ident, docs(&item.attrs));
    if let Some(content) = item.fields.iter().next() {
        let ty = &content.ty;
        // In Python the content is a class of this crate, and a list a tuple.
        let ty = quote!(#ty).to_string().replace("Vec <", "Tuple <");
        let ty: Option<Type> = syn::parse_str(&ty).ok();
        return (
            quote!(#(#docs)* #ident(#ty)),
            (
                quote!(Self::#ident(value) => #name::#ident(value.to_python())),
                quote!(#name::#ident(value) => Self::#ident(Bridge::from_python(value)?)),
            ),
        );
    }
    // PyO3 allows no unit variants besides variants with content.
    let empty = (!is_plain).then(|| quote!(()));
    (
        quote!(#(#docs)* #ident #empty),
        (
            quote!(Self::#ident => #name::#ident #empty),
            quote!(#name::#ident #empty => Self::#ident),
        ),
    )
}

fn enum_repr(name: &Ident) -> TokenStream {
    quote! {
        #[pyo3::pymethods]
        impl #name {
            fn __repr__(&self) -> pyo3::PyResult<String> {
                let value: bimrails_gaeb::#name = Bridge::from_python(self.clone())?;
                Ok(format!("{value:?}"))
            }
        }
    }
}

fn value_list(name: &Ident) -> TokenStream {
    quote! {
        impl Bridge for bimrails_gaeb::#name {
            type Object = String;

            fn to_python(self) -> String {
                self.code().to_owned()
            }

            fn from_python(value: String) -> pyo3::PyResult<Self> {
                value.parse().map_err(error)
            }
        }
    }
}

/// Whether the variants stand for texts of the XML.
fn is_value_list(item: &ItemEnum) -> bool {
    let attributes = item.variants.iter().flat_map(|v| &v.attrs);
    let mut texts = attributes.filter_map(|a| a.meta.require_list().ok());
    texts.any(|a| a.path.is_ident("gaeb") && a.tokens.to_string().starts_with("value"))
}

fn docs(attributes: &[Attribute]) -> Vec<&Attribute> {
    let docs = attributes.iter().filter(|a| a.path().is_ident("doc"));
    docs.collect()
}
