#![cfg(all(feature = "derive", feature = "alloc"))]

use kata::{decode, encode_into, Decode, Encode, Error};

#[test]
fn round_trips_bounded_vector() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message {
        #[kata(max_len = 255)]
        payload: Vec<u8>,
    }

    let original = Message {
        payload: vec![1, 2, 3],
    };

    let mut buffer = [0u8; 4];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 4);
    assert_eq!(buffer, [3, 1, 2, 3]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn round_trips_bounded_string() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message(#[kata(max_len = 255)] String);

    let original = Message(String::from("kata"));

    let mut buffer = [0u8; 5];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 5);
    assert_eq!(buffer, [4, b'k', b'a', b't', b'a']);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn combines_range_and_length_constraints() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message {
        #[kata(range = 0..=15)]
        id: u8,

        #[kata(max_len = 15)]
        payload: Vec<u8>,
    }

    let original = Message {
        id: 10,
        payload: vec![1, 2, 3],
    };

    let mut buffer = [0u8; 4];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 4);
    assert_eq!(buffer, [0xA3, 1, 2, 3]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn respects_length_optimization() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    #[kata(optimize = "speed")]
    struct Message(#[kata(max_len = 15)] Vec<u8>);

    let original = Message(vec![42]);

    let mut buffer = [0u8; 2];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(len, 2);
    assert_eq!(buffer, [1, 42]);
    assert_eq!(decode::<Message>(&buffer).unwrap(), original);
}

#[test]
fn rejects_values_exceeding_max_length() {
    #[derive(Encode)]
    struct Message(#[kata(max_len = 2)] Vec<u8>);

    let original = Message(vec![1, 2, 3]);
    let mut buffer = [0u8; 8];

    assert_eq!(
        encode_into(&original, &mut buffer),
        Err(Error::ValueOutOfRange),
    );
}

#[test]
fn rejects_invalid_encoded_length() {
    #[derive(Decode, Debug, PartialEq)]
    struct Message(#[kata(max_len = 2)] Vec<u8>);

    assert_eq!(
        decode::<Message>(&[0b1100_0000]),
        Err(Error::ValueOutOfRange),
    );
}
