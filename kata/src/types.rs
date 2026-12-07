use crate::{Decode, Encode, Error, Reader, Writer};

impl Encode for bool {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        writer.write_bit(*self)
    }

    fn encode_slice(values: &[Self], writer: &mut Writer<'_>) -> Result<(), Error> {
        for chunk in values.chunks(u64::BITS as usize) {
            let mut packed = 0u64;

            for &value in chunk {
                packed = (packed << 1) | u64::from(value);
            }

            writer.write_bits(packed, chunk.len() as u32)?;
        }

        Ok(())
    }
}

impl Decode<'_> for bool {
    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, Error> {
        reader.read_bit()
    }

    fn decode_array<const N: usize>(reader: &mut Reader<'_>) -> Result<[Self; N], Error> {
        let mut values = [false; N];

        for chunk in values.chunks_mut(u64::BITS as usize) {
            let width = chunk.len();
            let packed = reader.read_bits(width as u32)?;

            for (index, value) in chunk.iter_mut().enumerate() {
                let shift = width - index - 1;

                *value = ((packed >> shift) & 1) != 0;
            }
        }

        Ok(values)
    }
}

/// Implements encoding and decoding for unsigned integers.
///
/// Unsigned integers are written using their full native
/// bit width, most significant bit first.
///
/// For example, a u16 containing 0x1234:
///
/// ```text
/// Value: 00010010 00110100
/// Bytes:   0x12     0x34
/// ```
macro_rules! impl_unsigned {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl Encode for $ty {
                fn encode_to(
                    &self,
                    writer: &mut Writer<'_>,
                ) -> Result<(), Error> {
                    writer.write_bits(*self as u64, <$ty>::BITS)
                }
            }

            impl Decode<'_> for $ty {
                fn decode_from(
                    reader: &mut Reader<'_>,
                ) -> Result<Self, Error> {
                    let value = reader.read_bits(<$ty>::BITS)?;

                    Ok(value as Self)
                }
            }
        )+
    };
}

/// Implements encoding and decoding for signed integers.
///
/// Signed integers preserve their two's complement bit
/// representation by converting through the corresponding
/// unsigned integer type.
///
/// For example, an i8 containing -5:
///
/// ```text
/// Signed value:   -5
/// Unsigned bits:  11111011
/// Encoded byte:   0xFB
/// ```
///
/// Converting through u8 rather than directly to u64 avoids
/// extending the sign into the higher bits.
macro_rules! impl_signed {
    ($($signed:ty => $unsigned:ty),+ $(,)?) => {
        $(
            impl Encode for $signed {
                fn encode_to(
                    &self,
                    writer: &mut Writer<'_>,
                ) -> Result<(), Error> {
                    let value = *self as $unsigned;

                    value.encode_to(writer)
                }
            }

            impl Decode<'_> for $signed {
                fn decode_from(
                    reader: &mut Reader<'_>,
                ) -> Result<Self, Error> {
                    let value = <$unsigned>::decode_from(reader)?;

                    Ok(value as Self)
                }
            }
        )+
    };
}

impl_unsigned!(u8, u16, u32, u64);

