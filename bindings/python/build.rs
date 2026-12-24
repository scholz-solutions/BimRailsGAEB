//! Generates the Python classes from the source of the Rust model, so that no
//! wrappers have to be written by hand.
//!
//! | Rust | Python |
//! |---|---|
//! | struct | immutable class with keyword arguments and `__replace__` |
//! | enum with content | class with a subclass for each variant |
//! | enum with `#[gaeb(value)]` | `str`, the text in the XML |
//! | other enum | enum class |
//!
//! It also generates `edit` and `find`, which select the type of the model that
//! belongs to a Python class.
//!
//! The wrapper of `Item` is called `PyItem` in Rust and `Item` in Python. The
//! trait `Bridge` in `src/bridge.rs` defines the Python type of each field and
//! converts the values.

#![expect(
    clippy::cognitive_complexity,
    reason = "counts the code that `quote!` expands to, not the templates"
)]

use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Field, Fields, GenericArgument, Ident, Item, ItemEnum, ItemStruct, Meta,
    PathArguments, Token, Type, Visibility,
};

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
    let mut with_default = HashSet::new();
    for item in &items {
        if let Item::Struct(item) = item
            && has_default(item)?
        {
            with_default.insert(item.ident.clone());
        }
    }
    let (mut code, mut parts) = (String::new(), Vec::new());
    for item in items {
        let class = match &item {
            Item::Struct(ItemStruct { vis, .. }) | Item::Enum(ItemEnum { vis, .. })
                if !matches!(vis, Visibility::Public(_)) =>
            {
                continue;
            }
            Item::Struct(item) => {
                parts.push(item.ident.clone());
                structure(item, &with_default)
            }
            Item::Enum(item) if is_value_list(item)? => value_list(item),
            Item::Enum(item) => {
                if !is_plain(item) {
                    parts.push(item.ident.clone());
                }
                enumeration(item)
            }
            _ => continue,
        };
        code += &class.to_string();
    }
    code += &edit(&parts).to_string();
    fs::write(Path::new(&env::var("OUT_DIR")?).join("model.rs"), code)?;
    Ok(())
}

