use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use syn::{Generics, WherePredicate};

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

/// Adds a trait requirement unless the same predicate already exists.
fn push_bound(generics: &mut Generics, predicate: WherePredicate) {
    let predicates = &mut generics.make_where_clause().predicates;
    let tokens = predicate.to_token_stream().to_string();

    if !predicates
        .iter()
        .any(|existing| existing.to_token_stream().to_string() == tokens)
    {
        predicates.push(predicate);
    }
}