impl_signed!(
    i8 => u8,
    i16 => u16,
    i32 => u32,
    i64 => u64,
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode_into};

    #[test]
    fn bool_encodes_as_single_bit() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        true.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 1);
        assert_eq!(writer.as_bytes(), &[0b1000_0000]);
    }

    #[test]
    fn bool_decodes_from_single_bit() {
        let mut reader = Reader::new(&[0b1000_0000]);

        assert_eq!(bool::decode_from(&mut reader), Ok(true));
        assert_eq!(reader.position(), 1);

        assert_eq!(bool::decode_from(&mut reader), Ok(false));
        assert_eq!(reader.position(), 2);
    }

    #[test]
    fn consecutive_bools_are_bit_packed() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        true.encode_to(&mut writer).unwrap();
        false.encode_to(&mut writer).unwrap();
        true.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 3);
        assert_eq!(writer.as_bytes(), &[0b1010_0000]);
    }

    #[test]
    fn u8_uses_full_native_width() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        5u8.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), u8::BITS as usize);
        assert_eq!(writer.as_bytes(), &[0x05]);
    }

    #[test]
    fn u16_encodes_most_significant_byte_first() {
        let mut buffer = [0u8; 2];

        assert_eq!(encode_into(&0x1234u16, &mut buffer), Ok(2));
        assert_eq!(buffer, [0x12, 0x34]);
    }

    #[test]
    fn u32_encodes_most_significant_byte_first() {
        let mut buffer = [0u8; 4];

        assert_eq!(encode_into(&0x1234_5678u32, &mut buffer), Ok(4));
        assert_eq!(buffer, [0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn u64_encodes_most_significant_byte_first() {
        let mut buffer = [0u8; 8];

        assert_eq!(encode_into(&0x1234_5678_9ABC_DEF0u64, &mut buffer), Ok(8));

        assert_eq!(buffer, [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]);
    }

    #[test]
    fn unsigned_integers_decode_most_significant_byte_first() {
        assert_eq!(decode::<u8>(&[0x12]), Ok(0x12));

        assert_eq!(decode::<u16>(&[0x12, 0x34]), Ok(0x1234));

        assert_eq!(decode::<u32>(&[0x12, 0x34, 0x56, 0x78]), Ok(0x1234_5678));

        assert_eq!(
            decode::<u64>(&[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0,]),
            Ok(0x1234_5678_9ABC_DEF0)
        );
    }

    #[test]
    fn signed_integer_preserves_twos_complement() {
        let mut buffer = [0u8; 1];

        assert_eq!(encode_into(&-5i8, &mut buffer), Ok(1));
        assert_eq!(buffer, [0xFB]);

        assert_eq!(decode::<i8>(&buffer), Ok(-5));
    }

    #[test]
    fn negative_signed_integers_preserve_native_width() {
        let mut buffer = [0u8; 8];

        assert_eq!(encode_into(&-1i8, &mut buffer), Ok(1));
        assert_eq!(&buffer[..1], &[0xFF]);

        assert_eq!(encode_into(&-1i16, &mut buffer), Ok(2));
        assert_eq!(&buffer[..2], &[0xFF; 2]);

        assert_eq!(encode_into(&-1i32, &mut buffer), Ok(4));
        assert_eq!(&buffer[..4], &[0xFF; 4]);

        assert_eq!(encode_into(&-1i64, &mut buffer), Ok(8));
        assert_eq!(buffer, [0xFF; 8]);
    }

    /// Encodes and decodes a value, verifying that its original
    /// representation is preserved.
    fn assert_round_trip<T>(value: T)
    where
        T: Encode,
        T: for<'a> Decode<'a>,
        T: PartialEq + core::fmt::Debug,
    {
        let mut buffer = [0u8; 8];

        let len = encode_into(&value, &mut buffer).unwrap();
        let decoded: T = decode(&buffer[..len]).unwrap();

        assert_eq!(decoded, value);
    }

    #[test]
    fn bool_round_trip() {
        assert_round_trip(true);
        assert_round_trip(false);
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
    fn signed_integer_values_round_trip() {
        assert_round_trip(-42i8);
        assert_round_trip(42i8);

        assert_round_trip(-1000i16);
        assert_round_trip(1000i16);

        assert_round_trip(-100_000i32);
        assert_round_trip(100_000i32);

        assert_round_trip(-1_000_000i64);
        assert_round_trip(1_000_000i64);
    }

    #[test]
    fn integer_encoding_does_not_require_byte_alignment() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        true.encode_to(&mut writer).unwrap();
        0xABu8.encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 9);
        assert_eq!(writer.as_bytes(), &[0xD5, 0x80]);
    }

    #[test]
    fn integer_decoding_does_not_require_byte_alignment() {
        let mut reader = Reader::new(&[0xD5, 0x80]);

        assert_eq!(bool::decode_from(&mut reader), Ok(true));
        assert_eq!(u8::decode_from(&mut reader), Ok(0xAB));

        assert_eq!(reader.position(), 9);
    }

    #[test]
    fn primitive_encoding_rejects_insufficient_buffer() {
        let mut buffer = [0u8; 1];

        assert_eq!(
            encode_into(&1000u16, &mut buffer),
            Err(Error::BufferTooSmall)
        );
    }

    #[test]
    fn primitive_decoding_rejects_truncated_input() {
        assert_eq!(decode::<bool>(&[]), Err(Error::UnexpectedEof));
        assert_eq!(decode::<u8>(&[]), Err(Error::UnexpectedEof));
        assert_eq!(decode::<u16>(&[0xFF]), Err(Error::UnexpectedEof));
        assert_eq!(decode::<i16>(&[0xFF]), Err(Error::UnexpectedEof));
        assert_eq!(decode::<u64>(&[0xFF; 7]), Err(Error::UnexpectedEof));
    }
}
