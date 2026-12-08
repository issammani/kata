#![cfg(feature = "derive")]

use kata::{decode, encode_into, Decode, Encode, Error};

#[test]
fn encodes_unit_variants() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Status {
        Ready,
        Busy,
        Offline,
    }

    let mut buffer = [0u8; 1];

    assert_eq!(encode_into(&Status::Ready, &mut buffer), Ok(1));
    assert_eq!(buffer, [0b0000_0000]);

    assert_eq!(encode_into(&Status::Busy, &mut buffer), Ok(1));
    assert_eq!(buffer, [0b0100_0000]);

    assert_eq!(encode_into(&Status::Offline, &mut buffer), Ok(1));
    assert_eq!(buffer, [0b1000_0000]);

    assert_eq!(decode::<Status>(&buffer).unwrap(), Status::Offline);
}

#[test]
fn round_trips_mixed_variants() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Message {
        Ping,
        Value(u8),
        Pair { writer: u8, enabled: bool },
    }

    let values = [
        Message::Ping,
        Message::Value(42),
        Message::Pair {
            writer: 10,
            enabled: true,
        },
    ];

    let mut buffer = [0u8; 8];

    for value in values {
        let len = encode_into(&value, &mut buffer).unwrap();

        assert_eq!(decode::<Message>(&buffer[..len]).unwrap(), value);
    }
}

#[test]
fn single_variant_requires_no_tag() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Message {
        Value(u8),
    }

    let original = Message::Value(42);
    let mut buffer = [0u8; 1];

    assert_eq!(encode_into(&original, &mut buffer), Ok(1));
    assert_eq!(buffer, [42]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn respects_speed_optimization() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    #[kata(optimize = "speed")]
    enum Message {
        Ping,
        Value(u8),
    }

    let original = Message::Value(42);
    let mut buffer = [0u8; 2];

    assert_eq!(encode_into(&original, &mut buffer), Ok(2));
    assert_eq!(buffer, [1, 42]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn round_trips_constrained_variants() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Message {
        Ping,

        Battery {
            #[kata(range = 0..=100)]
            level: u8,
        },
    }

    let original = Message::Battery { level: 85 };
    let mut buffer = [0u8; 1];

    assert_eq!(encode_into(&original, &mut buffer), Ok(1));
    assert_eq!(buffer, [0b1101_0101]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn round_trips_generic_borrowed_variants() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Request<'a, T> {
        Ping,

        Put {
            #[kata(max_len = 255)]
            key: &'a [u8],

            value: T,
        },
    }

    let original = Request::Put {
        key: b"abc",
        value: 42u8,
    };

    let mut buffer = [0u8; 6];

    assert_eq!(encode_into(&original, &mut buffer), Ok(6));

    assert_eq!(buffer, [0b1000_0001, 0b1000_0000, b'a', b'b', b'c', 42]);

    let decoded: Request<'_, u8> = decode(&buffer).unwrap();

    assert_eq!(decoded, original);

    let Request::Put { key, .. } = decoded else {
        panic!("expected Put variant");
    };

    assert_eq!(key.as_ptr(), buffer[2..].as_ptr());
}

#[test]
fn rejects_invalid_variant_tags() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Status {
        Ready,
        Busy,
        Offline,
    }

    assert_eq!(
        decode::<Status>(&[0b1100_0000]),
        Err(Error::ValueOutOfRange)
    );
}

#[test]
fn rejects_truncated_variant_payload() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    enum Message {
        Ping,
        Value(u64),
    }

    assert_eq!(decode::<Message>(&[0b1000_0000]), Err(Error::UnexpectedEof));
}
