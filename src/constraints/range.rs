use crate::Error;

/// A type that can be represented as an integer within
/// a finite range.
///
/// Implementing this trait allows a type to participate in
/// range-constrained encoding and decoding.
///
/// The integer representation must preserve the value:
///
/// ```text
/// Original value
///       │
///  to_integer()
///       │
///     i128
///       │
/// from_integer()
///       │
/// Original value
/// ```
///
/// Implementations must ensure that their integer
/// representations fall between MIN and MAX, inclusive.
///
/// Values within those bounds may still be rejected by
/// from_integer if the type cannot represent them.
pub trait Range: Sized {
    /// The minimum integer representation supported by the type.
    const MIN: i128;

    /// The maximum integer representation supported by the type.
    const MAX: i128;

    /// Converts the value into its integer representation.
    fn to_integer(&self) -> i128;

    /// Reconstructs a value from its integer representation.
    ///
    /// Returns an error if the integer cannot be represented
    /// by the target type.
    fn from_integer(value: i128) -> Result<Self, Error>;
}

/// Implements the Range capability for native integer types.
///
/// All supported integer types can be represented losslessly
/// as i128, including the full range of u64.
macro_rules! impl_range {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl Range for $ty {
                const MIN: i128 = <$ty>::MIN as i128;
                const MAX: i128 = <$ty>::MAX as i128;

                fn to_integer(&self) -> i128 {
                    i128::from(*self)
                }

                fn from_integer(value: i128) -> Result<Self, Error> {
                    Self::try_from(value)
                        .map_err(|_| Error::ValueOutOfRange)
                }
            }
        )+
    };
}

