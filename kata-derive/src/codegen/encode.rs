use proc_macro2::TokenStream;
use quote::quote;
use syn::{parse_quote, Generics, Index};

use crate::schema::{Constraint, Data, Field, Fields, Schema};

use super::{optimization_tokens, push_bound};

/// Generates an Encode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;

    let fields = match &schema.data {
        Data::Struct(fields) => fields,
        Data::Enum(variants) => {
            return syn::Error::new_spanned(
                &variants[0].ident,
                "enum encoding is not supported yet",
            )
            .into_compile_error();
        }
    };

    let generics = add_bounds(schema, fields);
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    let optimization = optimization_tokens(schema.optimization);

    let body = match fields {
        Fields::Named(fields) => encode_named(fields, &optimization),
        Fields::Unnamed(fields) => encode_unnamed(fields, &optimization),
        Fields::Unit => TokenStream::new(),
    };

    quote! {
        #[automatically_derived]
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
fn add_bounds(schema: &Schema, fields: &Fields) -> Generics {
    let mut generics = schema.generics.clone();

    let fields = match fields {
        Fields::Named(fields) | Fields::Unnamed(fields) => fields,
        Fields::Unit => return generics,
    };

    for field in fields {
        let ty = &field.ty;

        let predicate = match &field.constraint {
            Some(Constraint::Range { .. }) => {
                parse_quote!(#ty: ::kata::Range)
            }
            Some(Constraint::MaxLength { .. }) => {
                parse_quote!(#ty: ::kata::EncodeLength)
            }
            None => parse_quote!(#ty: ::kata::Encode),
        };

        push_bound(&mut generics, predicate);
    }

    generics
}

/// Generates encoding operations for named fields in
/// declaration order.
fn encode_named(fields: &[Field], optimization: &TokenStream) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ident = &field.ident;

        encode_field(field, quote!(&self.#ident), optimization)
    });

    quote! {
        #(#operations)*
    }
}

/// Generates encoding operations for tuple fields in
/// declaration order.
fn encode_unnamed(fields: &[Field], optimization: &TokenStream) -> TokenStream {
    let operations = fields.iter().enumerate().map(|(index, field)| {
        let index = Index::from(index);

        encode_field(field, quote!(&self.#index), optimization)
    });

    quote! {
        #(#operations)*
    }
}

/// Generates an encoding operation using the field's
/// declared constraint.
fn encode_field(field: &Field, value: TokenStream, optimization: &TokenStream) -> TokenStream {
    match &field.constraint {
        Some(Constraint::Range { min, max }) => {
            quote! {
                ::kata::constraints::range::encode(
                    #value,
                    #min,
                    #max,
                    #optimization,
                    writer,
                )?;
            }
        }
        Some(Constraint::MaxLength { max }) => {
            quote! {
                ::kata::constraints::max_len::encode(
                    #value,
                    #max,
                    #optimization,
                    writer,
                )?;
            }
        }
        None => {
            quote! {
                ::kata::Encode::encode_to(#value, writer)?;
            }
        }
    }
}
