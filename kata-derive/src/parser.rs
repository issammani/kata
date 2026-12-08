use syn::{DeriveInput, Error, Result};

use crate::attributes::{container, field};
use crate::schema::{Data, Field, Fields, Schema, Variant};

/// Converts a Rust type declaration into a Kata schema.
pub(crate) fn parse(input: DeriveInput) -> Result<Schema> {
    let optimization = container::parse(&input.attrs)?;

    let data = match input.data {
        syn::Data::Struct(data) => Data::Struct(parse_fields(data.fields)?),
        syn::Data::Enum(data) => Data::Enum(parse_variants(data)?),
        syn::Data::Union(_) => {
            return Err(Error::new_spanned(&input.ident, "unions cannot be encoded"));
        }
    };

    Ok(Schema {
        ident: input.ident,
        generics: input.generics,
        optimization,
        data,
    })
}

/// Converts Rust enum variants into their schema representation.
fn parse_variants(data: syn::DataEnum) -> Result<Vec<Variant>> {
    if data.variants.is_empty() {
        return Err(Error::new(
            data.enum_token.span,
            "empty enums cannot be encoded",
        ));
    }

    data.variants.into_iter().map(parse_variant).collect()
}

/// Preserves a variant's identity and fields.
fn parse_variant(variant: syn::Variant) -> Result<Variant> {
    if let Some((_, discriminant)) = &variant.discriminant {
        return Err(Error::new_spanned(
            discriminant,
            "explicit enum discriminants are not supported",
        ));
    }

    for attribute in &variant.attrs {
        if attribute.path().is_ident("kata") {
            return Err(Error::new_spanned(
                attribute,
                "variant attributes are not supported",
            ));
        }
    }

    Ok(Variant {
        ident: variant.ident,
        fields: parse_fields(variant.fields)?,
    })
}

/// Converts Rust struct fields into their schema representation.
fn parse_fields(fields: syn::Fields) -> Result<Fields> {
    match fields {
        syn::Fields::Named(fields) => {
            let fields = fields
                .named
                .into_iter()
                .map(parse_field)
                .collect::<Result<Vec<_>>>()?;

            Ok(Fields::Named(fields))
        }
        syn::Fields::Unnamed(fields) => {
            let fields = fields
                .unnamed
                .into_iter()
                .map(parse_field)
                .collect::<Result<Vec<_>>>()?;

            Ok(Fields::Unnamed(fields))
        }
        syn::Fields::Unit => Ok(Fields::Unit),
    }
}

