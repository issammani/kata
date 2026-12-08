#![cfg(feature = "derive")]

use kata::{Decode, Encode, Error, decode, encode_into};

#[test]
fn round_trips_const_generic_array() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<T, const N: usize>([T; N]);

    let original = Message([1u16, 2, 3]);
    let mut buffer = [0u8; 6];

    assert_eq!(encode_into(&original, &mut buffer), Ok(6));
    assert_eq!(decode::<Message<u16, 3>>(&buffer).unwrap(), original);
}

#[test]
fn preserves_existing_where_clause() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<T>
    where
        T: Copy,
    {
        first: T,
        second: T,
    }

    let original = Message {
        first: 1u8,
        second: 2,
    };

    let mut buffer = [0u8; 2];

    assert_eq!(encode_into(&original, &mut buffer), Ok(2));
    assert_eq!(decode::<Message<u8>>(&buffer).unwrap(), original);
}

#[test]
fn decodes_into_independent_output_lifetimes() {
    #[derive(Encode, Decode)]
    struct Message<'a, 'b> {
        first: &'a [u8],

        #[kata(max_len = 255)]
        second: &'b [u8],
    }

    fn read<'input: 'a + 'b, 'a, 'b>(buffer: &'input [u8]) -> Result<Message<'a, 'b>, Error> {
        decode(buffer)
    }

    let buffer = [0, 0, 0, 0, 0, 0, 0, 1, b'a', 1, b'b'];
    let decoded = read(&buffer).unwrap();

    assert_eq!(decoded.first, b"a");
    assert_eq!(decoded.second, b"b");
    assert_eq!(decoded.first.as_ptr(), buffer[8..].as_ptr());
    assert_eq!(decoded.second.as_ptr(), buffer[10..].as_ptr());
}

#[test]
fn avoids_decoder_lifetime_collision() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Message<'__kata>(#[kata(max_len = 255)] &'__kata [u8]);

    let original = Message(b"abc");
    let mut buffer = [0u8; 4];

    assert_eq!(encode_into(&original, &mut buffer), Ok(4));
    assert_eq!(decode::<Message<'_>>(&buffer).unwrap(), original);
}

#[test]
fn round_trips_nested_generic_type() {
    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Inner<T>(T);

    #[derive(Encode, Decode, Debug, PartialEq)]
    struct Outer<T>(Option<Inner<T>>);

    let original = Outer(Some(Inner(42u8)));
    let mut buffer = [0u8; 2];

    assert_eq!(encode_into(&original, &mut buffer), Ok(2));
    assert_eq!(decode::<Outer<u8>>(&buffer).unwrap(), original);
}
