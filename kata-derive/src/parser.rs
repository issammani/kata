use syn::{Data, DeriveInput, Error, Result};

use crate::attributes::container;
use crate::schema::{Field, Fields, Schema};

/// Converts a Rust type declaration into a Kata schema.
pub(crate) fn parse(input: DeriveInput) -> Result<Schema> {
    let optimization = container::parse(&input.attrs)?;

    let fields = match input.data {
        Data::Struct(data) => parse_fields(data.fields),
        Data::Enum(_) => {
            return Err(Error::new_spanned(
                &input.ident,
                "enum encoding is not supported yet",
            ));
        }
        Data::Union(_) => {
            return Err(Error::new_spanned(&input.ident, "unions cannot be encoded"));
        }
    };

    Ok(Schema {
        ident: input.ident,
        generics: input.generics,
        optimization,
        fields,
    })
}

/// Converts Rust struct fields into their schema representation.
fn parse_fields(fields: syn::Fields) -> Fields {
    match fields {
        syn::Fields::Named(fields) => {
            Fields::Named(fields.named.into_iter().map(parse_field).collect())
        }
        syn::Fields::Unnamed(fields) => {
            Fields::Unnamed(fields.unnamed.into_iter().map(parse_field).collect())
        }
        syn::Fields::Unit => Fields::Unit,
    }
}

/// Preserves a field's identity and Rust type without interpreting
/// its underlying representation.
fn parse_field(field: syn::Field) -> Field {
    Field {
        ident: field.ident,
        ty: field.ty,
        constraint: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Optimization;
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

        let Fields::Named(fields) = schema.fields else {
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

        let Fields::Unnamed(fields) = schema.fields else {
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

        assert!(matches!(schema.fields, Fields::Unit));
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
    fn rejects_enums() {
        let input = parse_quote! {
            enum Request {
                Get,
                Put,
            }
        };

        assert!(parse(input).is_err());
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
}
