//! Generates the Python classes from the source of the Rust model, so that no
//! wrappers have to be written by hand.
//!
//! | Rust | Python |
//! |---|---|
//! | struct | immutable class with keyword arguments and `__replace__` |
//! | enum with content | class with a subclass for each variant |
//! | value list | `str`; the documentation of a field names the texts of its list |
//! | value list with the annotation `names` | `Literal` with the names |
//!
//! It also generates the module with all classes, `functions`, which selects the
//! type of the model that belongs to a class, and the methods `create_…` of `WorkPackage`.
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
    Attribute, Expr, Field, FnArg, Ident, ImplItem, ImplItemFn, Item, ItemEnum, ItemStruct, Lit,
    LitStr, Meta, Token, Type, Visibility,
};

const LIBRARY: &str = "../../crates/bimrails-gaeb/src";

/// All enums by name. Those that are value lists have texts for the documentation.
type Enums = HashMap<String, Vec<String>>;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={LIBRARY}");
    let library = Path::new(LIBRARY);
    let mut paths = vec![library.join("model.rs")];
    for entry in fs::read_dir(library.join("model"))? {
        paths.push(entry?.path());
    }
    paths.sort();
    let mut items = Vec::new();
    for path in paths {
        items.extend(items_of(&path)?);
    }
    let enums = items.iter().filter_map(|item| match item {
        Item::Enum(item) => Some((item.ident.to_string(), texts(item))),
        _ => None,
    });
    let enums: Enums = enums.collect();
    let (mut code, parts) = classes(&items, &enums);
    // These are results. No part of a document has them.
    let results = items_of(&library.join("package/comparison.rs"))?;
    let (results_code, results) = classes(&results, &enums);
    code.extend(results_code);
    for item in items_of(&library.join("notices.rs"))? {
        if let Item::Enum(item) = item {
            code.extend(names_of(&item));
        }
    }
    code.extend(module(&parts, &results));
    code.extend(functions(&parts));
    let package = syn::parse_file(&fs::read_to_string(library.join("package.rs"))?)?;
    code.extend(package_methods(&package.items));
    let path = Path::new(&env::var("OUT_DIR")?).join("model.rs");
    fs::write(path, code.to_string())?;
    Ok(())
}

/// The public types in a file.
fn items_of(path: &Path) -> Result<Vec<Item>, Box<dyn Error>> {
    let mut items = syn::parse_file(&fs::read_to_string(path)?)?.items;
    items.retain(|item| match item {
        Item::Struct(ItemStruct { vis, .. }) | Item::Enum(ItemEnum { vis, .. }) => {
            matches!(vis, Visibility::Public(_))
        }
        _ => false,
    });
    Ok(items)
}

/// Generates the classes, and returns the names of their types.
fn classes<'a>(items: &'a [Item], enums: &Enums) -> (TokenStream, Vec<&'a Ident>) {
    let (mut code, mut names) = (TokenStream::new(), Vec::new());
    for item in items {
        let (name, class) = match item {
            Item::Struct(item) => (&item.ident, structure(item, enums)),
            Item::Enum(item) if is_choice(item) => (&item.ident, choice(item)),
            Item::Enum(item) => {
                code.extend(value_list(item));
                continue;
            }
            _ => continue,
        };
        code.extend(class);
        names.push(name);
    }
    (code, names)
}

