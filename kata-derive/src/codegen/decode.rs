use proc_macro2::TokenStream;
use quote::quote;
use syn::{Generics, Lifetime, parse_quote};

use crate::schema::{Constraint, Data, Field, Fields, Schema, Variant};

use super::{optimization_tokens, push_bound, schema_fields};

/// Generates a Decode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;
    let lifetime = decoder_lifetime(&schema.generics);
    let generics = add_bounds(schema, &lifetime);
    let optimization = optimization_tokens(schema.optimization);

    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let (_, ty_generics, _) = schema.generics.split_for_impl();

    let body = match &schema.data {
        Data::Struct(fields) => decode_fields(fields, quote!(Self), &lifetime, &optimization),
        Data::Enum(variants) => decode_enum(variants, &lifetime, &optimization),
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
fn add_bounds(schema: &Schema, lifetime: &Lifetime) -> Generics {
    let mut generics = schema.generics.clone();

    generics.params.insert(0, parse_quote!(#lifetime));

    for field in schema_fields(&schema.data) {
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

/// Generates construction of a struct or enum variant
/// from its decoded fields.
fn decode_fields(
    fields: &Fields,
    constructor: TokenStream,
    lifetime: &Lifetime,
    optimization: &TokenStream,
) -> TokenStream {
    match fields {
        Fields::Named(fields) => decode_named(fields, constructor, lifetime, optimization),
        Fields::Unnamed(fields) => decode_unnamed(fields, constructor, lifetime, optimization),
        Fields::Unit => constructor,
    }
}

/// Generates construction of a named struct by decoding
/// its fields in declaration order.
fn decode_named(
    fields: &[Field],
    constructor: TokenStream,
    lifetime: &Lifetime,
    optimization: &TokenStream,
) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ident = &field.ident;
        let value = decode_field(field, lifetime, optimization);

        quote! {
            #ident: #value
        }
    });

    quote! {
        #constructor {
            #(#operations,)*
        }
    }
}

/// Generates construction of a tuple struct by decoding
/// its fields in declaration order.
fn decode_unnamed(
    fields: &[Field],
    constructor: TokenStream,
    lifetime: &Lifetime,
    optimization: &TokenStream,
) -> TokenStream {
    let operations = fields
        .iter()
        .map(|field| decode_field(field, lifetime, optimization));

    quote! {
        #constructor(
            #(#operations,)*
        )
    }
}

/// Decodes a variant tag and constructs the corresponding variant.
fn decode_enum(
    variants: &[Variant],
    lifetime: &Lifetime,
    optimization: &TokenStream,
) -> TokenStream {
    let max = (variants.len() - 1) as i128;

    let arms = variants.iter().enumerate().map(|(index, variant)| {
        let tag = index as u64;
        let ident = &variant.ident;

        let constructor = decode_fields(
            &variant.fields,
            quote!(Self::#ident),
            lifetime,
            optimization,
        );

        quote! {
            #tag => #constructor
        }
    });

    quote! {
        match ::kata::constraints::range::decode::<u64>(
            0,
            #max,
            #optimization,
            reader,
        )? {
            #(#arms,)*
            _ => return Err(::kata::Error::ValueOutOfRange),
        }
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
