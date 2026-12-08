use crate::{Decode, Encode, Error, Reader, Writer};

impl Encode for [u8] {
    /// Encodes a byte slice with a length prefix followed by
    /// its byte-aligned contents.
    ///
    /// The length is encoded as a u64, independent of the
    /// platform's pointer width.
    ///
    /// ```text
    /// Input: b"hello"
    ///
    /// Length:  00 00 00 00 00 00 00 05
    /// Payload: 68 65 6C 6C 6F
    /// ```
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        let len = self.len() as u64;

        len.encode_to(writer)?;

        writer.write_bytes(self)
    }
}

impl<'input: 'a, 'a> Decode<'input> for &'a [u8] {
    /// Decodes a length-prefixed byte slice by borrowing
    /// directly from the input buffer.
    ///
    /// The length prefix determines how many bytes to borrow.
    /// The reader advances past the payload, but the returned
    /// slice continues to reference the original input.
    ///
    /// ```text
    /// Input:
    /// [ length = 5 ] [ h e l l o ] [ ... ]
    ///                └───────────┘
    ///                  borrowed
    /// ```
    ///
    /// No allocation or copying is performed.
    fn decode_from(reader: &mut Reader<'input>) -> Result<Self, Error> {
        let len = u64::decode_from(reader)?;
        // The encoded length may exceed the addressable
        // memory of the platform performing the decoding.
        let len = usize::try_from(len).map_err(|_| Error::LengthOverflow)?;

        reader.read_bytes(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode_into};

    #[test]
    fn byte_slice_encodes_with_length_prefix() {
        let value: &[u8] = b"hello";
        let mut buffer = [0u8; 13];

        assert_eq!(encode_into(value, &mut buffer), Ok(13));

        assert_eq!(
            buffer,
            [
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, b'h', b'e', b'l', b'l', b'o',
            ]
        );
    }

    #[test]
    fn byte_slice_decodes_with_length_prefix() {
        let buffer = b"\x00\x00\x00\x00\x00\x00\x00\x05hello";

        let value: &[u8] = decode(buffer).unwrap();

        assert_eq!(value, b"hello");
    }

    #[test]
    fn byte_slice_round_trip() {
        let original: &[u8] = b"hello world";
        let mut buffer = [0u8; 32];

        let len = encode_into(original, &mut buffer).unwrap();
        let decoded: &[u8] = decode(&buffer[..len]).unwrap();

        assert_eq!(decoded, original);
    }

    #[test]
    fn byte_slice_preserves_arbitrary_binary_data() {
        let original: &[u8] = &[0x00, 0xFF, 0x80, 0x01];
        let mut buffer = [0u8; 12];

        let len = encode_into(original, &mut buffer).unwrap();
        let decoded: &[u8] = decode(&buffer[..len]).unwrap();

        assert_eq!(decoded, original);
    }

    #[test]
    fn empty_byte_slice_encodes_only_length() {
        let value: &[u8] = &[];
        let mut buffer = [0xFF; 8];

        assert_eq!(encode_into(value, &mut buffer), Ok(8));
        assert_eq!(buffer, [0u8; 8]);
    }

    #[test]
    fn empty_byte_slice_decodes_successfully() {
        let buffer = [0u8; 8];

        let value: &[u8] = decode(&buffer).unwrap();

        assert!(value.is_empty());
    }

    #[test]
    fn decoded_byte_slice_borrows_original_buffer() {
        let buffer = b"\x00\x00\x00\x00\x00\x00\x00\x05hello";

        let value: &[u8] = decode(buffer).unwrap();

        assert_eq!(value, b"hello");

        // The decoded slice points directly into the input
        // buffer, immediately after the length prefix.
        assert_eq!(value.as_ptr(), buffer[8..].as_ptr());
    }

    #[test]
    fn byte_slice_survives_reader_drop() {
        let buffer = b"\x00\x00\x00\x00\x00\x00\x00\x05hello";

        let value = {
            let mut reader = Reader::new(buffer);

            <&[u8]>::decode_from(&mut reader).unwrap()
        };

        assert_eq!(value, b"hello");
    }

    #[test]
    fn consecutive_byte_slices_round_trip() {
        let mut buffer = [0u8; 32];
        let mut writer = Writer::new(&mut buffer);

        b"hello"[..].encode_to(&mut writer).unwrap();
        b"world"[..].encode_to(&mut writer).unwrap();

        let mut reader = Reader::new(writer.as_bytes());

        let first = <&[u8]>::decode_from(&mut reader).unwrap();
        let second = <&[u8]>::decode_from(&mut reader).unwrap();

        assert_eq!(first, b"hello");
        assert_eq!(second, b"world");
        assert_eq!(reader.position(), 26 * u8::BITS as usize);
    }

    #[test]
    fn byte_slice_payload_is_aligned_after_unaligned_prefix() {
        let mut buffer = [0xFF; 16];
        let mut writer = Writer::new(&mut buffer);

        true.encode_to(&mut writer).unwrap();
        b"ok"[..].encode_to(&mut writer).unwrap();

        assert_eq!(
            writer.as_bytes(),
            [
                0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, b'o', b'k',
            ]
        );

        assert_eq!(writer.position(), 88);
    }

    #[test]
    fn unaligned_byte_slice_round_trip() {
        let mut buffer = [0u8; 16];
        let mut writer = Writer::new(&mut buffer);

        true.encode_to(&mut writer).unwrap();
        b"ok"[..].encode_to(&mut writer).unwrap();
        false.encode_to(&mut writer).unwrap();

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(bool::decode_from(&mut reader), Ok(true));

        let value = <&[u8]>::decode_from(&mut reader).unwrap();

        assert_eq!(value, b"ok");
        assert_eq!(bool::decode_from(&mut reader), Ok(false));
        assert_eq!(reader.position(), 89);
    }

    #[test]
    fn byte_slice_rejects_truncated_length_prefix() {
        let buffer = [0u8; 7];

        assert_eq!(decode::<&[u8]>(&buffer), Err(Error::UnexpectedEof));
    }

    #[test]
    fn byte_slice_rejects_truncated_payload() {
        let buffer = b"\x00\x00\x00\x00\x00\x00\x00\x05hel";

        assert_eq!(decode::<&[u8]>(buffer), Err(Error::UnexpectedEof));
    }

    #[test]
    fn byte_slice_rejects_insufficient_output_buffer() {
        let value: &[u8] = b"hello";
        let mut buffer = [0u8; 12];

        assert_eq!(encode_into(value, &mut buffer), Err(Error::BufferTooSmall));
    }

    #[test]
    fn byte_slice_rejects_unrepresentable_payload_size() {
        let buffer = [0xFF; 8];

        let expected = if usize::BITS < u64::BITS {
            Error::LengthOverflow
        } else {
            Error::UnexpectedEof
        };

        assert_eq!(decode::<&[u8]>(&buffer), Err(expected));
    }
}
