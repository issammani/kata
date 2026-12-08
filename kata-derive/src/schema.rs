use syn::{Generics, Ident, Type};

/// A type described by a Kata schema.
pub(crate) struct Schema {
    pub(crate) ident: Ident,
    pub(crate) generics: Generics,
    pub(crate) optimization: Optimization,
    pub(crate) data: Data,
}

/// The structure of a type described by a schema.
pub(crate) enum Data {
    Struct(Fields),
    Enum(Vec<Variant>),
}

/// A variant of an enum.
pub(crate) struct Variant {
    pub(crate) ident: Ident,
    pub(crate) fields: Fields,
}

/// The structure of a type's fields.
pub(crate) enum Fields {
    Named(Vec<Field>),
    Unnamed(Vec<Field>),
    Unit,
}

/// A field participating in encoding and decoding.
pub(crate) struct Field {
    pub(crate) ident: Option<Ident>,
    pub(crate) ty: Type,
    pub(crate) constraint: Option<Constraint>,
}

/// A restriction on a field's encoded representation.
pub(crate) enum Constraint {
    Range { min: i128, max: i128 },
    MaxLength { max: u64 },
}

/// Determines how encoded representations are optimized.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Optimization {
    #[default]
    Size,
    Speed,
}
