use kata::constraints::{max_len, range};
use kata::{decode, encode_into, Decode, Encode, Error, Optimization, Reader, Writer};

#[derive(Debug, PartialEq, Eq)]
struct Battery {
    level: u8,
    charging: bool,
}

impl Encode for Battery {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        range::encode(&self.level, 0, 100, Optimization::Size, writer)?;
        self.charging.encode_to(writer)
    }
}

impl Decode<'_> for Battery {
    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(Self {
            level: range::decode(0, 100, Optimization::Size, reader)?,
            charging: bool::decode_from(reader)?,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Request<'a> {
    key: &'a [u8],
    value: &'a [u8],
}

impl Request<'_> {
    const MAX_KEY_LENGTH: u64 = 255;
    const MAX_VALUE_LENGTH: u64 = 65535;
}

impl Encode for Request<'_> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        max_len::encode(self.key, Self::MAX_KEY_LENGTH, Optimization::Size, writer)?;

        max_len::encode(
            self.value,
            Self::MAX_VALUE_LENGTH,
            Optimization::Size,
            writer,
        )
    }
}

impl<'a> Decode<'a> for Request<'a> {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        Ok(Self {
            key: max_len::decode(Self::MAX_KEY_LENGTH, Optimization::Size, reader)?,
            value: max_len::decode(Self::MAX_VALUE_LENGTH, Optimization::Size, reader)?,
        })
    }
}

#[test]
fn battery_fits_in_single_byte() {
    let original = Battery {
        level: 85,
        charging: true,
    };

    let mut buffer = [0u8; 1];

    assert_eq!(encode_into(&original, &mut buffer), Ok(1));

    // Level:    1010101
    // Charging:       1
    assert_eq!(buffer, [0xAB]);

    assert_eq!(decode::<Battery>(&buffer), Ok(original));
}

#[test]
fn battery_valid_values_round_trip() {
    for level in 0..=100 {
        for charging in [false, true] {
            let original = Battery { level, charging };
            let mut buffer = [0u8; 1];

            assert_eq!(encode_into(&original, &mut buffer), Ok(1));
            assert_eq!(decode::<Battery>(&buffer), Ok(original));
        }
    }
}

#[test]
fn battery_rejects_invalid_level() {
    let original = Battery {
        level: 101,
        charging: false,
    };

    let mut buffer = [0u8; 1];

    assert_eq!(
        encode_into(&original, &mut buffer),
        Err(Error::ValueOutOfRange)
    );

    assert_eq!(decode::<Battery>(&[0xFF]), Err(Error::ValueOutOfRange));
}

#[test]
fn request_uses_compact_length_prefixes() {
    let original = Request {
        key: b"id",
        value: b"42",
    };

    let mut buffer = [0u8; 7];

    assert_eq!(encode_into(&original, &mut buffer), Ok(7));

    // Key length:    1 byte
    // Key:           2 bytes
    // Value length:  2 bytes
    // Value:         2 bytes
    assert_eq!(buffer, [2, b'i', b'd', 0, 2, b'4', b'2']);

    assert_eq!(decode::<Request<'_>>(&buffer), Ok(original));
}

#[test]
fn request_decoding_is_zero_copy() {
    let buffer = [2, b'i', b'd', 0, 2, b'4', b'2'];

    let request: Request<'_> = decode(&buffer).unwrap();

    assert_eq!(request.key, b"id");
    assert_eq!(request.value, b"42");

    assert_eq!(request.key.as_ptr(), buffer[1..].as_ptr());
    assert_eq!(request.value.as_ptr(), buffer[5..].as_ptr());
}

#[test]
fn request_rejects_oversized_key() {
    let key = [0u8; 256];

    let original = Request {
        key: &key,
        value: b"42",
    };

    let mut buffer = [0u8; 512];

    assert_eq!(
        encode_into(&original, &mut buffer),
        Err(Error::ValueOutOfRange)
    );
}

#[test]
fn request_rejects_truncated_input() {
    let buffer = [2, b'i', b'd', 0, 2, b'4', b'2'];

    for end in 0..buffer.len() {
        assert_eq!(
            decode::<Request<'_>>(&buffer[..end]),
            Err(Error::UnexpectedEof)
        );
    }
}
