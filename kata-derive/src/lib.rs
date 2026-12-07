//! Procedural macros for Kata.

#![forbid(unsafe_code)]

use proc_macro::TokenStream;

#[allow(dead_code)]
mod schema;

/// Derives an implementation of Kata's Encode trait.
#[proc_macro_derive(Encode, attributes(kata))]
pub fn derive_encode(_input: TokenStream) -> TokenStream {
    quote::quote! {
        compile_error!("Encode derive is not implemented yet");
    }
    .into()
}

/// Derives an implementation of Kata's Decode trait.
#[proc_macro_derive(Decode, attributes(kata))]
pub fn derive_decode(_input: TokenStream) -> TokenStream {
    quote::quote! {
        compile_error!("Decode derive is not implemented yet");
    }
    .into()
}
