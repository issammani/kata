#![cfg(feature = "derive")]

use kata::{decode, encode_into, Decode, Encode, Error};

#[test]
fn round_trips_borrowed_slice() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<'a> {
        payload: &'a [u8],
    }

    let original = Message { payload: b"abc" };

    let mut buffer = [0u8; 11];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 11);
    assert_eq!(buffer, [0, 0, 0, 0, 0, 0, 0, 3, b'a', b'b', b'c']);

    let decoded: Message<'_> = decode(&buffer).unwrap();

    assert_eq!(decoded, original);
    assert_eq!(decoded.payload.as_ptr(), buffer[8..].as_ptr());
}

#[test]
fn round_trips_bounded_borrowed_slice() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<'a> {
        #[kata(max_len = 255)]
        payload: &'a [u8],
    }

    let original = Message { payload: b"abc" };

    let mut buffer = [0u8; 4];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 4);
    assert_eq!(buffer, [3, b'a', b'b', b'c']);

    let decoded: Message<'_> = decode(&buffer).unwrap();

    assert_eq!(decoded, original);
    assert_eq!(decoded.payload.as_ptr(), buffer[1..].as_ptr());
}

#[test]
fn round_trips_multiple_borrowed_fields() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Request<'a> {
        #[kata(max_len = 255)]
        key: &'a [u8],

        #[kata(max_len = 65535)]
        value: &'a [u8],
    }

    let original = Request {
        key: b"foo",
        value: b"bar",
    };

    let mut buffer = [0u8; 9];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 9);
    assert_eq!(buffer, [3, b'f', b'o', b'o', 0, 3, b'b', b'a', b'r']);

    let decoded: Request<'_> = decode(&buffer).unwrap();

    assert_eq!(decoded, original);
    assert_eq!(decoded.key.as_ptr(), buffer[1..].as_ptr());
    assert_eq!(decoded.value.as_ptr(), buffer[6..].as_ptr());
}

#[test]
fn aligns_borrowed_payload() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<'a> {
        enabled: bool,

        #[kata(max_len = 7)]
        payload: &'a [u8],
    }

    let original = Message {
        enabled: true,
        payload: b"ok",
    };

    let mut buffer = [0u8; 3];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 3);
    assert_eq!(buffer, [0b1010_0000, b'o', b'k']);

    let decoded: Message<'_> = decode(&buffer).unwrap();

    assert_eq!(decoded, original);
    assert_eq!(decoded.payload.as_ptr(), buffer[1..].as_ptr());
}

#[test]
fn rejects_truncated_borrowed_payload() {
    #[derive(Decode, Debug, PartialEq)]
    struct Message<'a> {
        #[kata(max_len = 255)]
        payload: &'a [u8],
    }

    assert_eq!(decode::<Message<'_>>(&[3, b'a']), Err(Error::UnexpectedEof),);
}
