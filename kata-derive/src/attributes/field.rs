use syn::parse::ParseStream;
use syn::{Attribute, Error, LitInt, Result, Token};

use crate::schema::Constraint;

/// Parses field-level Kata attributes.
pub(crate) fn parse(attributes: &[Attribute]) -> Result<Option<Constraint>> {
    let mut constraint = None;

    for attribute in attributes {
        if !attribute.path().is_ident("kata") {
            continue;
        }

        attribute.parse_nested_meta(|meta| {
            if constraint.is_some() {
                return Err(meta.error("multiple constraints on a single field"));
            }

            let value = if meta.path.is_ident("range") {
                parse_range(meta.value()?)?
            } else if meta.path.is_ident("max_len") {
                parse_max_length(meta.value()?)?
            } else {
                return Err(meta.error("unsupported field attribute"));
            };

            constraint = Some(value);

            Ok(())
        })?;
    }

    Ok(constraint)
}

/// Parses an inclusive integer range.
fn parse_range(input: ParseStream<'_>) -> Result<Constraint> {
    let min = parse_integer(input)?;

    input.parse::<Token![..=]>()?;

    let max = parse_integer(input)?;

    if min > max {
        return Err(input.error("range minimum exceeds maximum"));
    }

    Ok(Constraint::Range { min, max })
}

/// Parses a maximum length as an unsigned integer.
fn parse_max_length(input: ParseStream<'_>) -> Result<Constraint> {
    let literal: LitInt = input.parse()?;
    let max = literal.base10_parse::<u64>()?;

    Ok(Constraint::MaxLength { max })
}

/// Parses an integer literal with an optional negative sign.
///
/// The magnitude is parsed separately so the full signed
/// i128 range can be represented.
fn parse_integer(input: ParseStream<'_>) -> Result<i128> {
    let negative = if input.peek(Token![-]) {
        input.parse::<Token![-]>()?;
        true
    } else {
        false
    };

    let literal: LitInt = input.parse()?;
    let magnitude = literal.base10_parse::<u128>()?;

    if negative && magnitude == i128::MIN.unsigned_abs() {
        return Ok(i128::MIN);
    }

    let value = i128::try_from(magnitude)
        .map_err(|_| Error::new(literal.span(), "integer exceeds supported range"))?;

    Ok(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    #[test]
    fn defaults_to_no_constraint() {
        assert!(parse(&[]).unwrap().is_none());
    }

    #[test]
    fn parses_unsigned_range() {
        let attributes = [parse_quote!(#[kata(range = 0..=100)])];

        assert!(matches!(
            parse(&attributes).unwrap(),
            Some(Constraint::Range { min: 0, max: 100 })
        ));
    }

    #[test]
    fn parses_signed_range() {
        let attributes = [parse_quote!(#[kata(range = -20..=40)])];

        assert!(matches!(
            parse(&attributes).unwrap(),
            Some(Constraint::Range { min: -20, max: 40 })
        ));
    }

    #[test]
    fn parses_max_length() {
        let attributes = [parse_quote!(#[kata(max_len = 255)])];

        assert!(matches!(
            parse(&attributes).unwrap(),
            Some(Constraint::MaxLength { max: 255 })
        ));
    }

    #[test]
    fn rejects_invalid_ranges() {
        let reversed = [parse_quote!(#[kata(range = 100..=0)])];
        let exclusive = [parse_quote!(#[kata(range = 0..100)])];

        assert!(parse(&reversed).is_err());
        assert!(parse(&exclusive).is_err());
    }

    #[test]
    fn rejects_multiple_constraints() {
        let attributes = [
            parse_quote!(#[kata(range = 0..=100)]),
            parse_quote!(#[kata(max_len = 255)]),
        ];

        assert!(parse(&attributes).is_err());
    }

    #[test]
    fn rejects_invalid_field_attributes() {
        let unknown = [parse_quote!(#[kata(unknown = 42)])];
        let negative = [parse_quote!(#[kata(max_len = -1)])];

        assert!(parse(&unknown).is_err());
        assert!(parse(&negative).is_err());
    }
}
