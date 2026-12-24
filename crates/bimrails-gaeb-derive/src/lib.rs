//! `#[derive(Gaeb)]`: reads and writes a type of the model as GAEB XML, and
//! gives access to the values in it (`crate::parts`).
//!
//! The derive turns the `#[gaeb(...)]` annotations into a static table of
//! rules (`crate::fields::Member`), which `crate::fields` interprets for the
//! version and phase of a document. The annotations are described at the
//! fields of `annotations::Field` and `annotations::Variant`, conditions
//! in `condition`.
//!
//! | Type | is |
//! |---|---|
//! | struct | an element, or a part of one |
//! | enum with `path` | a choice of elements |
//! | enum with `value` | a value list; `other` takes any other text |

mod annotations;
mod condition;

use annotations::{Field, Variant};
use darling::{FromField, FromVariant};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Result};

/// Implements reading, writing and changing by the `#[gaeb(...)]` annotations.
#[proc_macro_derive(Gaeb, attributes(gaeb))]
pub fn derive_gaeb(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let implementation = match &input.data {
        Data::Struct(data) => {
            let fields = data.fields.iter().map(Field::from_field);
            structure(input, &fields.collect::<darling::Result<Vec<_>>>()?)
        }
        Data::Enum(data) => {
            let variants = data.variants.iter().map(Variant::from_variant);
            let variants = variants.collect::<darling::Result<Vec<_>>>()?;
            if variants.iter().any(|v| v.path.is_some()) {
                choice(input, &variants)
            } else {
                value_list(input, &variants)
            }
        }
        Data::Union(_) => Err(syn::Error::new_spanned(input, "unions are not supported")),
    }?;
    Ok(quote! {
        #implementation

        impl crate::parts::Sealed for #name {}

        impl crate::parts::Part for #name {}
    })
}

fn structure(input: &DeriveInput, fields: &[Field]) -> Result<TokenStream> {
    let name = &input.ident;
    let idents: Vec<_> = fields.iter().filter_map(|f| f.ident.as_ref()).collect();
    if idents.len() != fields.len() {
        return Err(syn::Error::new_spanned(input, "expected named fields"));
    }
    let names: Vec<String> = idents.iter().map(ToString::to_string).collect();
    let members = fields.iter().map(|f| f.member(&names));
    let members = members.collect::<Result<Vec<_>>>()?;
    let index = 0..fields.len();
    Ok(quote! {
        impl crate::fields::Read for #name {
            fn members() -> &'static [crate::fields::Member] {
                const MEMBERS: &[crate::fields::Member] = &[#(#members),*];
                MEMBERS
            }

            fn read(
                element: &crate::xml::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                let members = <Self as crate::fields::Read>::members();
                let cx = &cx.at(&element.name);
                Ok(Self {
                    #(#idents: crate::fields::ReadField::read_field(&members[#index], element, cx)?,)*
                })
            }
        }

        impl crate::fields::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let members = <Self as crate::fields::Read>::members();
                crate::fields::write_struct(members, &[#(&self.#idents),*], element, cx)
            }
        }

        impl crate::parts::Node for #name {
            fn parts(&mut self) -> Vec<(&'static crate::fields::Member, &mut dyn crate::parts::Slot)> {
                let members = <Self as crate::fields::Read>::members();
                let fields: Vec<&mut dyn crate::parts::Slot> = vec![#(&mut self.#idents),*];
                members.iter().zip(fields).collect()
            }
        }
    })
}