/// Generates a class that wraps a struct of the model. Calculated fields are
/// read-only; the constructor and `__replace__` of the document calculate them.
fn structure(item: &ItemStruct, with_default: &HashSet<Ident>) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let getters = item.fields.iter().map(getter);
    let (computed, given): (Vec<_>, Vec<_>) =
        item.fields.iter().partition(|f| computed(&f.ty).is_some());
    let computed = computed.iter().map(|f| &f.ident);
    let fields: Vec<_> = given.iter().map(|f| &f.ident).collect();
    let types: Vec<_> = given.iter().map(|f| &f.ty).collect();
    let names: Vec<_> = given.iter().map(|f| python_name(f)).collect();
    let defaults = given.iter().map(|f| default(f, with_default));
    let calculate = (name == "Document").then(|| quote!(value.calculate();));
    // A struct with only calculated fields gets no constructor.
    let new = (!given.is_empty()).then(|| {
        quote! {
            #[new]
            #[pyo3(signature = (*, #(#names #defaults),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn new(#(#names: <#types as Bridge>::Object),*) -> PyResult<Self> {
                #[allow(unused_mut, reason = "not all are calculated")]
                let mut value = #name {
                    #(#fields: Bridge::from_python(#names)?,)*
                    #(#computed: bimrails_gaeb::Computed::default(),)*
                };
                #calculate
                Ok(Self(value))
            }

            /// Returns a copy with changed fields, as `copy.replace` does.
            #[pyo3(signature = (**changes))]
            fn __replace__(&self, changes: Option<Bound<'_, PyDict>>) -> PyResult<Self> {
                let changes = Changes(changes);
                let mut value = self.0.clone();
                #(changes.apply(stringify!(#names), &mut value.#fields)?;)*
                changes.finish()?;
                #calculate
                Ok(Self(value))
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

            fn __repr__(&self) -> String {
                format!("{:?}", self.0)
            }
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

/// The name of a field in Python. Keywords get a trailing underscore, as in PEP
/// 8.
fn python_name(field: &Field) -> Option<Ident> {
    let name = field.ident.as_ref()?;
    Some(match name.to_string().as_str() {
        keyword @ ("class" | "from") => format_ident!("{keyword}_"),
        _ => name.clone(),
    })
}

fn getter(field: &Field) -> TokenStream {
    let (name, python, docs) = (&field.ident, python_name(field), docs(&field.attrs));
    let (ty, value) = match computed(&field.ty) {
        Some(inner) => (inner, quote!(self.0.#name.clone().into_inner())),
        None => (&field.ty, quote!(self.0.#name.clone())),
    };
    quote! {
        #(#docs)*
        #[getter]
        fn #python(&self) -> <#ty as Bridge>::Object {
            #value.to_python()
        }
    }
}

/// The type in `Computed<…>`.
fn computed(ty: &Type) -> Option<&Type> {
    let Type::Path(ty) = ty else { return None };
    let last = ty.path.segments.last()?;
    match &last.arguments {
        PathArguments::AngleBracketed(arguments) if last.ident == "Computed" => {
            arguments.args.iter().find_map(|argument| match argument {
                GenericArgument::Type(ty) => Some(ty),
                _ => None,
            })
        }
        _ => None,
    }
}

/// The default value of a constructor parameter, if the field may be missing.
fn default(field: &Field, with_default: &HashSet<Ident>) -> Option<TokenStream> {
    match &field.ty {
        Type::Array(_) => Some(quote!(= Tuple::default())),
        Type::Path(ty) => match &ty.path.segments.last()?.ident {
            name if name == "Option" => Some(quote!(= None)),
            name if name == "Vec" => Some(quote!(= Tuple::default())),
            name if with_default.contains(name) => {
                Some(quote!(= <#name as Default>::default().to_python()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether the struct derives `Default`.
fn has_default(item: &ItemStruct) -> syn::Result<bool> {
    for attribute in item.attrs.iter().filter(|a| a.path().is_ident("derive")) {
        let derives =
            attribute.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)?;
        if derives.iter().any(|derive| derive.is_ident("Default")) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Converts a value list, which is a `str` in Python and has no class.
fn value_list(item: &ItemEnum) -> TokenStream {
    let name = &item.ident;
    quote! {
        impl Bridge for #name {
            type Object = String;

            fn to_python(self) -> String {
                self.code().to_owned()
            }

            fn from_python(value: String) -> PyResult<Self> {
                value.parse().map_err(error)
            }
        }
    }
}

/// Generates an enum with the same variants.
fn enumeration(item: &ItemEnum) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let is_plain = is_plain(item);
    let (mut variants, mut to_python, mut from_python) = (Vec::new(), Vec::new(), Vec::new());
    for variant in &item.variants {
        let (ident, docs) = (&variant.ident, self::docs(&variant.attrs));
        if let Some(Field { ty, .. }) = variant.fields.iter().next() {
            variants.push(quote!(#(#docs)* #ident(<#ty as Bridge>::Object)));
            to_python.push(quote!(#name::#ident(value) => Self::Object::#ident(value.to_python())));
            from_python.push(quote!(#class::#ident(value) => {
                Self::#ident(Bridge::from_python(value)?)
            }));
        } else {
            // PyO3 does not allow unit variants next to variants with content.
            let empty = (!is_plain).then(|| quote!(()));
            variants.push(quote!(#(#docs)* #ident #empty));
            to_python.push(quote!(#name::#ident => Self::Object::#ident #empty));
            from_python.push(quote!(#class::#ident #empty => Self::#ident));
        }
    }
    let (options, derives, repr) = if is_plain {
        (quote!(hash,), quote!(Copy, Eq, Hash,), None)
    } else {
        let repr = quote! {
            #[pymethods]
            impl #class {
                fn __repr__(&self) -> PyResult<String> {
                    #name::from_python(self.clone()).map(|value| format!("{value:?}"))
                }
            }
        };
        (quote!(), quote!(), Some(repr))
    };
    quote! {
        #(#docs)*
        #[pyclass(frozen, eq, #options from_py_object, name = #python, module = "bimrails_gaeb")]
        #[derive(Clone, #derives PartialEq)]
        pub enum #class { #(#variants),* }

        #repr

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

/// Generates `edit` and `find`, which take a Python class and work on the
/// values of the matching type.
fn edit(parts: &[Ident]) -> TokenStream {
    let classes: Vec<_> = parts.iter().map(|name| format_ident!("Py{name}")).collect();
    quote! {
        pub fn edit<'py>(
            document: &mut Document,
            kind: &Bound<'py, PyType>,
            change: &Bound<'py, PyAny>,
        ) -> PyResult<()> {
            type Edit<'py> = fn(&mut Document, &Bound<'py, PyAny>) -> PyResult<()>;
            let py = kind.py();
            let edits = [#((py.get_type::<#classes>(), edit_values::<#parts> as Edit<'py>)),*];
            of_class(&edits, kind)?(document, change)
        }

        pub fn find<'py>(
            document: &Document,
            kind: &Bound<'py, PyType>,
        ) -> PyResult<Bound<'py, PyTuple>> {
            type Find<'py> = fn(Python<'py>, &Document) -> PyResult<Bound<'py, PyTuple>>;
            let py = kind.py();
            let finds = [#((py.get_type::<#classes>(), find_values::<#parts> as Find<'py>)),*];
            of_class(&finds, kind)?(py, document)
        }
    }
}

/// Whether no variant has content.
fn is_plain(item: &ItemEnum) -> bool {
    item.variants.iter().all(|v| v.fields == Fields::Unit)
}

/// Whether the variants stand for texts of the XML: `#[gaeb(value = "…")]`.
fn is_value_list(item: &ItemEnum) -> syn::Result<bool> {
    for attribute in item.variants.iter().flat_map(|v| &v.attrs) {
        if attribute.path().is_ident("gaeb") {
            let options =
                attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
            if options.iter().any(|option| option.path().is_ident("value")) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn docs(attributes: &[Attribute]) -> Vec<&Attribute> {
    let docs = attributes.iter().filter(|a| a.path().is_ident("doc"));
    docs.collect()
}