/// Generates a class that wraps a struct. Calculated fields are read-only, and the
/// constructor does not take them. Without the annotations of the model, no field can be set.
fn structure(item: &ItemStruct, enums: &Enums) -> TokenStream {
    let (name, docs) = (&item.ident, docs(&item.attrs));
    let (class, python) = (format_ident!("Py{name}"), name.to_string());
    let getters = item.fields.iter().map(|f| getter(f, enums));
    let is_part = item
        .attrs
        .iter()
        .any(|a| a.path().is_ident("derive") && a.to_token_stream().to_string().contains("Gaeb"));
    let given = (item.fields.iter()).filter(|f| is_part && !is_computed(&f.ty));
    let given: Vec<_> = given.collect();
    let fields: Vec<_> = given.iter().map(|f| &f.ident).collect();
    let types: Vec<_> = given.iter().map(|f| &f.ty).collect();
    let names: Vec<_> = given.iter().filter_map(|f| python_name(f)).collect();
    let all_names: Vec<_> = item.fields.iter().filter_map(python_name).collect();
    let methods = methods(&all_names, &names);
    let defaults = given.iter().map(|f| default(&f.ty));
    // A document is shared, because a work package also holds it.
    let (content, take, empty) = if name == "Document" {
        (
            quote!(Arc<#name>),
            quote!(Arc::unwrap_or_clone(value.0)),
            quote!(#name::new(version.0, kind.0)),
        )
    } else {
        (quote!(#name), quote!(value.0), quote!(#name::default()))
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
                Ok(Self(object.into()))
            }

            /// Returns a copy with changed fields, as `copy.replace` does.
            #[pyo3(signature = (*, #(#names = Replacement::None),*))]
            #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
            fn __replace__(
                &self,
                #(#names: Replacement<<#types as Bridge>::Object>),*
            ) -> PyResult<Self> {
                let mut object = #name::clone(&self.0);
                #(#names.put(&mut object.#fields)?;)*
                edit(&mut object, |_: &mut #name| {});
                Ok(Self(object.into()))
            }
        }
    });
    quote! {
        #docs
        #[pyclass(frozen, eq, from_py_object, name = #python, module = "bimrails_gaeb")]
        #[derive(Clone, PartialEq)]
        pub struct #class(pub #content);

        #[pymethods]
        impl #class {
            #(#getters)*
            #new
            #methods
        }

        impl Bridge for #name {
            type Object = #class;

            fn to_python(self) -> #class {
                #class(self.into())
            }

            fn from_python(value: #class) -> PyResult<Self> {
                Ok(#take)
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
        #docs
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
        "String" | "Version" | "DocumentKind" => None,
        _ => Some(quote!(= <#ty as Default>::default().to_python())),
    }
}

/// Converts a value list, which is a `str` in Python and has no class.
fn value_list(item: &ItemEnum) -> TokenStream {
    let name = &item.ident;
    if has_names(item) {
        return names_of(item);
    }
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

/// Converts a value list with names of its own.
fn names_of(item: &ItemEnum) -> TokenStream {
    let name = &item.ident;
    let variants = item.variants.iter().map(|variant| &variant.ident);
    quote!(named!(#name: #(#variants)*);)
}

/// Whether the API gives the values names of its own. The type in Python lists them.
fn has_names(item: &ItemEnum) -> bool {
    options(&item.attrs).any(|option| option.path().is_ident("names"))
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
            variants.push(quote!(#docs #ident { value: <#ty as Bridge>::Object }));
            to_python.push(quote!(#name::#ident(value) => #class::#ident {
                value: value.to_python(),
            }));
            from_python.push(quote!(#class::#ident { value } => {
                Self::#ident(Bridge::from_python(value)?)
            }));
        } else {
            // PyO3 does not allow unit variants next to variants with content.
            variants.push(quote!(#docs #ident {}));
            to_python.push(quote!(#name::#ident => #class::#ident {}));
            from_python.push(quote!(#class::#ident {} => Self::#ident));
        }
    }
    quote! {
        #docs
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

/// Generates the module.
fn module(parts: &[&Ident], results: &[&Ident]) -> TokenStream {
    let classes = parts.iter().chain(results);
    let classes = classes.map(|name| format_ident!("Py{name}"));
    quote! {
        /// Native extension module `bimrails_gaeb._core`.
        #[pymodule]
        mod _core {
            #[pymodule_export]
            use super::{#(#classes),*};
            #[pymodule_export]
            use crate::document::PyNotice;
            #[pymodule_export]
            use crate::functions::{edit, find_all};
            #[pymodule_export]
            use crate::package::PyWorkPackage;
        }
    }
}

/// Generates `functions`, which returns those for the class of the model that `is` accepts.
/// `kind` is for the error if there is none.
fn functions(parts: &[&Ident]) -> TokenStream {
    let classes = parts.iter().map(|name| format_ident!("Py{name}"));
    quote! {
        pub fn functions<'py>(
            kind: &Bound<'py, PyType>,
            is: impl Fn(&Bound<'py, PyType>) -> bool,
        ) -> PyResult<Functions<'py>> {
            let py = kind.py();
            let all = [#((py.get_type::<#classes>(), Functions::of::<#parts>())),*];
            let found = all.into_iter().find(|(class, _)| is(class));
            found.map(|(_, functions)| functions).ok_or_else(|| {
                PyTypeError::new_err(format!("{kind} is no class of the model, or only a variant of one"))
            })
        }
    }
}

/// Generates the methods of the class `WorkPackage` that create a document.
fn package_methods(items: &[Item]) -> TokenStream {
    let items = items.iter().filter_map(|item| match item {
        Item::Impl(item) => Some(&item.items),
        _ => None,
    });
    let methods = items.flatten().filter_map(|item| match item {
        ImplItem::Fn(method) if method.sig.ident.to_string().starts_with("create_") => {
            Some(package_method(method))
        }
        _ => None,
    });
    quote! {
        #[pymethods]
        impl PyWorkPackage {
            #(#methods)*
        }
    }
}

fn package_method(method: &ImplItemFn) -> TokenStream {
    let (name, docs) = (&method.sig.ident, docs(&method.attrs));
    let mut parameters = method.sig.inputs.iter().filter_map(|input| match input {
        FnArg::Typed(input) => Some(&input.pat),
        FnArg::Receiver(_) => None,
    });
    let from = parameters.next();
    // Between the document and the version is only a list of other documents.
    let others = parameters.filter(|it| it.to_token_stream().to_string() != "version");
    let others: Vec<_> = others.collect();
    quote! {
        #docs
        #[pyo3(signature = (#from, #(#others = Tuple(Vec::new()),)* *, version = None))]
        fn #name(
            &self,
            py: Python<'_>,
            #from: &PyDocument,
            #(#others: Tuple<PyDocument>,)*
            version: Option<Name<Version>>,
        ) -> PyResult<(PyDocument, Tuple<PyNotice>)> {
            let version = version.map(|it| it.0);
            self.create(py, |package| {
                #(let #others = #others.0.iter().map(|it| &*it.0);)*
                package.#name(&#from.0, #(#others,)* version)
            })
        }
    }
}

/// Whether the variants are elements and not texts.
fn is_choice(item: &ItemEnum) -> bool {
    let mut variants = item.variants.iter();
    variants.any(|variant| option(&variant.attrs, "path").is_some())
}

/// The texts of a value list. A choice has none, and names are part of the type.
fn texts(item: &ItemEnum) -> Vec<String> {
    if has_names(item) {
        return Vec::new();
    }
    let variants = item.variants.iter();
    let texts = variants.filter_map(|v| option(&v.attrs, "value"));
    texts.collect()
}

/// The text of an option in `#[gaeb(name = "…")]`. If it depends on the place, as in
/// `@file: jpeg | image/jpeg`, this is the last one.
fn option(attributes: &[Attribute], name: &str) -> Option<String> {
    let option = options(attributes).find(|option| option.path().is_ident(name))?;
    let value = &option.require_name_value().ok()?.value;
    let text = syn::parse2::<LitStr>(value.to_token_stream()).ok()?.value();
    Some(text.rsplit('|').next()?.trim().to_owned())
}

/// The options in `#[gaeb(…)]`.
fn options(attributes: &[Attribute]) -> impl Iterator<Item = Meta> {
    let gaeb = attributes.iter().filter(|a| a.path().is_ident("gaeb"));
    let options = gaeb.filter_map(|attribute| {
        let options = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        options.ok()
    });
    options.flatten()
}

/// The documentation as Python has it: without links and examples in Rust, and with the
/// errors in a section `Raises`.
fn docs(attributes: &[Attribute]) -> Option<TokenStream> {
    let docs = attributes.iter().filter(|a| a.path().is_ident("doc"));
    let lines = docs.filter_map(|a| match &a.meta.require_name_value().ok()?.value {
        Expr::Lit(text) => match &text.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    });
    let lines: Vec<_> = lines.collect();
    if lines.is_empty() {
        return None;
    }
    let text = lines.join("\n");
    let sections = text.split("\n\n # ").filter_map(|section| {
        if section.starts_with("Examples") {
            return None;
        }
        let Some(errors) = section.strip_prefix("Errors\n\n") else {
            return Some(section.to_owned());
        };
        let errors = errors.trim();
        // "If the version …" is a sentence of its own in this section.
        let errors = match errors.strip_prefix("If the ") {
            Some(errors) => format!("The {errors}"),
            None => errors
                .strip_prefix("If a ")
                .map_or_else(|| errors.to_owned(), |it| format!("A {it}")),
        };
        Some(format!(
            " Raises:\n     Error: {}",
            errors.replace('\n', "\n        ")
        ))
    });
    let text = without_links(&sections.collect::<Vec<_>>().join("\n\n"));
    let lines = text.split('\n');
    Some(quote!(#(#[doc = #lines])*))
}

/// Replaces links by their texts, e.g. `[Document::notices]` by `Document.notices`.
fn without_links(text: &str) -> String {
    let mut parts = text.split('[');
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.split_once(']') {
            Some((label, rest)) if label.starts_with('`') || rest.starts_with('(') => {
                result += &label.replace("::", ".");
                let target = rest.strip_prefix('(').and_then(|rest| rest.split_once(')'));
                result += target.map_or(rest, |(_, rest)| rest);
            }
            _ => {
                result.push('[');
                result += part;
            }
        }
    }
    result
}
