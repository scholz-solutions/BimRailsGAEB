//! Derives XML reading and writing for the GAEB model from `#[gaeb(...)]` annotations.
//!
//! Field annotations:
//! - `path = "A/B"`: element path, relative to the element of the type
//! - `attr = "ID"`: attribute of the element of the type
//! - `v3_1 = "A/C"` … `v3_4 = "…"`: different path or attribute name in that version
//! - `since = "3.3"`, `until = "3.2"`: versions the field exists in
//!
//! Enum variants hold one field and take `path`; reading picks the first
//! variant whose path is present.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::{Data, DeriveInput, Fields, Ident, LitStr, parse_macro_input};

/// Derives `crate::xml::XmlNode`.
#[proc_macro_derive(Gaeb, attributes(gaeb))]
pub fn derive_gaeb(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let result = match &input.data {
        Data::Struct(data) => derive_struct(&input.ident, &data.fields),
        Data::Enum(data) => derive_enum(&input.ident, data.variants.iter()),
        Data::Union(_) => Err(syn::Error::new_spanned(&input, "unions are not supported")),
    };
    result.unwrap_or_else(syn::Error::into_compile_error).into()
}

enum Target {
    Path(LitStr),
    Attr(LitStr),
}

struct Mapping {
    target: Target,
    overrides: Vec<(Ident, LitStr)>,
    since: Option<Ident>,
    until: Option<Ident>,
}

impl Mapping {
    fn parse(attrs: &[syn::Attribute], span: Span) -> syn::Result<Self> {
        let mut target = None;
        let mut overrides = Vec::new();
        let (mut since, mut until) = (None, None);
        for attr in attrs.iter().filter(|a| a.path().is_ident("gaeb")) {
            attr.parse_nested_meta(|meta| {
                let key = meta.path.get_ident().map_or_default(ToString::to_string);
                let value: LitStr = meta.value()?.parse()?;
                match key.as_str() {
                    "path" => target = Some(Target::Path(value)),
                    "attr" => target = Some(Target::Attr(value)),
                    "since" => since = Some(version_ident(&value)?),
                    "until" => until = Some(version_ident(&value)?),
                    "v3_1" | "v3_2" | "v3_3" | "v3_4" => {
                        overrides.push((
                            version_ident(&LitStr::new(&key[1..].replace('_', "."), value.span()))?,
                            value,
                        ));
                    }
                    _ => return Err(meta.error("unknown gaeb annotation")),
                }
                Ok(())
            })?;
        }
        let target = target.ok_or_else(|| syn::Error::new(span, "missing `path` or `attr`"))?;
        Ok(Self {
            target,
            overrides,
            since,
            until,
        })
    }

    /// Expression of type `Option<&'static str>`: the name in version `v`.
    fn name(&self) -> TokenStream2 {
        let default = match &self.target {
            Target::Path(name) | Target::Attr(name) => name,
        };
        let overrides = self
            .overrides
            .iter()
            .map(|(version, name)| quote!((crate::Version::#version, #name)));
        let since = option(self.since.as_ref());
        let until = option(self.until.as_ref());
        quote!(crate::xml::select(v, #default, &[#(#overrides),*], #since, #until))
    }
}

fn option(version: Option<&Ident>) -> TokenStream2 {
    version.map_or_else(|| quote!(None), |v| quote!(Some(crate::Version::#v)))
}

fn version_ident(value: &LitStr) -> syn::Result<Ident> {
    match value.value().as_str() {
        "3.1" | "3.2" | "3.3" | "3.4" => Ok(Ident::new(
            &format!("V{}", value.value().replace('.', "_")),
            value.span(),
        )),
        _ => Err(syn::Error::new(
            value.span(),
            "expected 3.1, 3.2, 3.3 or 3.4",
        )),
    }
}

fn derive_struct(name: &Ident, fields: &Fields) -> syn::Result<TokenStream2> {
    let Fields::Named(fields) = fields else {
        return Err(syn::Error::new_spanned(
            name,
            "only structs with named fields",
        ));
    };
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for field in &fields.named {
        let ident = field
            .ident
            .as_ref()
            .ok_or_else(|| syn::Error::new_spanned(field, "unnamed field"))?;
        let mapping = Mapping::parse(&field.attrs, Span::call_site())?;
        let name = mapping.name();
        let (read, write) = match mapping.target {
            Target::Path(_) => (quote!(read_field), quote!(write_field)),
            Target::Attr(_) => (quote!(read_attr), quote!(write_attr)),
        };
        reads.push(quote!(#ident: crate::xml::#read(e, #name, v)?));
        writes.push(quote!(crate::xml::#write(&self.#ident, e, #name, v);));
    }
    Ok(quote! {
        impl crate::xml::XmlNode for #name {
            fn read(e: &crate::xml::Element, v: crate::Version) -> Result<Self, crate::Error> {
                Ok(Self { #(#reads),* })
            }
            fn write(&self, e: &mut crate::xml::Element, v: crate::Version) {
                #(#writes)*
            }
        }
    })
}

fn derive_enum<'a>(
    name: &Ident,
    variants: impl Iterator<Item = &'a syn::Variant>,
) -> syn::Result<TokenStream2> {
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for variant in variants {
        let ident = &variant.ident;
        let mapping = Mapping::parse(&variant.attrs, Span::call_site())?;
        let path = mapping.name();
        reads.push(quote! {
            if let Some(p) = #path.filter(|p| crate::xml::exists(e, p)) {
                return Ok(Self::#ident(crate::xml::read_field(e, Some(p), v)?));
            }
        });
        writes.push(quote!(Self::#ident(x) => crate::xml::write_field(x, e, #path, v),));
    }
    let fallback = reads.last().map(|_| quote!(Ok(Self::default())));
    Ok(quote! {
        impl crate::xml::XmlNode for #name {
            fn read(e: &crate::xml::Element, v: crate::Version) -> Result<Self, crate::Error> {
                #(#reads)*
                #fallback
            }
            fn write(&self, e: &mut crate::xml::Element, v: crate::Version) {
                match self { #(#writes)* }
            }
        }
    })
}
