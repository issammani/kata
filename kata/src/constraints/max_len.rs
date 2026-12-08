use crate::constraints::range;
use crate::{Error, Optimization, Reader, Writer};

/// A type that supports encoding with a bounded length.
///
/// The maximum length determines the width of the encoded
/// length prefix rather than the length of the value itself.
pub trait EncodeLength {
    /// Encodes the value with the specified maximum length.
    fn encode_bounded(
        &self,
        max: u64,
        optimization: Optimization,
        writer: &mut Writer<'_>,
    ) -> Result<(), Error>;
}

/// A type that supports decoding with a bounded length.
pub trait DecodeLength<'a>: Sized {
    /// Decodes a value with the specified maximum length.
    fn decode_bounded(
        max: u64,
        optimization: Optimization,
        reader: &mut Reader<'a>,
    ) -> Result<Self, Error>;
}

impl<T: EncodeLength + ?Sized> EncodeLength for &T {
    fn encode_bounded(
        &self,
        max: u64,
        optimization: Optimization,
        writer: &mut Writer<'_>,
    ) -> Result<(), Error> {
        T::encode_bounded(*self, max, optimization, writer)
    }
}

/// Encodes a value with a bounded length.
pub fn encode<T: EncodeLength + ?Sized>(
    value: &T,
    max: u64,
    optimization: Optimization,
    writer: &mut Writer<'_>,
) -> Result<(), Error> {
    value.encode_bounded(max, optimization, writer)
}

/// Decodes a value with a bounded length.
pub fn decode<'a, T: DecodeLength<'a>>(
    max: u64,
    optimization: Optimization,
    reader: &mut Reader<'a>,
) -> Result<T, Error> {
    T::decode_bounded(max, optimization, reader)
}

/// Encodes a length within 0..=max using the range codec.
fn encode_length(
    len: usize,
    max: u64,
    optimization: Optimization,
    writer: &mut Writer<'_>,
) -> Result<(), Error> {
    let len = u64::try_from(len).map_err(|_| Error::LengthOverflow)?;

    range::encode(&len, 0, i128::from(max), optimization, writer)
}

/// Decodes a bounded length and converts it to the platform's
/// addressable size.
fn decode_length(
    max: u64,
    optimization: Optimization,
    reader: &mut Reader<'_>,
) -> Result<usize, Error> {
    let len: u64 = range::decode(0, i128::from(max), optimization, reader)?;

    usize::try_from(len).map_err(|_| Error::LengthOverflow)
}

impl EncodeLength for [u8] {
    fn encode_bounded(
        &self,
        max: u64,
        optimization: Optimization,
        writer: &mut Writer<'_>,
    ) -> Result<(), Error> {
        encode_length(self.len(), max, optimization, writer)?;

        writer.write_bytes(self)
    }
}

impl<'input: 'a, 'a> DecodeLength<'input> for &'a [u8] {
    fn decode_bounded(
        max: u64,
        optimization: Optimization,
        reader: &mut Reader<'input>,
    ) -> Result<Self, Error> {
        let len = decode_length(max, optimization, reader)?;

        reader.read_bytes(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_byte_slice_round_trip() {
        let original = b"abc".as_slice();
        let mut buffer = [0u8; 4];
        let mut writer = Writer::new(&mut buffer);

        encode(original, 255, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.as_bytes(), &[3, b'a', b'b', b'c']);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(
            decode::<&[u8]>(255, Optimization::Size, &mut reader),
            Ok(original)
        );
    }

    #[test]
    fn bounded_length_uses_minimum_bit_width() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        encode_length(3, 7, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.position(), 3);
        assert_eq!(writer.as_bytes(), &[0b0110_0000]);
    }

    #[test]
    fn bounded_byte_slice_is_zero_copy() {
        let buffer = [3, b'a', b'b', b'c'];
        let mut reader = Reader::new(&buffer);

        let decoded: &[u8] = decode(255, Optimization::Size, &mut reader).unwrap();

        assert_eq!(decoded, b"abc");
        assert_eq!(decoded.as_ptr(), buffer[1..].as_ptr());
    }

    #[test]
    fn bounded_byte_slice_aligns_payload() {
        let mut buffer = [0u8; 3];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bit(true).unwrap();

        encode(b"ok".as_slice(), 7, Optimization::Size, &mut writer).unwrap();

        // Flag:    1
        // Length:  010
        // Padding: 0000
        assert_eq!(writer.as_bytes(), &[0b1010_0000, b'o', b'k']);

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(reader.read_bit(), Ok(true));

        assert_eq!(
            decode::<&[u8]>(7, Optimization::Size, &mut reader),
            Ok(b"ok".as_slice())
        );
    }

    #[test]
    fn zero_maximum_length_requires_no_prefix() {
        let mut buffer = [];
        let mut writer = Writer::new(&mut buffer);

        encode([].as_slice(), 0, Optimization::Size, &mut writer).unwrap();

        assert_eq!(writer.position(), 0);

        let mut reader = Reader::new(&[]);

        assert_eq!(
            decode::<&[u8]>(0, Optimization::Size, &mut reader),
            Ok([].as_slice())
        );
    }

    #[test]
    fn rejects_length_exceeding_maximum() {
        let mut buffer = [0u8; 4];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(
            encode(b"abc".as_slice(), 2, Optimization::Size, &mut writer),
            Err(Error::ValueOutOfRange)
        );

        assert_eq!(writer.position(), 0);

        let mut reader = Reader::new(&[0b1100_0000]);

        assert_eq!(
            decode::<&[u8]>(2, Optimization::Size, &mut reader),
            Err(Error::ValueOutOfRange)
        );
    }

    #[test]
    fn rejects_truncated_payload() {
        let mut reader = Reader::new(&[3, b'a']);

        assert_eq!(
            decode::<&[u8]>(255, Optimization::Size, &mut reader),
            Err(Error::UnexpectedEof)
        );
    }
}
