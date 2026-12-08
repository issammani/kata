use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Generics, Ident, Index, parse_quote};

use crate::schema::{Constraint, Data, Field, Fields, Schema, Variant};

use super::{optimization_tokens, push_bound, schema_fields};

/// Generates an Encode implementation from a Kata schema.
pub(crate) fn generate(schema: &Schema) -> TokenStream {
    let ident = &schema.ident;
    let generics = add_bounds(schema);
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    let optimization = optimization_tokens(schema.optimization);

    let body = match &schema.data {
        Data::Struct(fields) => match fields {
            Fields::Named(fields) => encode_named(fields, &optimization),
            Fields::Unnamed(fields) => encode_unnamed(fields, &optimization),
            Fields::Unit => TokenStream::new(),
        },
        Data::Enum(variants) => encode_enum(variants, &optimization),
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
fn add_bounds(schema: &Schema) -> Generics {
    let mut generics = schema.generics.clone();

    for field in schema_fields(&schema.data) {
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

/// Generates a match expression that encodes the selected variant.
fn encode_enum(variants: &[Variant], optimization: &TokenStream) -> TokenStream {
    let max = (variants.len() - 1) as i128;

    let arms = variants
        .iter()
        .enumerate()
        .map(|(index, variant)| encode_variant(variant, index as u64, max, optimization));

    quote! {
        match self {
            #(#arms,)*
        }
    }
}

/// Encodes a variant's tag followed by its fields.
fn encode_variant(
    variant: &Variant,
    tag: u64,
    max: i128,
    optimization: &TokenStream,
) -> TokenStream {
    let ident = &variant.ident;

    let tag = quote! {
        ::kata::constraints::range::encode(
            &#tag,
            0,
            #max,
            #optimization,
            writer,
        )?;
    };

    match &variant.fields {
        Fields::Named(fields) => {
            let bindings = variant_bindings(fields.len());
            let names = fields.iter().map(|field| &field.ident);

            let operations = fields
                .iter()
                .zip(&bindings)
                .map(|(field, binding)| encode_field(field, quote!(#binding), optimization));

            quote! {
                Self::#ident {
                    #(#names: #bindings,)*
                } => {
                    #tag
                    #(#operations)*
                }
            }
        }
        Fields::Unnamed(fields) => {
            let bindings = variant_bindings(fields.len());

            let operations = fields
                .iter()
                .zip(&bindings)
                .map(|(field, binding)| encode_field(field, quote!(#binding), optimization));

            quote! {
                Self::#ident(#(#bindings),*) => {
                    #tag
                    #(#operations)*
                }
            }
        }
        Fields::Unit => {
            quote! {
                Self::#ident => {
                    #tag
                }
            }
        }
    }
}

/// Creates bindings for variant fields without using their
/// original names as local variables.
fn variant_bindings(count: usize) -> Vec<Ident> {
    (0..count)
        .map(|index| Ident::new(&format!("__kata_field_{index}"), Span::mixed_site()))
        .collect()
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
