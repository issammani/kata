use proc_macro2::TokenStream;
use quote::quote;
use syn::{parse_quote, Generics, Lifetime};

use crate::schema::{Constraint, Data, Field, Fields, Schema};

use super::{optimization_tokens, push_bound};

/// Generates a Decode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;

    let fields = match &schema.data {
        Data::Struct(fields) => fields,
        Data::Enum(variants) => {
            return syn::Error::new_spanned(
                &variants[0].ident,
                "enum decoding is not supported yet",
            )
            .into_compile_error();
        }
    };

    let lifetime = decoder_lifetime(&schema.generics);
    let generics = add_bounds(schema, fields, &lifetime);
    let optimization = optimization_tokens(schema.optimization);

    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let (_, ty_generics, _) = schema.generics.split_for_impl();

    let body = match fields {
        Fields::Named(fields) => decode_named(fields, &lifetime, &optimization),
        Fields::Unnamed(fields) => decode_unnamed(fields, &lifetime, &optimization),
        Fields::Unit => quote!(Self),
    };

    quote! {
        #[automatically_derived]
        impl #impl_generics ::kata::Decode<#lifetime>
            for #ident #ty_generics
            #where_clause
        {
            fn decode_from(
                reader: &mut ::kata::Reader<#lifetime>,
            ) -> ::core::result::Result<Self, ::kata::Error> {
                Ok(#body)
            }
        }
    }
}

/// Creates a decoder lifetime that does not conflict with
/// the type's existing lifetime parameters.
fn decoder_lifetime(generics: &Generics) -> Lifetime {
    let mut name = String::from("'__kata");

    while generics
        .lifetimes()
        .any(|param| param.lifetime.ident == name.trim_start_matches('\''))
    {
        name.push('_');
    }

    Lifetime::new(&name, proc_macro2::Span::call_site())
}

/// Adds the input lifetime and decoding requirements for
/// each field while preserving existing generic bounds.
fn add_bounds(schema: &Schema, fields: &Fields, lifetime: &Lifetime) -> Generics {
    let mut generics = schema.generics.clone();

    generics.params.insert(0, parse_quote!(#lifetime));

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
                parse_quote!(#ty: ::kata::DecodeLength<#lifetime>)
            }
            None => parse_quote!(#ty: ::kata::Decode<#lifetime>),
        };

        push_bound(&mut generics, predicate);
    }

    generics
}

/// Generates construction of a named struct by decoding
/// its fields in declaration order.
fn decode_named(fields: &[Field], lifetime: &Lifetime, optimization: &TokenStream) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ident = &field.ident;
        let value = decode_field(field, lifetime, optimization);

        quote! {
            #ident: #value
        }
    });

    quote! {
        Self {
            #(#operations,)*
        }
    }
}

/// Generates construction of a tuple struct by decoding
/// its fields in declaration order.
fn decode_unnamed(
    fields: &[Field],
    lifetime: &Lifetime,
    optimization: &TokenStream,
) -> TokenStream {
    let operations = fields
        .iter()
        .map(|field| decode_field(field, lifetime, optimization));

    quote! {
        Self(
            #(#operations,)*
        )
    }
}

/// Generates a decoding operation using the field's
/// declared constraint.
fn decode_field(field: &Field, lifetime: &Lifetime, optimization: &TokenStream) -> TokenStream {
    let ty = &field.ty;

    match &field.constraint {
        Some(Constraint::Range { min, max }) => {
            quote! {
                ::kata::constraints::range::decode::<#ty>(
                    #min,
                    #max,
                    #optimization,
                    reader,
                )?
            }
        }
        Some(Constraint::MaxLength { max }) => {
            quote! {
                ::kata::constraints::max_len::decode::<#ty>(
                    #max,
                    #optimization,
                    reader,
                )?
            }
        }
        None => {
            quote! {
                <#ty as ::kata::Decode<#lifetime>>::decode_from(reader)?
            }
        }
    }
}
