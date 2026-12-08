use proc_macro2::TokenStream;
use quote::quote;

use crate::schema::Optimization;

pub(crate) mod decode;
pub(crate) mod encode;

/// Converts a schema optimization strategy into its
/// corresponding runtime representation.
fn optimization_tokens(optimization: Optimization) -> TokenStream {
    match optimization {
        Optimization::Size => quote!(::kata::Optimization::Size),
        Optimization::Speed => quote!(::kata::Optimization::Speed),
    }
}
