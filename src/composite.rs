use crate::{Decode, Encode, Error, Reader, Writer};

/// Encodes an optional value using a single presence bit.
///
/// ```text
/// None:     0
/// Some(T):  1 | encoded T
/// ```
impl<T: Encode> Encode for Option<T> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        match self {
            Some(value) => {
                writer.write_bit(true)?;
                value.encode_to(writer)
            }
            None => writer.write_bit(false),
        }
    }
}

impl<'a, T: Decode<'a>> Decode<'a> for Option<T> {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        if reader.read_bit()? {
            Ok(Some(T::decode_from(reader)?))
        } else {
            Ok(None)
        }
    }
}

/// Encodes a fixed-size array without a length prefix.
///
/// The number of elements is already known through the
/// array's type.
///
/// ```text
/// [T; 3]:  encoded T | encoded T | encoded T
/// ```
impl<T: Encode, const N: usize> Encode for [T; N] {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        for value in self {
            value.encode_to(writer)?;
        }

        Ok(())
    }
}

impl<'a, T: Decode<'a>, const N: usize> Decode<'a> for [T; N] {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        let mut values: [Option<T>; N] = core::array::from_fn(|_| None);

        for value in &mut values {
            *value = Some(T::decode_from(reader)?);
        }

        Ok(values.map(Option::unwrap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode_into};

    #[test]
    fn none_encodes_as_single_bit() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        None::<u8>.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 1);
        assert_eq!(writer.as_bytes(), &[0]);

        assert_eq!(decode::<Option<u8>>(&buffer), Ok(None));
    }

    #[test]
    fn some_encodes_presence_and_value() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        Some(42u8).encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 9);
        assert_eq!(writer.as_bytes(), &[0x95, 0x00]);

        assert_eq!(decode::<Option<u8>>(&buffer), Ok(Some(42)));
    }

    #[test]
    fn option_rejects_missing_value() {
        assert_eq!(decode::<Option<u8>>(&[0x80]), Err(Error::UnexpectedEof));
    }

    #[test]
    fn fixed_array_encodes_without_length_prefix() {
        let original = [10u16, 20, 30];
        let mut buffer = [0u8; 6];

        assert_eq!(encode_into(&original, &mut buffer), Ok(6));
        assert_eq!(buffer, [0, 10, 0, 20, 0, 30]);

        assert_eq!(decode::<[u16; 3]>(&buffer), Ok(original));
    }

    #[test]
    fn boolean_array_is_bit_packed() {
        let original = [true, false, true, true];
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        original.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 4);
        assert_eq!(writer.as_bytes(), &[0b1011_0000]);

        assert_eq!(decode::<[bool; 4]>(&buffer), Ok(original));
    }

    #[test]
    fn empty_array_requires_no_bytes() {
        let original: [u8; 0] = [];
        let mut buffer = [];

        assert_eq!(encode_into(&original, &mut buffer), Ok(0));
        assert_eq!(decode::<[u8; 0]>(&buffer), Ok(original));
    }

    #[test]
    fn array_rejects_missing_elements() {
        assert_eq!(decode::<[u8; 3]>(&[1, 2]), Err(Error::UnexpectedEof));
    }

    #[test]
    fn nested_composite_types_round_trip() {
        let original = [Some(true), None, Some(false)];
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        original.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 5);
        assert_eq!(writer.as_bytes(), &[0b1101_0000]);

        assert_eq!(decode::<[Option<bool>; 3]>(&buffer), Ok(original));
    }
}
