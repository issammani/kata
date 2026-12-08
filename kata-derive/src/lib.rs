//! Procedural macros for Kata.

#![forbid(unsafe_code)]

use proc_macro::TokenStream;
use syn::{parse_macro_input, DeriveInput};

mod attributes;
mod codegen;
mod parser;

#[allow(dead_code)]
mod schema;

/// Derives an implementation of Kata's Encode trait.
#[proc_macro_derive(Encode, attributes(kata))]
pub fn derive_encode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match parser::parse(input) {
        Ok(schema) => codegen::encode::generate(&schema).into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Derives an implementation of Kata's Decode trait.
#[proc_macro_derive(Decode, attributes(kata))]
pub fn derive_decode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match parser::parse(input) {
        Ok(schema) => codegen::decode::generate(&schema).into(),
        Err(error) => error.into_compile_error().into(),
    }
}
