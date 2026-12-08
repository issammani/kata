use crate::{Error, Writer};

/// A value that can be encoded into a binary representation.
/// Implementations define how a value is written using the
/// provided bit writer. The caller controls the output buffer.
pub trait Encode {
    /// Encodes the value into an existing writer.
    /// Multiple values can be encoded consecutively without
    /// introducing unnecessary padding between them.
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error>;

    /// Encodes consecutive values without a length prefix.
    ///
    /// Types may override this method to encode multiple
    /// values more efficiently.
    fn encode_slice(values: &[Self], writer: &mut Writer<'_>) -> Result<(), Error>
    where
        Self: Sized,
    {
        for value in values {
            value.encode_to(writer)?;
        }

        Ok(())
    }

    /// Encodes the value into a caller-provided buffer.
    ///
    /// Returns the number of bytes occupied by the encoded
    /// representation, including any final padding.
    ///
    /// Unlike `encode_to`, this method starts at the beginning
    /// of the buffer and pads the final byte with zeros.
    fn encode_into(&self, buffer: &mut [u8]) -> Result<usize, Error> {
        let mut writer = Writer::new(buffer);

        self.encode_to(&mut writer)?;
        writer.align()?;

        Ok(writer.len())
    }
}

impl<T: Encode + ?Sized> Encode for &T {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        T::encode_to(*self, writer)
    }
}

/// Encodes a value into a caller-provided buffer.
pub fn encode_into<T: Encode + ?Sized>(value: &T, buffer: &mut [u8]) -> Result<usize, Error> {
    value.encode_into(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Battery {
        level: u8,
        charging: bool,
    }

    impl Encode for Battery {
        fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
            writer.write_bits(u64::from(self.level), 7)?;
            writer.write_bit(self.charging)?;

            Ok(())
        }
    }

    struct Flag(bool);

    impl Encode for Flag {
        fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
            writer.write_bit(self.0)
        }
    }

    struct Empty;

    impl Encode for Empty {
        fn encode_to(&self, _writer: &mut Writer<'_>) -> Result<(), Error> {
            Ok(())
        }
    }

    #[test]
    fn encode_to_writes_into_existing_writer() {
        let battery = Battery {
            level: 85,
            charging: true,
        };

        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        battery.encode_to(&mut writer).unwrap();

        assert_eq!(writer.as_bytes(), &[0xAB]);
        assert_eq!(writer.position(), 8);
    }

    #[test]
    fn encode_into_returns_number_of_bytes_written() {
        let battery = Battery {
            level: 85,
            charging: true,
        };

        let mut buffer = [0u8; 4];

        assert_eq!(battery.encode_into(&mut buffer), Ok(1));
        assert_eq!(buffer, [0xAB, 0, 0, 0]);
    }

    #[test]
    fn encode_into_function_delegates_to_trait() {
        let battery = Battery {
            level: 85,
            charging: true,
        };

        let mut buffer = [0u8; 1];

        assert_eq!(encode_into(&battery, &mut buffer), Ok(1));
        assert_eq!(buffer, [0xAB]);
    }

    #[test]
    fn encode_to_packs_consecutive_values_without_padding() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        Flag(true).encode_to(&mut writer).unwrap();
        Flag(false).encode_to(&mut writer).unwrap();
        Flag(true).encode_to(&mut writer).unwrap();

        assert_eq!(writer.position(), 3);
        assert_eq!(writer.as_bytes(), &[0b1010_0000]);
    }

    #[test]
    fn encode_into_zeroes_final_padding() {
        let mut buffer = [0xFF; 1];

        assert_eq!(Flag(true).encode_into(&mut buffer), Ok(1));
        assert_eq!(buffer, [0b1000_0000]);
    }

    #[test]
    fn encode_into_leaves_unused_bytes_untouched() {
        let mut buffer = [0xFF; 3];

        assert_eq!(Flag(false).encode_into(&mut buffer), Ok(1));
        assert_eq!(buffer, [0x00, 0xFF, 0xFF]);
    }

    #[test]
    fn encode_into_propagates_buffer_error() {
        let mut buffer = [];

        assert_eq!(
            Flag(true).encode_into(&mut buffer),
            Err(Error::BufferTooSmall)
        );
    }

    #[test]
    fn encode_into_propagates_invalid_value_error() {
        let battery = Battery {
            level: 128,
            charging: false,
        };

        let mut buffer = [0u8; 1];

        assert_eq!(
            battery.encode_into(&mut buffer),
            Err(Error::ValueExceedsBitWidth)
        );
    }

    #[test]
    fn encode_empty_value_requires_no_bytes() {
        let mut buffer = [];

        assert_eq!(Empty.encode_into(&mut buffer), Ok(0));
    }

    #[test]
    fn encode_into_accepts_trait_objects() {
        let value: &dyn Encode = &Flag(true);
        let mut buffer = [0u8; 1];

        assert_eq!(encode_into(value, &mut buffer), Ok(1));
        assert_eq!(buffer, [0x80]);
    }
}
