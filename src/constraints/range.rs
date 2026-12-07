use crate::{Error, Optimization, Reader, Writer};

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

/// Encodes a value as an offset from the minimum of an
/// inclusive range.
///
/// For example, encoding 25 within 20..=27:
///
/// ```text
/// Range:   20 21 22 23 24 25 26 27
/// Offsets:  0  1  2  3  4  5  6  7
///                          │
///                       101
/// ```
///
/// The encoded width is determined by the range's span
/// and the selected optimization strategy.
pub fn encode<T: Range>(
    value: &T,
    min: i128,
    max: i128,
    optimization: Optimization,
    writer: &mut Writer<'_>,
) -> Result<(), Error> {
    let span = validate::<T>(min, max)?;
    let value = value.to_integer();

    if !(min..=max).contains(&value) {
        return Err(Error::ValueOutOfRange);
    }

    let offset = (value - min) as u64;
    let width = optimization.width(span);

    writer.write_bits(offset, width)
}

/// Decodes an offset and reconstructs the original value
/// by adding it to the minimum of the range.
///
/// Offsets exceeding the range's span are invalid, even
/// if they fit within the encoded bit width.
pub fn decode<T: Range>(
    min: i128,
    max: i128,
    optimization: Optimization,
    reader: &mut Reader<'_>,
) -> Result<T, Error> {
    let span = validate::<T>(min, max)?;
    let width = optimization.width(span);
    let offset = reader.read_bits(width)?;

    if offset > span {
        return Err(Error::ValueOutOfRange);
    }

    T::from_integer(min + i128::from(offset))
}

/// Validates the range against the type's supported bounds
/// and returns its maximum offset.
///
/// Checked arithmetic ensures that custom types cannot
/// cause an overflow when calculating the span.
fn validate<T: Range>(min: i128, max: i128) -> Result<u64, Error> {
    if min > max || min < T::MIN || max > T::MAX {
        return Err(Error::InvalidRange);
    }

    let span = max.checked_sub(min).ok_or(Error::InvalidRange)?;

    u64::try_from(span).map_err(|_| Error::InvalidRange)
}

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

    #[test]
    fn constrained_range_round_trip() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        encode(&85u8, 0, 100, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.position(), 7);
        assert_eq!(writer.as_bytes(), &[0b1010_1010]);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            decode::<u8>(0, 100, Optimization::Size, &mut reader),
            Ok(85)
        );
    }

    #[test]
    fn signed_range_round_trip() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        encode(&15i16, -20, 40, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.position(), 6);
        assert_eq!(writer.as_bytes(), &[0b1000_1100]);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            decode::<i16>(-20, 40, Optimization::Size, &mut reader),
            Ok(15)
        );
    }

    #[test]
    fn speed_optimization_uses_native_width() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        encode(&1000u16, 0, 1000, Optimization::Speed, &mut writer).unwrap();

        assert_eq!(writer.position(), 16);
        assert_eq!(writer.as_bytes(), &[0x03, 0xE8]);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            decode::<u16>(0, 1000, Optimization::Speed, &mut reader),
            Ok(1000)
        );
    }

    #[test]
    fn singleton_range_requires_no_bits() {
        let mut buffer = [];
        let mut writer = Writer::new(&mut buffer);

        encode(&42u8, 42, 42, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.position(), 0);

        let mut reader = Reader::new(&[]);

        assert_eq!(
            decode::<u8>(42, 42, Optimization::Size, &mut reader),
            Ok(42)
        );

        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn rejects_invalid_ranges() {
        assert_eq!(validate::<u8>(10, 0), Err(Error::InvalidRange));
        assert_eq!(validate::<u8>(-1, 100), Err(Error::InvalidRange));
        assert_eq!(validate::<u8>(0, 256), Err(Error::InvalidRange));
    }

    #[test]
    fn rejects_values_outside_range() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(
            encode(&101u8, 0, 100, Optimization::Size, &mut writer),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(writer.position(), 0);

        let mut reader = Reader::new(&[0b1110_0000]);

        assert_eq!(
            decode::<u8>(0, 5, Optimization::Size, &mut reader),
            Err(Error::ValueOutOfRange)
        );
    }
}