fn choice(input: &DeriveInput, variants: &[Variant]) -> Result<TokenStream> {
    let name = &input.ident;
    let members = variants.iter().map(Variant::member);
    let members = members.collect::<Result<Vec<_>>>()?;
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    let (mut positions, mut parts) = (Vec::new(), Vec::new());
    for (i, variant) in variants.iter().enumerate() {
        let ident = &variant.ident;
        let (read, pattern, value) = if variant.ty().is_some() {
            (
                quote!(crate::fields::read_variant(&members[#i], element, cx).map(Self::#ident)),
                quote!(Self::#ident(value)),
                quote!(value),
            )
        } else {
            (quote!(Ok(Self::#ident)), quote!(Self::#ident), quote!(&()))
        };
        let content = variant.ty().map(|_| quote!((&members[#i], value)));
        positions.push(quote!(Self::#ident { .. } => #i));
        parts.push(quote!(#pattern => vec![#content]));
        reads.push(quote!(Some(#i) => #read));
        writes.push(quote!(#pattern => {
            crate::fields::write_variant(&members[#i], #value, element, cx)
        }));
    }
    Ok(quote! {
        impl crate::fields::Read for #name {
            fn members() -> &'static [crate::fields::Member] {
                const MEMBERS: &[crate::fields::Member] = &[#(#members),*];
                MEMBERS
            }

            fn read(
                element: &crate::xml::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                let members = <Self as crate::fields::Read>::members();
                match crate::fields::variant(members, element, cx) {
                    #(#reads,)*
                    _ => Err(crate::Error::InvalidValue(element.name.to_string())),
                }
            }
        }

        impl crate::fields::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let members = <Self as crate::fields::Read>::members();
                match self {
                    #(#writes)*
                }
            }
        }

        impl crate::parts::Node for #name {
            fn variant(&self) -> Option<&'static crate::fields::Member> {
                let position: usize = match self {
                    #(#positions,)*
                };
                <Self as crate::fields::Read>::members().get(position)
            }

            fn parts(&mut self) -> Vec<(&'static crate::fields::Member, &mut dyn crate::parts::Slot)> {
                let members = <Self as crate::fields::Read>::members();
                match self {
                    #(#parts,)*
                }
            }
        }
    })
}

fn value_list(input: &DeriveInput, variants: &[Variant]) -> Result<TokenStream> {
    let name = &input.ident;
    let (mut reads, mut codes, mut conditions) = (Vec::new(), Vec::new(), Vec::new());
    let mut other = quote!(Err(crate::Error::InvalidValue(text.to_owned())));
    for variant in variants {
        let ident = &variant.ident;
        let allowed = variant.allowed()?;
        match (&variant.value, &variant.other) {
            (Some(value), None) => {
                reads.push(quote!(#value => Ok(Self::#ident)));
                codes.push(quote!(Self::#ident => #value));
                conditions.push(quote!(Self::#ident => #allowed));
            }
            (None, Some(_)) => {
                other = quote!(Ok(Self::#ident(text.to_owned())));
                codes.push(quote!(Self::#ident(text) => text));
                conditions.push(quote!(Self::#ident(_) => #allowed));
            }
            _ => {
                return Err(syn::Error::new(
                    ident.span(),
                    "expected `path`, `value` or `other`",
                ));
            }
        }
    }
    let substitute = substitute(variants)?;
    Ok(quote! {
        impl #name {
            /// The text as in the XML.
            #[must_use]
            pub fn code(&self) -> &str {
                match self {
                    #(#codes,)*
                }
            }
        }

        impl crate::fields::Read for #name {
            fn read(
                element: &crate::xml::Element,
                _: &crate::rules::Cx<'_>,
            ) -> Result<Self, crate::Error> {
                crate::xml::trim(&element.text).parse()
            }
        }

        /// Reads the text as in the XML.
        impl std::str::FromStr for #name {
            type Err = crate::Error;

            fn from_str(text: &str) -> Result<Self, crate::Error> {
                match text {
                    #(#reads,)*
                    text => #other,
                }
            }
        }

        impl crate::fields::Write for #name {
            fn write(
                &self,
                element: &mut crate::xml::Element,
                cx: &crate::rules::Cx<'_>,
            ) -> Result<(), crate::Error> {
                let allowed = crate::parts::Node::allowed(self);
                crate::fields::write_code(self.code(), allowed, element, cx)
            }
        }

        impl crate::parts::Node for #name {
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

/// `Node::substitute` of a value list, if a variant has the annotation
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
