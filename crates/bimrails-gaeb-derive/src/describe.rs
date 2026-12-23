//! Descriptions of the types for the generated documentation of the model:
//! `crate::describe::Describe`, only compiled for tests.

use darling::util::Override;
use proc_macro2::TokenStream;
use quote::quote;
use syn::DeriveInput;

use crate::annotations::{Field, Variant};

/// The first paragraph of the doc comment on one line.
fn doc(attrs: &[syn::Attribute]) -> String {
    let lines = attrs.iter().filter_map(|a| match &a.meta {
        syn::Meta::NameValue(syn::MetaNameValue {
            path,
            value:
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(text),
                    ..
                }),
            ..
        }) if path.is_ident("doc") => Some(text.value().trim().to_owned()),
        _ => None,
    });
    let lines: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
    lines.join(" ")
}

fn refers(text: Option<&str>) -> TokenStream {
    let names = text.unwrap_or_default().split_whitespace();
    quote!(&[#(#names),*])
}

fn describe(input: &DeriveInput, kind: &TokenStream, parts: &[TokenStream]) -> TokenStream {
    let name = &input.ident;
    let doc = doc(&input.attrs);
    quote! {
        #[cfg(test)]
        impl crate::describe::Describe for #name {
            fn describe() -> crate::describe::Type {
                crate::describe::Type {
                    name: stringify!(#name),
                    doc: #doc,
                    kind: crate::describe::Kind::#kind,
                    parts: vec![#(#parts),*],
                }
            }
        }
    }
}

pub(crate) fn structure(input: &DeriveInput, fields: &[Field]) -> TokenStream {
    let parts: Vec<_> = fields
        .iter()
        .map(|field| {
            let name = (field.ident.as_ref()).map_or_default(ToString::to_string);
            let path = field.path.as_deref().unwrap_or_default();
            let (key, ty) = (field.key.is_present(), &field.ty);
            let refers = refers(field.refers.as_deref());
            let required = matches!(field.required, Some(Override::Inherit));
            quote!(crate::describe::Part {
                name: #name,
                path: #path,
                key: #key,
                refers: #refers,
                required: #required,
                many: <#ty as crate::describe::Target>::MANY,
                target: <#ty as crate::describe::Target>::target,
            })
        })
        .collect();
    describe(input, &quote!(Struct), &parts)
}

fn variants(input: &DeriveInput, kind: &TokenStream, variants: &[Variant]) -> TokenStream {
    let parts: Vec<_> = variants
        .iter()
        .map(|variant| {
            let name = variant.ident.to_string();
            let path = variant.path.as_ref().or(variant.value.as_ref());
            let path = path.map_or_default(String::as_str);
            let refers = refers(variant.refers.as_deref());
            let unit: syn::Type = syn::parse_quote!(());
            let ty = variant.ty().unwrap_or(&unit);
            quote!(crate::describe::Part {
                name: #name,
                path: #path,
                key: false,
                refers: #refers,
                required: false,
                many: false,
                target: <#ty as crate::describe::Target>::target,
            })
        })
        .collect();
    describe(input, kind, &parts)
}

pub(crate) fn choice(input: &DeriveInput, all: &[Variant]) -> TokenStream {
    variants(input, &quote!(Choice), all)
}

pub(crate) fn value_list(input: &DeriveInput, all: &[Variant]) -> TokenStream {
    variants(input, &quote!(Values), all)
}
