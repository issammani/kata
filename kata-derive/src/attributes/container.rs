use syn::{Attribute, LitStr, Result};

use crate::schema::Optimization;

/// Parses container-level kata attributes.
pub(crate) fn parse(attributes: &[Attribute]) -> Result<Optimization> {
    let mut optimization = None;

    for attribute in attributes {
        if !attribute.path().is_ident("kata") {
            continue;
        }

        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("optimize") {
                if optimization.is_some() {
                    return Err(meta.error("duplicate optimization attribute"));
                }

                let value: LitStr = meta.value()?.parse()?;

                optimization = Some(match value.value().as_str() {
                    "size" => Optimization::Size,
                    "speed" => Optimization::Speed,
                    _ => {
                        return Err(syn::Error::new(
                            value.span(),
                            "expected \"size\" or \"speed\"",
                        ));
                    }
                });

                Ok(())
            } else {
                Err(meta.error("unsupported container attribute"))
            }
        })?;
    }

    Ok(optimization.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    #[test]
    fn defaults_to_size() {
        assert_eq!(parse(&[]).unwrap(), Optimization::Size);
    }

    #[test]
    fn parses_size_optimization() {
        let attributes = [parse_quote!(#[kata(optimize = "size")])];

        assert_eq!(parse(&attributes).unwrap(), Optimization::Size);
    }

    #[test]
    fn parses_speed_optimization() {
        let attributes = [parse_quote!(#[kata(optimize = "speed")])];

        assert_eq!(parse(&attributes).unwrap(), Optimization::Speed);
    }

    #[test]
    fn ignores_unrelated_attributes() {
        let attributes = [
            parse_quote!(#[derive(Debug)]),
            parse_quote!(#[kata(optimize = "speed")]),
        ];

        assert_eq!(parse(&attributes).unwrap(), Optimization::Speed);
    }

    #[test]
    fn rejects_invalid_optimization() {
        let attributes = [parse_quote!(#[kata(optimize = "fast")])];

        assert!(parse(&attributes).is_err());
    }

    #[test]
    fn rejects_duplicate_optimization() {
        let attributes = [
            parse_quote!(#[kata(optimize = "size")]),
            parse_quote!(#[kata(optimize = "speed")]),
        ];

        assert!(parse(&attributes).is_err());
    }

    #[test]
    fn rejects_unknown_attributes() {
        let attributes = [parse_quote!(#[kata(unknown = "value")])];

        assert!(parse(&attributes).is_err());
    }
}
