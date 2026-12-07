#![cfg(feature = "derive")]

use kata::{encode_into, Encode, Error};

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
