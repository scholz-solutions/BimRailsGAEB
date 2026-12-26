//! `#[derive(Gaeb)]`, which connects a type of the model with GAEB XML through
//! its `#[gaeb(...)]` annotations.
//!
//! The derive turns the annotations into two static tables. The library
//! interprets them for the version and phase of a document:
//!
//! - `crate::rules::Member` holds what the annotations say about the meaning.
//!   Together with `crate::node` it gives access to the values of the model.
//! - `crate::xml::binding::Binding` holds where the values are located in the
//!   XML. Reading and writing use it.
//!
//! The annotations are documented at the fields of `annotations::Container`,
//! `annotations::Field` and `annotations::Variant`, and the syntax of
//! conditions in `condition`.
//!
//! What a type stands for depends on its annotations:
//!
//! | Type | Meaning |
//! |---|---|
//! | struct | an element, or a part of one |
//! | enum with `path` | a choice of elements |
//! | enum with `path` ending in `*` | a choice of contents of one element |
//! | enum with `value` | a value list; `other` takes any other text |
//! | enum with `texts` | a value list whose texts are spread over several `elements` |

mod annotations;
mod condition;

use annotations::{Container, Entry, Field, Variant, spaced, words};
use darling::FromDeriveInput;
use darling::ast::Data;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Result};

/// Implements reading, writing and editing based on the `#[gaeb(...)]`
/// annotations.
#[proc_macro_derive(Gaeb, attributes(gaeb))]
pub fn derive_gaeb(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    let container = Container::from_derive_input(&input).map_err(syn::Error::from);
    container
        .and_then(|container| expand(&container))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(container: &Container) -> Result<TokenStream> {
    let name = &container.ident;
    let implementation = match &container.data {
        Data::Struct(fields) => {
            let structure = structure(container, &fields.fields)?;
            let root = root(container)?;
            Ok(quote!(#structure #root))
        }
        Data::Enum(variants) if variants.iter().all(|v| v.content().is_some()) => {
            contents(container, variants)
        }
        Data::Enum(variants) if variants.iter().any(|v| v.path.is_some()) => {
            choice(container, variants)
        }
        Data::Enum(variants) => value_list(container, variants),
    }?;
    Ok(quote! {
        #implementation

        impl crate::node::Part for #name {}
    })
}

/// The root element and namespace of a type that is a whole document.
fn root(container: &Container) -> Result<Option<TokenStream>> {
    let (name, Some(root)) = (&container.ident, &container.root) else {
        return Ok(None);
    };
    let namespace = container.namespace();
    let namespace = namespace.map_err(|e| syn::Error::new(name.span(), e))?;
    Ok(Some(quote! {
        impl #name {
            /// The name of the root element.
            pub(crate) const ELEMENT: &'static str = #root;
            /// The namespace. `{version}` and `{phase}` stand for their
            /// numbers.
            pub(crate) const NAMESPACE: crate::rules::Valued<&'static str> = #namespace;
        }
    }))
}

/// The tables of a type.
fn tables(name: &Ident, entries: &[Entry]) -> TokenStream {
    let members = entries.iter().map(|entry| &entry.member);
    let bindings = entries.iter().map(|entry| &entry.binding);
    let index = 0..entries.len();
    quote! {
        impl #name {
            /// What the annotations say about the fields or variants.
            const MEMBERS: &'static [crate::rules::Member] = &[#(#members),*];
            /// Where their values are located in the XML.
            const BINDINGS: &'static [crate::xml::binding::Binding] = &[
                #(crate::xml::binding::Binding {
                    member: &Self::MEMBERS[#index],
                    #bindings
                }),*
            ];
        }

        impl crate::xml::binding::Bindings for #name {
            const BINDINGS: &'static [crate::xml::binding::Binding] = Self::BINDINGS;
        }
    }
}

/// Implements reading from `element` and writing into it with these bodies.
fn read_and_write(name: &Ident, read: &TokenStream, write: &TokenStream) -> TokenStream {
    quote! {
        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                #read
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                #write
            }
        }
    }
}

