//! Procedural macros for Kata.

#![forbid(unsafe_code)]

use proc_macro::TokenStream;
use syn::{parse_macro_input, DeriveInput};

mod parser;

#[allow(dead_code)]
mod schema;

/// Derives an implementation of Kata's Encode trait.
#[proc_macro_derive(Encode, attributes(kata))]
pub fn derive_encode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match parser::parse(input) {
        Ok(_) => quote::quote! {
            compile_error!("Encode derive is not implemented yet");
        }
        .into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Derives an implementation of Kata's Decode trait.
#[proc_macro_derive(Decode, attributes(kata))]
pub fn derive_decode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match parser::parse(input) {
        Ok(_) => quote::quote! {
            compile_error!("Decode derive is not implemented yet");
        }
        .into(),
        Err(error) => error.into_compile_error().into(),
    }
}
