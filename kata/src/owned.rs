use alloc::{string::String, vec::Vec};

use crate::constraints::range;
use crate::{Decode, DecodeLength, Encode, EncodeLength, Error, Optimization, Reader, Writer};

/// Encodes a vector using its element count followed by
/// the encoded elements.
///
/// ```text
/// Vec<T>:  length | encoded T | encoded T | ...
/// ```
impl<T: Encode> Encode for Vec<T> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        self.encode_bounded(u64::MAX, Optimization::Size, writer)
    }
}

impl<'a, T: Decode<'a>> Decode<'a> for Vec<T> {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        Self::decode_bounded(u64::MAX, Optimization::Size, reader)
    }
}

impl<T: Encode> EncodeLength for Vec<T> {
    fn encode_bounded(
        &self,
        max: u64,
        optimization: Optimization,
        writer: &mut Writer<'_>,
    ) -> Result<(), Error> {
        let len = u64::try_from(self.len()).map_err(|_| Error::LengthOverflow)?;

        range::encode(&len, 0, i128::from(max), optimization, writer)?;

        for value in self {
            value.encode_to(writer)?;
        }

        Ok(())
    }
}

impl<'a, T: Decode<'a>> DecodeLength<'a> for Vec<T> {
    fn decode_bounded(
        max: u64,
        optimization: Optimization,
        reader: &mut Reader<'a>,
    ) -> Result<Self, Error> {
        let len: u64 = range::decode(0, i128::from(max), optimization, reader)?;
        let len = usize::try_from(len).map_err(|_| Error::LengthOverflow)?;

        let mut values = Vec::new();

        for _ in 0..len {
            let value = T::decode_from(reader)?;

            values.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
            values.push(value);
        }

        Ok(values)
    }
}

/// Encodes a string using its UTF-8 byte representation.
///
/// The length represents the number of bytes, not the
/// number of Unicode characters.
impl Encode for String {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        self.as_bytes().encode_to(writer)
    }
}

impl<'a> Decode<'a> for String {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        let bytes = <&[u8]>::decode_from(reader)?;

        decode_string(bytes)
    }
}

impl EncodeLength for String {
    fn encode_bounded(
        &self,
        max: u64,
        optimization: Optimization,
        writer: &mut Writer<'_>,
    ) -> Result<(), Error> {
        self.as_bytes().encode_bounded(max, optimization, writer)
    }
}

impl<'a> DecodeLength<'a> for String {
    fn decode_bounded(
        max: u64,
        optimization: Optimization,
        reader: &mut Reader<'a>,
    ) -> Result<Self, Error> {
        let bytes = <&[u8]>::decode_bounded(max, optimization, reader)?;

        decode_string(bytes)
    }
}

/// Validates UTF-8 before allocating an owned string.
fn decode_string(bytes: &[u8]) -> Result<String, Error> {
    let value = core::str::from_utf8(bytes).map_err(|_| Error::InvalidUtf8)?;

    let mut string = String::new();

    string
        .try_reserve(value.len())
        .map_err(|_| Error::AllocationFailed)?;

    string.push_str(value);

    Ok(string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode_into};
    use alloc::vec;

    #[test]
    fn vector_round_trip() {
        let original = vec![10u16, 20, 30];
        let mut buffer = [0u8; 14];

        assert_eq!(encode_into(&original, &mut buffer), Ok(14));

        assert_eq!(buffer, [0, 0, 0, 0, 0, 0, 0, 3, 0, 10, 0, 20, 0, 30]);

        assert_eq!(decode::<Vec<u16>>(&buffer), Ok(original));
    }

    #[test]
    fn bounded_vector_is_bit_packed() {
        let original = vec![true, false, true];
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        original
            .encode_bounded(7, Optimization::Size, &mut writer)
            .unwrap();

        // Length:   011
        // Elements: 101
        assert_eq!(writer.position(), 6);
        assert_eq!(writer.as_bytes(), &[0b0111_0100]);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            Vec::<bool>::decode_bounded(7, Optimization::Size, &mut reader),
            Ok(original)
        );
    }

    #[test]
    fn bounded_vector_rejects_excess_elements() {
        let original = vec![1u8, 2, 3];
        let mut buffer = [0u8; 4];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(
            original.encode_bounded(2, Optimization::Size, &mut writer),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(writer.position(), 0);
    }

    #[test]
    fn vector_rejects_truncated_elements() {
        let buffer = [0, 0, 0, 0, 0, 0, 0, 3, 1, 2];

        assert_eq!(decode::<Vec<u8>>(&buffer), Err(Error::UnexpectedEof));
    }

    #[test]
    fn string_round_trip() {
        let original = String::from("こんにちは");
        let mut buffer = [0u8; 23];

        assert_eq!(encode_into(&original, &mut buffer), Ok(23));
        assert_eq!(decode::<String>(&buffer), Ok(original));
    }

    #[test]
    fn bounded_string_round_trip() {
        let original = String::from("hello");
        let mut buffer = [0u8; 6];
        let mut writer = Writer::new(&mut buffer);

        original
            .encode_bounded(255, Optimization::Size, &mut writer)
            .unwrap();

        assert_eq!(writer.as_bytes(), b"\x05hello");

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            String::decode_bounded(255, Optimization::Size, &mut reader),
            Ok(original)
        );
    }

    #[test]
    fn string_rejects_invalid_utf8() {
        let buffer = [0, 0, 0, 0, 0, 0, 0, 1, 0xFF];

        assert_eq!(decode::<String>(&buffer), Err(Error::InvalidUtf8));
    }
}
