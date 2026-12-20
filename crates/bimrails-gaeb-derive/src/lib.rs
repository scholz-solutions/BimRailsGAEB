//! Makes the `#[gaeb(...)]` annotations of the model known to the compiler.
//!
//! The derive produces no code. The build script of `bimrails-gaeb` reads the
//! annotations with `bimrails-gaeb-codegen` and generates the version models.

use proc_macro::TokenStream;

/// Accepts `#[gaeb(...)]` on the item, its fields and its variants.
#[proc_macro_derive(Gaeb, attributes(gaeb))]
pub fn derive_gaeb(_input: TokenStream) -> TokenStream {
    TokenStream::new()
}