fn structure(container: &Container, fields: &[Field]) -> Result<TokenStream> {
    let name = &container.ident;
    let idents: Vec<_> = fields.iter().filter_map(|f| f.ident.as_ref()).collect();
    let names: Vec<String> = idents.iter().map(ToString::to_string).collect();
    let entries = fields.iter().map(|f| f.entry(container, &names));
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let index: Vec<_> = (0..fields.len()).collect();
    let xml = read_and_write(
        name,
        &quote! {
            Ok(Self {
                #(#idents: crate::xml::read::ReadField::read_field(
                    &Self::BINDINGS[#index], element, cx,
                )?,)*
            })
        },
        &quote! {
            crate::xml::write::write_struct(Self::BINDINGS, &[#(&self.#idents),*], element, cx)
        },
    );
    Ok(quote! {
        #tables

        #xml

        impl crate::node::Node for #name {
            fn parts(&self) -> Vec<(&'static crate::rules::Member, &dyn crate::node::Slot)> {
                vec![#((&Self::MEMBERS[#index], &self.#idents)),*]
            }

            fn parts_mut(
                &mut self,
            ) -> Vec<(&'static crate::rules::Member, &mut dyn crate::node::Slot)> {
                vec![#((&Self::MEMBERS[#index], &mut self.#idents)),*]
            }
        }
    })
}

/// The tables of a choice and its implementation of `Node`.
fn choice_parts(container: &Container, variants: &[Variant]) -> Result<TokenStream> {
    let name = &container.ident;
    let names: Vec<_> = variants.iter().map(|v| v.ident.to_string()).collect();
    let entries = variants.iter().map(|v| v.entry(container, &names));
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let (mut members, mut parts, mut parts_mut) = (Vec::new(), Vec::new(), Vec::new());
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        let member = quote!(&Self::MEMBERS[#i]);
        if variant.ty().is_some() {
            // `Node` is about the value in the box, not the box.
            let unboxed = variant.is_boxed().then(|| quote!(*));
            parts.push(quote!(Self::#ident(value) => vec![(#member, &*#unboxed value)]));
            parts_mut.push(quote!(Self::#ident(value) => vec![(#member, &mut *#unboxed value)]));
        } else {
            parts.push(quote!(Self::#ident => Vec::new()));
            parts_mut.push(quote!(Self::#ident => Vec::new()));
        }
        members.push(quote!(Self::#ident { .. } => #member));
    }
    Ok(quote! {
        #tables

        impl crate::node::Node for #name {
            fn variant(&self) -> Option<&'static crate::rules::Member> {
                Some(match self {
                    #(#members,)*
                })
            }

            fn parts(&self) -> Vec<(&'static crate::rules::Member, &dyn crate::node::Slot)> {
                match self {
                    #(#parts,)*
                }
            }

            fn parts_mut(
                &mut self,
            ) -> Vec<(&'static crate::rules::Member, &mut dyn crate::node::Slot)> {
                match self {
                    #(#parts_mut,)*
                }
            }
        }
    })
}

fn choice(container: &Container, variants: &[Variant]) -> Result<TokenStream> {
    let (name, node) = (&container.ident, choice_parts(container, variants)?);
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        let (read, pattern, value) = if variant.ty().is_some() {
            let read = quote!(crate::xml::read::read_variant(&Self::BINDINGS[#i], element, cx));
            (
                quote!(#read.map(Self::#ident)),
                quote!(Self::#ident(value)),
                quote!(value),
            )
        } else {
            (quote!(Ok(Self::#ident)), quote!(Self::#ident), quote!(&()))
        };
        reads.push(quote!(Some(#i) => #read));
        writes.push(quote!(#pattern => {
            crate::xml::write::write_variant(&Self::BINDINGS[#i], #value, element, cx)
        }));
    }
    let xml = read_and_write(
        name,
        &quote! {
            match crate::xml::binding::variant(Self::BINDINGS, element, cx) {
                #(#reads,)*
                _ => Err(crate::Error::new(&*element.name, "not known here")),
            }
        },
        &quote! {
            match self {
                #(#writes)*
            }
        },
    );
    Ok(quote!(#node #xml))
}

/// Implements reading and writing for an enum whose variants all hold a list of
/// the same type. When reading, the last variant found in the element gets the
/// values of all variants, so that none is lost.
fn contents(container: &Container, variants: &[Variant]) -> Result<TokenStream> {
    let (name, node) = (&container.ident, choice_parts(container, variants)?);
    let idents: Vec<_> = variants.iter().map(|variant| &variant.ident).collect();
    let index: Vec<_> = (0..variants.len()).collect();
    let xml = read_and_write(
        name,
        &quote! {
            let mut values = Vec::new();
            #(values.extend(<Vec<_> as crate::xml::read::ReadField>::read_field(
                &Self::BINDINGS[#index], element, cx,
            )?);)*
            match Self::BINDINGS.iter().rposition(|binding| binding.is_in(element, cx)) {
                #(Some(#index) => Ok(Self::#idents(values)),)*
                _ => Err(crate::Error::new(&*element.name, "not known here")),
            }
        },
        &quote! {
            match self {
                #(Self::#idents(values) => crate::xml::write::write_struct(
                    &Self::BINDINGS[#index..=#index], &[values], element, cx,
                ),)*
            }
        },
    );
    Ok(quote!(#node #xml))
}

fn value_list(container: &Container, variants: &[Variant]) -> Result<TokenStream> {
    let (name, elements) = (&container.ident, container.elements.as_deref());
    let has_names = container.names.is_present();
    let (mut codes, mut conditions, mut substitutes) = (Vec::new(), Vec::new(), Vec::new());
    let (mut values, mut writes, mut options) = (Vec::new(), Vec::new(), Vec::new());
    let mut code_type = quote!(&'static str);
    let mut other = None;
    for variant in variants {
        let (ident, allowed) = (&variant.ident, variant.allowed()?);
        conditions.push(quote!(Self::#ident { .. } => #allowed));
        match (variant.texts_by_place()?, &variant.other) {
            (Some((rule, texts)), None) => {
                let code = texts.last();
                codes.push(quote!(Self::#ident => #code));
                options.push(quote!((#allowed, #code)));
                writes.push(quote!(Self::#ident => {
                    const TEXTS: crate::rules::Valued<&'static str> = #rule;
                    crate::rules::value(TEXTS, cx).unwrap_or_default()
                }));
                let texts = texts.into_iter().chain(variant.alias.clone());
                values.extend(texts.map(|text| (text, ident)));
            }
            (None, Some(_)) => {
                // This text comes from the document, so it is not `'static`.
                code_type = quote!(&str);
                codes.push(quote!(Self::#ident(text) => text));
                writes.push(quote!(Self::#ident(text) => text));
                other = Some(quote!(Ok(Self::#ident(text.to_owned()))));
            }
            _ => {
                let message = "expected `path`, `value`, `texts` or `other`";
                return Err(syn::Error::new(ident.span(), message));
            }
        }
        if let Some(instead) = &variant.instead {
            substitutes.push(quote!(Self::#ident { .. } => Some(Self::#instead)));
        }
    }
    let other = other.unwrap_or_else(|| {
        let known: Vec<_> = values.iter().map(|(text, _)| text.as_str()).collect();
        let reason = format!("{{text:?}} is none of {}", known.join(", "));
        let what = spaced(name);
        quote!(Err(crate::Error::new(#what, format!(#reason))))
    });
    let xml = value_xml(name, elements, has_names, values, &other, &writes);
    let public = if has_names {
        quote!(pub(crate))
    } else {
        quote!(pub)
    };
    let names = has_names.then(|| names(name, variants));
    Ok(quote! {
        impl #name {
            /// Returns the text that stands for the value in a GAEB file, e.g. `Yes`.
            #[must_use]
            #public fn code(&self) -> #code_type {
                match self {
                    #(#codes,)*
                }
            }
        }

        #names

        #xml

        impl crate::xml::binding::Bindings for #name {}

        impl crate::node::Node for #name {
            fn text(&self) -> Option<&str> {
                Some(self.code())
            }

            fn allowed(&self) -> crate::rules::Cond {
                match self {
                    #(#conditions,)*
                }
            }

            fn options(&self) -> &'static [(crate::rules::Cond, &'static str)] {
                &[#(#options),*]
            }

            fn substitute(&mut self) -> bool {
                let other = match self {
                    #(#substitutes,)*
                    _ => None,
                };
                other.map(|other| *self = other).is_some()
            }
        }
    })
}

/// The names that a value list has in the API instead of its texts.
fn names(name: &Ident, variants: &[Variant]) -> TokenStream {
    let idents: Vec<_> = variants.iter().map(|variant| &variant.ident).collect();
    let names: Vec<_> = variants.iter().map(Variant::name).collect();
    let reason = format!("{{name:?}} is none of {}", names.join(", "));
    let what = spaced(name);
    quote! {
        impl #name {
            /// Returns the name of the value, which `FromStr` reads.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    #(Self::#idents => #names,)*
                }
            }
        }

        impl std::fmt::Display for #name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.pad(self.name())
            }
        }

        impl std::str::FromStr for #name {
            type Err = crate::Error;

            fn from_str(name: &str) -> Result<Self, crate::Error> {
                match name {
                    #(#names => Ok(Self::#idents),)*
                    _ => Err(crate::Error::new(#what, format!(#reason))),
                }
            }
        }
    }
}

/// Implements reading and writing for a value list. `values` holds each text that
/// is read, with its variant, `other` the result for any other text, and `writes`
/// the text to write for each variant.
fn value_xml(
    name: &Ident,
    elements: Option<&str>,
    has_names: bool,
    values: Vec<(String, &Ident)>,
    other: &TokenStream,
    writes: &[TokenStream],
) -> TokenStream {
    let (texts, idents): (Vec<_>, Vec<_>) = values.into_iter().unzip();
    let parsed = quote! {
        match text {
            #(#texts => Ok(Self::#idents),)*
            text => #other,
        }
    };
    let write_text = quote!(crate::xml::write::write_text(element, text));
    let (from_str, read, write) = if let Some(elements) = elements {
        let elements = words(elements);
        let read = quote! {
            let values = [#((#texts, Self::#idents)),*];
            crate::xml::read::read_texts(element, #elements, &values)
        };
        let write = quote! {
            crate::xml::write::write_texts(element, #elements, text);
            Ok(())
        };
        (None, read, write)
    } else if has_names {
        let read = quote! {
            let text = element.text.trim_ascii();
            #parsed
        };
        (None, read, write_text)
    } else {
        let from_str = quote! {
            /// Parses the text that stands for the value in a GAEB file.
            impl std::str::FromStr for #name {
                type Err = crate::Error;

                fn from_str(text: &str) -> Result<Self, crate::Error> {
                    #parsed
                }
            }
        };
        let read = quote!(element.text.trim_ascii().parse());
        (Some(from_str), read, write_text)
    };
    let write = quote! {
        let text = match self {
            #(#writes,)*
        };
        #write
    };
    let xml = read_and_write(name, &read, &write);
    quote!(#from_str #xml)
}