/// Preserves a field's identity and Rust type without interpreting
/// its underlying representation.
fn parse_field(field: syn::Field) -> Result<Field> {
    let constraint = field::parse(&field.attrs)?;

    Ok(Field {
        ident: field.ident,
        ty: field.ty,
        constraint,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Constraint, Optimization};
    use syn::parse_quote;

    #[test]
    fn parses_named_struct() {
        let input = parse_quote! {
            struct Battery {
                level: u8,
                charging: bool,
            }
        };

        let schema = parse(input).unwrap();

        assert_eq!(schema.ident, "Battery");
        assert_eq!(schema.optimization, Optimization::Size);

        let Data::Struct(Fields::Named(fields)) = schema.data else {
            panic!("expected named fields");
        };

        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].ident.as_ref().unwrap(), "level");
        assert_eq!(fields[1].ident.as_ref().unwrap(), "charging");
        assert!(fields[0].constraint.is_none());
    }

    #[test]
    fn parses_tuple_struct() {
        let input = parse_quote! {
            struct Position(u16, u16);
        };

        let schema = parse(input).unwrap();

        let Data::Struct(Fields::Unnamed(fields)) = schema.data else {
            panic!("expected unnamed fields");
        };

        assert_eq!(fields.len(), 2);
        assert!(fields[0].ident.is_none());
        assert!(fields[1].ident.is_none());
    }

    #[test]
    fn parses_unit_struct() {
        let input = parse_quote! {
            struct Empty;
        };

        let schema = parse(input).unwrap();

        assert!(matches!(schema.data, Data::Struct(Fields::Unit)));
    }

    #[test]
    fn preserves_generics_and_lifetimes() {
        let input = parse_quote! {
            struct Payload<'a, T> {
                bytes: &'a [u8],
                value: T,
            }
        };

        let schema = parse(input).unwrap();

        assert_eq!(schema.generics.params.len(), 2);
    }

    #[test]
    fn parses_enum_variants() {
        let input = parse_quote! {
            enum Request {
                Ping,
                Get(u32),
                Put {
                    key: u32,
                    value: u64,
                },
            }
        };

        let schema = parse(input).unwrap();

        let Data::Enum(variants) = schema.data else {
            panic!("expected enum");
        };

        assert_eq!(variants.len(), 3);

        assert_eq!(variants[0].ident, "Ping");
        assert!(matches!(variants[0].fields, Fields::Unit));

        assert_eq!(variants[1].ident, "Get");

        let Fields::Unnamed(fields) = &variants[1].fields else {
            panic!("expected unnamed fields");
        };

        assert_eq!(fields.len(), 1);

        assert_eq!(variants[2].ident, "Put");

        let Fields::Named(fields) = &variants[2].fields else {
            panic!("expected named fields");
        };

        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].ident.as_ref().unwrap(), "key");
        assert_eq!(fields[1].ident.as_ref().unwrap(), "value");
    }

    #[test]
    fn rejects_unions() {
        let input = parse_quote! {
            union Value {
                integer: u32,
                bytes: [u8; 4],
            }
        };

        assert!(parse(input).is_err());
    }

    #[test]
    fn preserves_container_optimization() {
        let input = parse_quote! {
            #[kata(optimize = "speed")]
            struct Battery {
                level: u8,
                charging: bool,
            }
        };

        let schema = parse(input).unwrap();

        assert_eq!(schema.optimization, Optimization::Speed);
    }

    #[test]
    fn preserves_field_constraints() {
        let input = parse_quote! {
            struct Message<'a> {
                #[kata(range = 0..=100)]
                level: u8,

                #[kata(max_len = 255)]
                payload: &'a [u8],

                enabled: bool,
            }
        };

        let schema = parse(input).unwrap();

        let Data::Struct(Fields::Named(fields)) = schema.data else {
            panic!("expected named fields");
        };

        assert!(matches!(
            fields[0].constraint,
            Some(Constraint::Range { min: 0, max: 100 })
        ));

        assert!(matches!(
            fields[1].constraint,
            Some(Constraint::MaxLength { max: 255 })
        ));

        assert!(fields[2].constraint.is_none());
    }

    #[test]
    fn preserves_enum_field_constraints() {
        let input = parse_quote! {
            enum Request<'a> {
                Get(#[kata(max_len = 255)] &'a [u8]),

                Set {
                    #[kata(range = 0..=100)]
                    value: u8,
                },
            }
        };

        let schema = parse(input).unwrap();

        assert_eq!(schema.generics.params.len(), 1);

        let Data::Enum(variants) = schema.data else {
            panic!("expected enum");
        };

        let Fields::Unnamed(fields) = &variants[0].fields else {
            panic!("expected unnamed fields");
        };

        assert!(matches!(
            fields[0].constraint,
            Some(Constraint::MaxLength { max: 255 })
        ));

        let Fields::Named(fields) = &variants[1].fields else {
            panic!("expected named fields");
        };

        assert!(matches!(
            fields[0].constraint,
            Some(Constraint::Range { min: 0, max: 100 })
        ));
    }

    #[test]
    fn rejects_empty_enums() {
        let input = parse_quote! {
            enum Empty {}
        };

        assert!(parse(input).is_err());
    }

    #[test]
    fn rejects_explicit_discriminants() {
        let input = parse_quote! {
            enum Status {
                Ready = 1,
                Busy = 2,
            }
        };

        assert!(parse(input).is_err());
    }

    #[test]
    fn rejects_variant_attributes() {
        let input = parse_quote! {
            enum Status {
                #[kata(range = 0..=10)]
                Ready,
            }
        };

        assert!(parse(input).is_err());
    }
}
