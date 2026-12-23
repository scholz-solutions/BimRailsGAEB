//! `#[python]`: makes a function or a type of the model available in Python.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Data, DataEnum, DataStruct, DeriveInput, Field, Fields, FnArg, Ident, Item, ItemFn, Result,
    Type,
};

pub(crate) fn expand(input: Item) -> Result<TokenStream> {
    match input {
        Item::Fn(input) => Ok(function(&input)),
        input => model(&syn::parse2(quote!(#input))?),
    }
}

/// The function for Python lets other Python threads run in the meantime.
///
/// `PyO3` looks for what it exports in a module with the name of the function.
fn function(input: &ItemFn) -> TokenStream {
    let (name, output) = (&input.sig.ident, &input.sig.output);
    let docs = input.attrs.iter().filter(|a| a.path().is_ident("doc"));
    let parameters: Vec<_> = input.sig.inputs.iter().collect();
    let arguments = parameters.iter().filter_map(|p| match p {
        FnArg::Typed(parameter) => Some(&parameter.pat),
        FnArg::Receiver(_) => None,
    });
    quote! {
        #input

        #[cfg(feature = "python")]
        #[doc(hidden)]
        pub mod #name {
            use super::*;

            pub use self::#name::*;

            #(#docs)*
            #[pyo3::pyfunction]
            pub fn #name(py: pyo3::Python<'_>, #(#parameters),*) #output {
                py.detach(|| super::#name(#(#arguments),*))
            }
        }
    }
}

fn model(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let implementation = match &input.data {
        Data::Struct(data) => class(name, data)?,
        Data::Enum(data) if is_value_list(data) => {
            let conversions = text(name);
            return Ok(quote!(#input #conversions));
        }
        Data::Enum(data) if data.variants.iter().all(|v| v.fields == Fields::Unit) => {
            // PyO3 gives an enum without content its own `repr`.
            return Ok(quote! {
                #[cfg_attr(
                    feature = "python",
                    pyo3::pyclass(frozen, eq, hash, from_py_object, module = "bimrails_gaeb")
                )]
                #input
            });
        }
        Data::Enum(_) => quote!(),
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(name, "unions are not supported"));
        }
    };
    Ok(quote! {
        #[cfg_attr(
            feature = "python",
            pyo3::pyclass(frozen, eq, from_py_object, module = "bimrails_gaeb")
        )]
        #input

        #[cfg(feature = "python")]
        #[pyo3::pymethods]
        impl #name {
            #implementation

            fn __repr__(&self) -> String {
                format!("{self:?}")
            }
        }
    })
}

/// Getters, a constructor with keywords, and `__replace__` for `copy.replace`.
fn class(name: &Ident, data: &DataStruct) -> Result<TokenStream> {
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(name, "expected named fields"));
    };
    let fields = &fields.named;
    let getters = fields.iter().map(getter);
    let signature = fields.iter().map(parameter);
    let idents: Vec<_> = fields.iter().map(|f| &f.ident).collect();
    let types = fields.iter().map(|f| &f.ty);
    let replace = replace(&idents);
    Ok(quote! {
        #(#getters)*

        #[new]
        #[pyo3(signature = (*, #(#signature),*))]
        #[allow(clippy::too_many_arguments, reason = "keywords in Python")]
        fn python_new(#(#idents: #types),*) -> Self {
            Self { #(#idents),* }
        }

        #replace
    })
}

/// What `copy.replace` calls.
fn replace(fields: &[&Option<Ident>]) -> TokenStream {
    quote! {
        /// Returns a copy with changed fields, as `copy.replace` does.
        #[pyo3(signature = (**changes))]
        fn __replace__(
            &self,
            changes: Option<pyo3::Bound<'_, pyo3::types::PyDict>>,
        ) -> pyo3::PyResult<Self> {
            let changes = crate::python::Changes(changes);
            let changed = Self {
                #(#fields: changes.take(stringify!(#fields), &self.#fields)?,)*
            };
            changes.finish()?;
            Ok(changed)
        }
    }
}

fn getter(field: &Field) -> TokenStream {
    let (ident, ty) = (&field.ident, &field.ty);
    let docs = field.attrs.iter().filter(|a| a.path().is_ident("doc"));
    let (output, value) = if is_list(ty) {
        (
            quote!(crate::python::Tuple<<#ty as IntoIterator>::Item>),
            quote!(crate::python::Tuple(self.#ident.to_vec())),
        )
    } else {
        (quote!(#ty), quote!(self.#ident.clone()))
    };
    quote! {
        #(#docs)*
        #[getter]
        fn #ident(&self) -> #output {
            #value
        }
    }
}

/// The parameter of the constructor; what may be missing has a default.
fn parameter(field: &Field) -> TokenStream {
    let (ident, ty) = (&field.ident, &field.ty);
    if is_list(ty) {
        quote!(#ident = Default::default())
    } else if last_segment(ty).is_some_and(|s| s == "Option") {
        quote!(#ident = None)
    } else {
        quote!(#ident)
    }
}

/// A value list is a `str` in Python, the text of the XML.
fn text(name: &Ident) -> TokenStream {
    quote! {
        #[cfg(feature = "python")]
        impl<'py> pyo3::IntoPyObject<'py> for #name {
            type Target = pyo3::types::PyString;
            type Output = pyo3::Bound<'py, Self::Target>;
            type Error = std::convert::Infallible;
            #[cfg(feature = "python-stubs")]
            const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr =
                <String as pyo3::IntoPyObject<'_>>::OUTPUT_TYPE;

            fn into_pyobject(self, py: pyo3::Python<'py>) -> Result<Self::Output, Self::Error> {
                self.code().into_pyobject(py)
            }
        }

        #[cfg(feature = "python")]
        impl pyo3::FromPyObject<'_, '_> for #name {
            type Error = pyo3::PyErr;
            #[cfg(feature = "python-stubs")]
            const INPUT_TYPE: pyo3::inspect::PyStaticExpr =
                <String as pyo3::FromPyObject<'_, '_>>::INPUT_TYPE;

            fn extract(object: pyo3::Borrowed<'_, '_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
                Ok(object.extract::<String>()?.parse()?)
            }
        }
    }
}

/// Whether the `#[gaeb(...)]` annotations give texts to the variants.
fn is_value_list(data: &DataEnum) -> bool {
    let attributes = data.variants.iter().flat_map(|v| &v.attrs);
    let mut lists = attributes.filter(|a| a.path().is_ident("gaeb"));
    lists.any(|a| {
        let mut found = false;
        // The derive `Gaeb` reports errors in the annotations.
        let _ = a.parse_nested_meta(|meta| {
            found |= meta.path.is_ident("value") || meta.path.is_ident("other");
            if let Ok(value) = meta.value() {
                value.parse::<syn::Lit>()?;
            }
            Ok(())
        });
        found
    })
}

fn is_list(ty: &Type) -> bool {
    matches!(ty, Type::Array(_)) || last_segment(ty).is_some_and(|s| s == "Vec")
}

fn last_segment(ty: &Type) -> Option<&Ident> {
    match ty {
        Type::Path(path) => path.path.segments.last().map(|s| &s.ident),
        _ => None,
    }
}
