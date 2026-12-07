use proc_macro2::TokenStream;
use quote::quote;
use syn::{parse_quote, Generics, Index};

use crate::schema::{Field, Fields, Schema};

/// Generates an Encode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;
    let generics = add_bounds(schema);
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let body = match &schema.fields {
        Fields::Named(fields) => encode_named(fields),
        Fields::Unnamed(fields) => encode_unnamed(fields),
        Fields::Unit => TokenStream::new(),
    };

    quote! {
        impl #impl_generics ::kata::Encode for #ident #ty_generics
            #where_clause
        {
            fn encode_to(
                &self,
                writer: &mut ::kata::Writer<'_>,
            ) -> ::core::result::Result<(), ::kata::Error> {
                #body

                Ok(())
            }
        }
    }
}

/// Adds encoding requirements for each field while preserving
/// the type's existing generic parameters and where clause.
fn add_bounds(schema: &Schema) -> Generics {
    let mut generics = schema.generics.clone();

    let fields = match &schema.fields {
        Fields::Named(fields) | Fields::Unnamed(fields) => fields,
        Fields::Unit => return generics,
    };

    for field in fields {
        let ty = &field.ty;

        generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(#ty: ::kata::Encode));
    }

    generics
}

/// Generates encoding operations for named fields in
/// declaration order.
fn encode_named(fields: &[Field]) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ident = &field.ident;

        quote! {
            ::kata::Encode::encode_to(&self.#ident, writer)?;
        }
    });

    quote! {
        #(#operations)*
    }
}

/// Generates encoding operations for tuple fields in
/// declaration order.
fn encode_unnamed(fields: &[Field]) -> TokenStream {
    let operations = fields.iter().enumerate().map(|(index, _)| {
        let index = Index::from(index);

        quote! {
            ::kata::Encode::encode_to(&self.#index, writer)?;
        }
    });

    quote! {
        #(#operations)*
    }
}
