#![cfg(feature = "derive")]

use kata::{Decode, Encode, Error, decode, encode_into};

#[test]
fn encodes_named_struct() {
    #[derive(Encode)]
    struct Battery {
        level: u8,
        charging: bool,
    }

    let battery = Battery {
        level: 85,
        charging: true,
    };

    let mut buffer = [0u8; 2];
    let len = encode_into(&battery, &mut buffer).unwrap();

    assert_eq!(len, 2);
    assert_eq!(buffer, [85, 0x80]);
}

#[test]
fn encodes_tuple_struct() {
    #[derive(Encode)]
    struct Position(u16, u16);

    let position = Position(10, 20);

    let mut buffer = [0u8; 4];
    let len = encode_into(&position, &mut buffer).unwrap();

    assert_eq!(len, 4);
    assert_eq!(buffer, [0, 10, 0, 20]);
}

#[test]
fn encodes_unit_struct() {
    #[derive(Encode)]
    struct Empty;

    let mut buffer = [];
    let len = encode_into(&Empty, &mut buffer).unwrap();

    assert_eq!(len, 0);
}

#[test]
fn encodes_generic_struct() {
    #[derive(Encode)]
    struct Container<T> {
        value: T,
    }

    let container = Container { value: 42u16 };

    let mut buffer = [0u8; 2];
    let len = encode_into(&container, &mut buffer).unwrap();

    assert_eq!(len, 2);
    assert_eq!(buffer, [0, 42]);
}

#[test]
fn encodes_nested_structs() {
    #[derive(Encode)]
    struct Inner {
        value: u8,
    }

    #[derive(Encode)]
    struct Outer {
        enabled: bool,
        inner: Inner,
    }

    let value = Outer {
        enabled: true,
        inner: Inner { value: 42 },
    };

    let mut buffer = [0u8; 2];
    let len = encode_into(&value, &mut buffer).unwrap();

    assert_eq!(len, 2);
    assert_eq!(buffer, [0x95, 0x00]);
}

#[test]
fn propagates_encoding_errors() {
    #[derive(Encode)]
    struct Value(u32);

    let mut buffer = [0u8; 1];

    assert_eq!(
        encode_into(&Value(42), &mut buffer),
        Err(Error::BufferTooSmall),
    );
}

#[test]
fn decodes_named_struct() {
    #[derive(Decode)]
    struct Battery {
        level: u8,
        charging: bool,
    }

    let battery: Battery = decode(&[85, 0x80]).unwrap();

    assert_eq!(battery.level, 85);
    assert!(battery.charging);
}

#[test]
fn decodes_tuple_struct() {
    #[derive(Decode, Debug, PartialEq)]
    struct Position(u16, u16);

    let position: Position = decode(&[0, 10, 0, 20]).unwrap();

    assert_eq!(position, Position(10, 20));
}

#[test]
fn decodes_unit_struct() {
    #[derive(Decode, Debug, PartialEq)]
    struct Empty;

    let value: Empty = decode(&[]).unwrap();

    assert_eq!(value, Empty);
}

#[test]
fn decodes_generic_struct() {
    #[derive(Decode)]
    struct Container<T> {
        value: T,
    }

    let container: Container<u16> = decode(&[0, 42]).unwrap();

    assert_eq!(container.value, 42);
}

#[test]
fn round_trips_nested_structs() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Inner {
        value: u8,
    }

    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Outer {
        enabled: bool,
        inner: Inner,
    }

    let original = Outer {
        enabled: true,
        inner: Inner { value: 42 },
    };

    let mut buffer = [0u8; 2];
    let len = encode_into(&original, &mut buffer).unwrap();

    let decoded: Outer = decode(&buffer[..len]).unwrap();

    assert_eq!(decoded, original);
}

#[test]
fn propagates_decoding_errors() {
    #[derive(Decode, Debug, PartialEq)]
    struct Value(u32);

    assert_eq!(decode::<Value>(&[0]), Err(Error::UnexpectedEof),);
}

#[test]
fn encodes_constrained_battery_in_one_byte() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    #[kata(optimize = "size")]
    struct Battery {
        #[kata(range = 0..=100)]
        level: u8,
        charging: bool,
    }

    let original = Battery {
        level: 85,
        charging: true,
    };

    let mut buffer = [0u8; 1];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 1);
    assert_eq!(buffer, [0xAB]);
    assert_eq!(decode::<Battery>(&buffer).unwrap(), original);
}

#[test]
fn round_trips_signed_range() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Temperature(#[kata(range = -20..=40)] i16);

    let original = Temperature(15);

    let mut buffer = [0u8; 1];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 1);
    assert_eq!(buffer, [0x8C]);
    assert_eq!(decode::<Temperature>(&buffer).unwrap(), original);
}

#[test]
fn respects_speed_optimization() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    #[kata(optimize = "speed")]
    struct Value(#[kata(range = 0..=1000)] u16);

    let original = Value(1000);

    let mut buffer = [0u8; 2];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 2);
    assert_eq!(buffer, [0x03, 0xE8]);
    assert_eq!(decode::<Value>(&buffer).unwrap(), original);
}

#[test]
fn supports_generic_range_constraints() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Value<T>(#[kata(range = 0..=15)] T);

    let original = Value(10u32);

    let mut buffer = [0u8; 1];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 1);
    assert_eq!(buffer, [0xA0]);
    assert_eq!(decode::<Value<u32>>(&buffer).unwrap(), original);
}

#[test]
fn rejects_values_outside_range() {
    #[derive(Encode)]
    struct Value(#[kata(range = 0..=100)] u8);

    let mut buffer = [0u8; 1];

    assert_eq!(
        encode_into(&Value(101), &mut buffer),
        Err(Error::ValueOutOfRange),
    );
}

#[test]
fn rejects_invalid_range_offsets() {
    #[derive(Decode, Debug, PartialEq)]
    struct Value(#[kata(range = 0..=5)] u8);

    assert_eq!(decode::<Value>(&[0b1110_0000]), Err(Error::ValueOutOfRange),);
}
