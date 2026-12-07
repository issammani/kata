use proc_macro2::TokenStream;
use quote::quote;
use syn::{parse_quote, Generics, Lifetime};

use crate::schema::{Field, Fields, Schema};

/// Generates a Decode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;
    let lifetime = decoder_lifetime(&schema.generics);
    let generics = add_bounds(schema, &lifetime);

    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let (_, ty_generics, _) = schema.generics.split_for_impl();

    let body = match &schema.fields {
        Fields::Named(fields) => decode_named(fields, &lifetime),
        Fields::Unnamed(fields) => decode_unnamed(fields, &lifetime),
        Fields::Unit => quote!(Self),
    };

    quote! {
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

    let fields = match &schema.fields {
        Fields::Named(fields) | Fields::Unnamed(fields) => fields,
        Fields::Unit => return generics,
    };

    for field in fields {
        let ty = &field.ty;

        generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(#ty: ::kata::Decode<#lifetime>));
    }

    generics
}

/// Generates construction of a named struct by decoding
/// its fields in declaration order.
fn decode_named(fields: &[Field], lifetime: &Lifetime) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ident = &field.ident;
        let ty = &field.ty;

        quote! {
            #ident: <#ty as ::kata::Decode<#lifetime>>::decode_from(reader)?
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
fn decode_unnamed(fields: &[Field], lifetime: &Lifetime) -> TokenStream {
    let operations = fields.iter().map(|field| {
        let ty = &field.ty;

        quote! {
            <#ty as ::kata::Decode<#lifetime>>::decode_from(reader)?
        }
    });

    quote! {
        Self(
            #(#operations,)*
        )
    }
}
