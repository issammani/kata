use crate::{Error, Reader};

/// A value that can be decoded from a binary representation.
///
/// The lifetime `'a` represents the lifetime of the input
/// buffer, allowing decoded values to borrow directly from it
/// without allocating or copying data.
pub trait Decode<'a>: Sized {
    /// Decodes a value from an existing reader.
    /// Multiple values can be decoded consecutively without
    /// requiring byte alignment between them.
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error>;

    /// Decodes a fixed number of consecutive values.
    ///
    /// Types may override this method to decode multiple
    /// values more efficiently.
    fn decode_array<const N: usize>(reader: &mut Reader<'a>) -> Result<[Self; N], Error> {
        let mut values: [Option<Self>; N] = core::array::from_fn(|_| None);

        for value in &mut values {
            *value = Some(Self::decode_from(reader)?);
        }

        Ok(values.map(Option::unwrap))
    }

    /// Decodes a value from a caller-provided buffer.
    /// Reading starts at the beginning of the buffer.
    /// Any remaining bits or bytes are ignored.
    fn decode(buffer: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(buffer);
        Self::decode_from(&mut reader)
    }
}

/// Decodes a value from a caller-provided buffer.
/// The decoded value may borrow directly from the input.
pub fn decode<'a, T: Decode<'a>>(buffer: &'a [u8]) -> Result<T, Error> {
    T::decode(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Encode, Writer};

    #[derive(Debug, PartialEq, Eq)]
    struct Battery {
        level: u8,
        charging: bool,
    }

    impl Decode<'_> for Battery {
        fn decode_from(reader: &mut Reader<'_>) -> Result<Self, Error> {
            let level = reader.read_bits(7)? as u8;
            let charging = reader.read_bit()?;

            Ok(Self { level, charging })
        }
    }

    impl Encode for Battery {
        fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
            writer.write_bits(u64::from(self.level), 7)?;
            writer.write_bit(self.charging)?;

            Ok(())
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Flag(bool);

    impl Decode<'_> for Flag {
        fn decode_from(reader: &mut Reader<'_>) -> Result<Self, Error> {
            Ok(Self(reader.read_bit()?))
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Empty;

    impl Decode<'_> for Empty {
        fn decode_from(_reader: &mut Reader<'_>) -> Result<Self, Error> {
            Ok(Self)
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Payload<'a> {
        bytes: &'a [u8],
    }

    impl<'a> Decode<'a> for Payload<'a> {
        fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
            let len = reader.read_bits(u8::BITS)? as usize;
            let bytes = reader.read_bytes(len)?;

            Ok(Self { bytes })
        }
    }

    #[test]
    fn decode_from_reads_from_existing_reader() {
        let mut reader = Reader::new(&[0xAB]);

        let battery = Battery::decode_from(&mut reader).unwrap();

        assert_eq!(
            battery,
            Battery {
                level: 85,
                charging: true,
            }
        );

        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn decode_reads_from_buffer() {
        let battery = Battery::decode(&[0xAB]).unwrap();

        assert_eq!(battery.level, 85);
        assert!(battery.charging);
    }

    #[test]
    fn decode_function_delegates_to_trait() {
        let battery: Battery = decode(&[0xAB]).unwrap();

        assert_eq!(battery.level, 85);
        assert!(battery.charging);
    }

    #[test]
    fn decode_from_reads_consecutive_values_without_padding() {
        let mut reader = Reader::new(&[0b1010_0000]);

        assert_eq!(Flag::decode_from(&mut reader), Ok(Flag(true)));
        assert_eq!(Flag::decode_from(&mut reader), Ok(Flag(false)));
        assert_eq!(Flag::decode_from(&mut reader), Ok(Flag(true)));

        assert_eq!(reader.position(), 3);
    }

    #[test]
    fn decode_ignores_final_padding() {
        assert_eq!(Flag::decode(&[0b1000_0000]), Ok(Flag(true)));
    }

    #[test]
    fn decode_ignores_trailing_bytes() {
        let battery = Battery::decode(&[0xAB, 0xFF, 0xFF]).unwrap();

        assert_eq!(battery.level, 85);
        assert!(battery.charging);
    }

    #[test]
    fn decode_propagates_unexpected_eof() {
        assert_eq!(Battery::decode(&[]), Err(Error::UnexpectedEof));
    }

    #[test]
    fn decode_empty_value_requires_no_bytes() {
        assert_eq!(Empty::decode(&[]), Ok(Empty));
    }

    #[test]
    fn decode_borrows_directly_from_input() {
        let buffer = b"\x05hello";

        let payload = Payload::decode(buffer).unwrap();

        assert_eq!(payload.bytes, b"hello");
        assert_eq!(payload.bytes.as_ptr(), buffer[1..].as_ptr());
    }

    #[test]
    fn decode_borrowed_value_survives_reader() {
        let buffer = b"\x05hello";

        let payload = {
            let mut reader = Reader::new(buffer);

            Payload::decode_from(&mut reader).unwrap()
        };

        // The reader no longer exists, but the decoded value
        // remains valid because it borrows from the buffer.
        assert_eq!(payload.bytes, b"hello");
    }

    #[test]
    fn decode_rejects_truncated_payload() {
        let buffer = b"\x05hel";

        assert_eq!(Payload::decode(buffer), Err(Error::UnexpectedEof));
    }

    #[test]
    fn encode_decode_round_trip() {
        let original = Battery {
            level: 85,
            charging: true,
        };

        let mut buffer = [0u8; 1];

        let len = original.encode_into(&mut buffer).unwrap();
        let decoded: Battery = decode(&buffer[..len]).unwrap();

        assert_eq!(original, decoded);
    }
}