impl_range!(u8, u16, u32, u64, i8, i16, i32, i64,);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_integer_bounds() {
        assert_eq!(<u8 as Range>::MIN, 0);
        assert_eq!(<u8 as Range>::MAX, i128::from(u8::MAX));

        assert_eq!(<u16 as Range>::MIN, 0);
        assert_eq!(<u16 as Range>::MAX, i128::from(u16::MAX));

        assert_eq!(<u32 as Range>::MIN, 0);
        assert_eq!(<u32 as Range>::MAX, i128::from(u32::MAX));

        assert_eq!(<u64 as Range>::MIN, 0);
        assert_eq!(<u64 as Range>::MAX, i128::from(u64::MAX));
    }

    #[test]
    fn signed_integer_bounds() {
        assert_eq!(<i8 as Range>::MIN, i128::from(i8::MIN));
        assert_eq!(<i8 as Range>::MAX, i128::from(i8::MAX));

        assert_eq!(<i16 as Range>::MIN, i128::from(i16::MIN));
        assert_eq!(<i16 as Range>::MAX, i128::from(i16::MAX));

        assert_eq!(<i32 as Range>::MIN, i128::from(i32::MIN));
        assert_eq!(<i32 as Range>::MAX, i128::from(i32::MAX));

        assert_eq!(<i64 as Range>::MIN, i128::from(i64::MIN));
        assert_eq!(<i64 as Range>::MAX, i128::from(i64::MAX));
    }

    #[test]
    fn unsigned_integer_converts_to_integer() {
        assert_eq!(42u8.to_integer(), 42);
        assert_eq!(1000u16.to_integer(), 1000);
        assert_eq!(100_000u32.to_integer(), 100_000);
        assert_eq!(u64::MAX.to_integer(), i128::from(u64::MAX));
    }

    #[test]
    fn signed_integer_converts_to_integer() {
        assert_eq!((-42i8).to_integer(), -42);
        assert_eq!((-1000i16).to_integer(), -1000);
        assert_eq!((-100_000i32).to_integer(), -100_000);
        assert_eq!(i64::MIN.to_integer(), i128::from(i64::MIN));
    }

    #[test]
    fn unsigned_integer_converts_from_integer() {
        assert_eq!(u8::from_integer(42), Ok(42));
        assert_eq!(u16::from_integer(1000), Ok(1000));
        assert_eq!(u32::from_integer(100_000), Ok(100_000));

        assert_eq!(u64::from_integer(i128::from(u64::MAX)), Ok(u64::MAX));
    }

    #[test]
    fn signed_integer_converts_from_integer() {
        assert_eq!(i8::from_integer(-42), Ok(-42));
        assert_eq!(i16::from_integer(-1000), Ok(-1000));
        assert_eq!(i32::from_integer(-100_000), Ok(-100_000));

        assert_eq!(i64::from_integer(i128::from(i64::MIN)), Ok(i64::MIN));
    }

    #[test]
    fn unsigned_integer_rejects_negative_value() {
        assert_eq!(u8::from_integer(-1), Err(Error::ValueOutOfRange));
        assert_eq!(u16::from_integer(-1), Err(Error::ValueOutOfRange));
        assert_eq!(u32::from_integer(-1), Err(Error::ValueOutOfRange));
        assert_eq!(u64::from_integer(-1), Err(Error::ValueOutOfRange));
    }

    #[test]
    fn unsigned_integer_rejects_value_above_maximum() {
        assert_eq!(
            u8::from_integer(i128::from(u8::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            u16::from_integer(i128::from(u16::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            u32::from_integer(i128::from(u32::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            u64::from_integer(i128::from(u64::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );
    }

    #[test]
    fn signed_integer_rejects_value_below_minimum() {
        assert_eq!(
            i8::from_integer(i128::from(i8::MIN) - 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i16::from_integer(i128::from(i16::MIN) - 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i32::from_integer(i128::from(i32::MIN) - 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i64::from_integer(i128::from(i64::MIN) - 1),
            Err(Error::ValueOutOfRange)
        );
    }

    #[test]
    fn signed_integer_rejects_value_above_maximum() {
        assert_eq!(
            i8::from_integer(i128::from(i8::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i16::from_integer(i128::from(i16::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i32::from_integer(i128::from(i32::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(
            i64::from_integer(i128::from(i64::MAX) + 1),
            Err(Error::ValueOutOfRange)
        );
    }

    fn assert_round_trip<T>(value: T)
    where
        T: Range + PartialEq + core::fmt::Debug,
    {
        let integer = value.to_integer();
        let reconstructed = T::from_integer(integer).unwrap();

        assert_eq!(reconstructed, value);
    }

    #[test]
    fn unsigned_integer_boundaries_round_trip() {
        assert_round_trip(u8::MIN);
        assert_round_trip(u8::MAX);

        assert_round_trip(u16::MIN);
        assert_round_trip(u16::MAX);

        assert_round_trip(u32::MIN);
        assert_round_trip(u32::MAX);

        assert_round_trip(u64::MIN);
        assert_round_trip(u64::MAX);
    }

    #[test]
    fn signed_integer_boundaries_round_trip() {
        assert_round_trip(i8::MIN);
        assert_round_trip(i8::MAX);

        assert_round_trip(i16::MIN);
        assert_round_trip(i16::MAX);

        assert_round_trip(i32::MIN);
        assert_round_trip(i32::MAX);

        assert_round_trip(i64::MIN);
        assert_round_trip(i64::MAX);
    }

    #[test]
    fn type_alias_inherits_range_capability() {
        type Temperature = i16;

        assert_eq!(Temperature::from_integer(-20), Ok(-20));

        let value: Temperature = 25;

        assert_eq!(value.to_integer(), 25);
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Percentage(u8);

    impl Range for Percentage {
        const MIN: i128 = 0;
        const MAX: i128 = 100;

        fn to_integer(&self) -> i128 {
            i128::from(self.0)
        }

        fn from_integer(value: i128) -> Result<Self, Error> {
            if !(Self::MIN..=Self::MAX).contains(&value) {
                return Err(Error::ValueOutOfRange);
            }

            Ok(Self(value as u8))
        }
    }

    #[test]
    fn custom_type_supports_range_capability() {
        assert_eq!(Percentage::MIN, 0);
        assert_eq!(Percentage::MAX, 100);

        assert_round_trip(Percentage(85));
    }

    #[test]
    fn custom_type_rejects_invalid_values() {
        assert_eq!(Percentage::from_integer(101), Err(Error::ValueOutOfRange));

        assert_eq!(Percentage::from_integer(-1), Err(Error::ValueOutOfRange));
    }
}
