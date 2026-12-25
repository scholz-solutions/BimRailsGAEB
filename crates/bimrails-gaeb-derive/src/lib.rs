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

use annotations::{Container, Entry, Field, Variant, words};
use darling::{FromDeriveInput, FromField, FromVariant};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Ident, Result};

/// Implements reading, writing and editing based on the `#[gaeb(...)]`
/// annotations.
#[proc_macro_derive(Gaeb, attributes(gaeb))]
pub fn derive_gaeb(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let container = Container::from_derive_input(input)?;
    let implementation = match &input.data {
        Data::Struct(data) => {
            let fields = data.fields.iter().map(Field::from_field);
            let fields = fields.collect::<darling::Result<Vec<_>>>()?;
            let structure = structure(input, &container, &fields)?;
            let root = root(input, &container)?;
            Ok(quote!(#structure #root))
        }
        Data::Enum(data) => {
            let variants = data.variants.iter().map(Variant::from_variant);
            let variants = variants.collect::<darling::Result<Vec<_>>>()?;
            if variants.iter().all(|v| v.content().is_some()) {
                contents(input, &variants)
            } else if variants.iter().any(|v| v.path.is_some()) {
                choice(input, &variants)
            } else {
                value_list(input, &variants, container.elements.as_deref())
            }
        }
        Data::Union(_) => Err(syn::Error::new_spanned(input, "unions are not supported")),
    }?;
    Ok(quote! {
        #implementation

        impl crate::node::Sealed for #name {}

        impl crate::node::Part for #name {}
    })
}

/// The root element and namespace of a type that is a whole document.
fn root(input: &DeriveInput, container: &Container) -> Result<Option<TokenStream>> {
    let (name, Some(root)) = (&input.ident, &container.root) else {
        return Ok(None);
    };
    let namespace = container.namespace();
    let namespace = namespace.map_err(|e| syn::Error::new_spanned(input, e))?;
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

/// The tables of a type: `MEMBERS` and `Bindings`.
fn tables(name: &Ident, entries: &[Entry]) -> TokenStream {
    let members = entries.iter().map(|entry| &entry.member);
    let bindings = entries.iter().enumerate().map(|(i, entry)| {
        let binding = &entry.binding;
        quote!(crate::xml::binding::Binding {
            member: &#name::MEMBERS[#i],
            #binding
        })
    });
    quote! {
        impl #name {
            /// What the annotations say about the fields or variants.
            const MEMBERS: &'static [crate::rules::Member] = &[#(#members),*];
        }

        impl crate::xml::binding::Bindings for #name {
            fn bindings() -> &'static [crate::xml::binding::Binding] {
                const BINDINGS: &[crate::xml::binding::Binding] = &[#(#bindings),*];
                BINDINGS
            }
        }
    }
}

fn structure(input: &DeriveInput, container: &Container, fields: &[Field]) -> Result<TokenStream> {
    let name = &input.ident;
    let idents: Vec<_> = fields.iter().filter_map(|f| f.ident.as_ref()).collect();
    if idents.len() != fields.len() {
        return Err(syn::Error::new_spanned(input, "expected named fields"));
    }
    let names: Vec<String> = idents.iter().map(ToString::to_string).collect();
    let entries = fields.iter().map(|f| f.entry(container, &names));
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let index = 0..fields.len();
    Ok(quote! {
        #tables

        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                Ok(Self {
                    #(#idents: crate::xml::read::ReadField::read_field(
                        &bindings[#index], element, cx,
                    )?,)*
                })
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                crate::xml::write::write_struct(bindings, &[#(&self.#idents),*], element, cx)
            }
        }

        impl crate::node::Node for #name {
            fn parts(&self) -> Vec<&dyn crate::node::Slot> {
                vec![#(&self.#idents),*]
            }

            fn parts_mut(
                &mut self,
            ) -> Vec<(&'static crate::rules::Member, &mut dyn crate::node::Slot)> {
                let members = Self::MEMBERS;
                let fields: Vec<&mut dyn crate::node::Slot> = vec![#(&mut self.#idents),*];
                members.iter().zip(fields).collect()
            }
        }
    })
}

/// The tables of a choice and its implementation of `Node`.
fn choice_parts(name: &Ident, variants: &[Variant]) -> Result<TokenStream> {
    let entries = variants.iter().map(Variant::entry);
    let tables = tables(name, &entries.collect::<Result<Vec<_>>>()?);
    let (mut positions, mut parts, mut parts_mut) = (Vec::new(), Vec::new(), Vec::new());
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        positions.push(quote!(Self::#ident { .. } => #i));
        if variant.ty().is_some() {
            // `Node` is about the value in the box, not the box.
            let inner = variant.is_boxed().then(|| quote!(&mut **));
            let value = variant.is_boxed().then(|| quote!(&**));
            parts.push(quote!(Self::#ident(value) => vec![#value value]));
            parts_mut.push(quote!(Self::#ident(value) => vec![(&members[#i], #inner value)]));
        } else {
            parts.push(quote!(Self::#ident => Vec::new()));
            parts_mut.push(quote!(Self::#ident => Vec::new()));
        }
    }
    Ok(quote! {
        #tables

        impl crate::node::Node for #name {
            fn variant(&self) -> Option<&'static crate::rules::Member> {
                let position: usize = match self {
                    #(#positions,)*
                };
                Self::MEMBERS.get(position)
            }

            fn parts(&self) -> Vec<&dyn crate::node::Slot> {
                match self {
                    #(#parts,)*
                }
            }

            fn parts_mut(
                &mut self,
            ) -> Vec<(&'static crate::rules::Member, &mut dyn crate::node::Slot)> {
                let members = Self::MEMBERS;
                match self {
                    #(#parts_mut,)*
                }
            }
        }
    })
}

fn choice(input: &DeriveInput, variants: &[Variant]) -> Result<TokenStream> {
    let name = &input.ident;
    let node = choice_parts(name, variants)?;
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        let (read, pattern, value) = if variant.ty().is_some() {
            let read = quote!(crate::xml::read::read_variant(&bindings[#i], element, cx));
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
            crate::xml::write::write_variant(&bindings[#i], #value, element, cx)
        }));
    }
    Ok(quote! {
        #node

        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                match crate::xml::binding::variant(bindings, element, cx) {
                    #(#reads,)*
                    _ => Err(crate::Error::new(&*element.name, "not known here")),
                }
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                match self {
                    #(#writes)*
                }
            }
        }
    })
}

/// Implements reading and writing for an enum whose variants all hold a list of
/// the same type. When reading, the last variant found in the element gets the
/// values of all variants, so that none is lost.
fn contents(input: &DeriveInput, variants: &[Variant]) -> Result<TokenStream> {
    let name = &input.ident;
    let node = choice_parts(name, variants)?;
    let idents: Vec<_> = variants.iter().map(|variant| &variant.ident).collect();
    let index: Vec<_> = (0..variants.len()).collect();
    Ok(quote! {
        #node

        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                let mut values = Vec::new();
                #(values.extend(<Vec<_> as crate::xml::read::ReadField>::read_field(
                    &bindings[#index], element, cx,
                )?);)*
                match bindings.iter().rposition(|binding| binding.is_in(element, cx)) {
                    #(Some(#index) => Ok(Self::#idents(values)),)*
                    _ => Err(crate::Error::new(&*element.name, "not known here")),
                }
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let bindings = <Self as crate::xml::binding::Bindings>::bindings();
                match self {
                    #(Self::#idents(values) => crate::xml::write::write_struct(
                        &bindings[#index..=#index], &[values], element, cx,
                    ),)*
                }
            }
        }
    })
}

fn value_list(
    input: &DeriveInput,
    variants: &[Variant],
    elements: Option<&str>,
) -> Result<TokenStream> {
    let name = &input.ident;
    let (mut codes, mut conditions) = (Vec::new(), Vec::new());
    for variant in variants {
        let ident = &variant.ident;
        let allowed = variant.allowed()?;
        let code = variant.texts_by_place()?;
        let code = code.and_then(|(_, mut texts)| texts.pop());
        match (code, &variant.other) {
            (Some(text), None) => {
                codes.push(quote!(Self::#ident => #text));
                conditions.push(quote!(Self::#ident => #allowed));
            }
            (None, Some(_)) => {
                codes.push(quote!(Self::#ident(text) => text));
                conditions.push(quote!(Self::#ident(_) => #allowed));
            }
            _ => {
                let message = "expected `path`, `value`, `texts` or `other`";
                return Err(syn::Error::new(ident.span(), message));
            }
        }
    }
    // The text of `Other` comes from the document, so it is not `'static`.
    let is_open = variants.iter().any(|variant| variant.other.is_some());
    let text = if is_open {
        quote!(&str)
    } else {
        quote!(&'static str)
    };
    let substitute = substitute(variants)?;
    let xml = match elements {
        Some(elements) => several_texts(name, variants, elements)?,
        None => one_text(name, variants)?,
    };
    // The joined texts of several elements are in no file.
    let public = elements.map_or_else(|| quote!(pub), |_| quote!(pub(crate)));
    Ok(quote! {
        impl #name {
            /// The text that GAEB has for the value.
            #[must_use]
            #public fn code(&self) -> #text {
                match self {
                    #(#codes,)*
                }
            }
        }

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

            #substitute
        }
    })
}

/// Reading and writing for a value list with one text.
fn one_text(name: &Ident, variants: &[Variant]) -> Result<TokenStream> {
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    let mut other = quote!(Err(crate::Error::new(
        stringify!(#name),
        format!("unknown value {text:?}")
    )));
    for variant in variants {
        let ident = &variant.ident;
        if let Some((rule, mut texts)) = variant.texts_by_place()? {
            texts.extend(variant.alias.clone());
            reads.push(quote!(#(#texts)|* => Ok(Self::#ident)));
            writes.push(quote!(Self::#ident => {
                const TEXTS: crate::rules::Valued<&'static str> = #rule;
                crate::rules::value(TEXTS, cx).unwrap_or_default()
            }));
        } else {
            other = quote!(Ok(Self::#ident(text.to_owned())));
            writes.push(quote!(Self::#ident(text) => text));
        }
    }
    Ok(quote! {
        /// Reads the text that GAEB has for the value.
        impl std::str::FromStr for #name {
            type Err = crate::Error;

            fn from_str(text: &str) -> Result<Self, crate::Error> {
                match text {
                    #(#reads,)*
                    text => #other,
                }
            }
        }

        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                _: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                element.text.trim_ascii().parse()
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let text = match self {
                    #(#writes,)*
                };
                crate::xml::write::write_text(element, text)
            }
        }
    })
}

/// Reading and writing for a value list whose texts are spread over several
/// elements.
fn several_texts(name: &Ident, variants: &[Variant], elements: &str) -> Result<TokenStream> {
    let elements = words(elements);
    let (mut values, mut writes) = (Vec::new(), Vec::new());
    for variant in variants {
        let ident = &variant.ident;
        let Some((rule, mut texts)) = variant.texts_by_place()? else {
            let message = "expected `texts`";
            return Err(syn::Error::new(ident.span(), message));
        };
        texts.extend(variant.alias.clone());
        values.extend(texts.iter().map(|text| quote!((#text, Self::#ident))));
        writes.push(quote!(Self::#ident => {
            const TEXTS: crate::rules::Valued<&'static str> = #rule;
            crate::rules::value(TEXTS, cx).unwrap_or_default()
        }));
    }
    Ok(quote! {
        impl crate::xml::read::Read for #name {
            fn read(
                element: &crate::xml::tree::Element,
                _: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                crate::xml::read::read_texts(element, #elements, &[#(#values),*])
            }
        }

        impl crate::xml::write::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::tree::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let texts = match self {
                    #(#writes)*
                };
                crate::xml::write::write_texts(element, #elements, texts);
                Ok(())
            }
        }
    })
}

/// `Node::substitute` for a value list, if any variant has the annotation
/// `instead`.
fn substitute(variants: &[Variant]) -> Result<Option<TokenStream>> {
    let mut arms = Vec::new();
    for variant in variants {
        let ident = &variant.ident;
        if let Some(substitute) = variant.substitute()? {
            arms.push(quote!(Self::#ident { .. } => Some(Self::#substitute)));
        }
    }
    Ok((!arms.is_empty()).then(|| {
        quote! {
            fn substitute(&mut self) -> bool {
                let other = match self {
                    #(#arms,)*
                    _ => None,
                };
                other.map(|other| *self = other).is_some()
            }
        }
    }))
}
