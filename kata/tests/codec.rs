use kata::{Decode, Encode, Error, Reader, Writer, decode, encode_into};

#[derive(Debug, PartialEq, Eq)]
struct Message<'a> {
    id: u16,
    urgent: bool,
    payload: &'a [u8],
}

impl Encode for Message<'_> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        self.id.encode_to(writer)?;
        self.urgent.encode_to(writer)?;
        self.payload.encode_to(writer)
    }
}

impl<'a> Decode<'a> for Message<'a> {
    fn decode_from(reader: &mut Reader<'a>) -> Result<Self, Error> {
        Ok(Self {
            id: u16::decode_from(reader)?,
            urgent: bool::decode_from(reader)?,
            payload: <&[u8]>::decode_from(reader)?,
        })
    }
}

#[test]
fn message_round_trip() {
    let original = Message {
        id: 42,
        urgent: true,
        payload: b"hello",
    };

    let mut buffer = [0u8; 32];
    let len = encode_into(&original, &mut buffer).unwrap();

    let decoded: Message<'_> = decode(&buffer[..len]).unwrap();

    assert_eq!(decoded, original);
}

#[test]
fn message_wire_representation() {
    let message = Message {
        id: 42,
        urgent: true,
        payload: b"ok",
    };

    let mut buffer = [0u8; 13];

    assert_eq!(encode_into(&message, &mut buffer), Ok(13));

    // Identifier: 16 bits
    // Urgent:      1 bit
    // Length:     64 bits
    // Padding:     7 bits
    // Payload:    16 bits
    assert_eq!(
        buffer,
        [
            0x00, 0x2A, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, b'o', b'k',
        ]
    );
}

#[test]
fn decoded_message_borrows_payload() {
    let original = Message {
        id: 42,
        urgent: false,
        payload: b"hello",
    };

    let mut buffer = [0u8; 32];
    let len = encode_into(&original, &mut buffer).unwrap();

    let decoded: Message<'_> = decode(&buffer[..len]).unwrap();
    let payload_start = len - original.payload.len();

    assert_eq!(decoded.payload, original.payload);
    assert_eq!(decoded.payload.as_ptr(), buffer[payload_start..].as_ptr());
}

#[test]
fn consecutive_messages_round_trip() {
    let first = Message {
        id: 1,
        urgent: true,
        payload: b"first",
    };

    let second = Message {
        id: 2,
        urgent: false,
        payload: b"second",
    };

    let mut buffer = [0u8; 64];
    let mut writer = Writer::new(&mut buffer);

    first.encode_to(&mut writer).unwrap();
    second.encode_to(&mut writer).unwrap();

    let mut reader = Reader::new(writer.as_bytes());

    assert_eq!(Message::decode_from(&mut reader), Ok(first));
    assert_eq!(Message::decode_from(&mut reader), Ok(second));
    assert_eq!(reader.position(), writer.position());
}

#[test]
fn nested_types_round_trip() {
    let original = [Some([1u16, 2]), None, Some([3, 4])];

    let mut buffer = [0u8; 16];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(
        decode::<[Option<[u16; 2]>; 3]>(&buffer[..len]),
        Ok(original)
    );
}

#[test]
fn truncated_message_is_rejected() {
    let original = Message {
        id: 42,
        urgent: true,
        payload: b"hello",
    };

    let mut buffer = [0u8; 32];
    let len = encode_into(&original, &mut buffer).unwrap();

    for end in 0..len {
        assert_eq!(
            decode::<Message<'_>>(&buffer[..end]),
            Err(Error::UnexpectedEof)
        );
    }
}

#[test]
fn insufficient_output_buffer_is_rejected() {
    let original = Message {
        id: 42,
        urgent: true,
        payload: b"hello",
    };

    let mut buffer = [0u8; 12];

    assert_eq!(
        encode_into(&original, &mut buffer),
        Err(Error::BufferTooSmall)
    );
}

#[cfg(feature = "alloc")]
#[test]
fn allocation_backed_nested_types_round_trip() {
    let original = vec![
        Some(String::from("hello")),
        None,
        Some(String::from("world")),
    ];

    let mut buffer = [0u8; 64];
    let len = encode_into(&original, &mut buffer).unwrap();

    assert_eq!(decode::<Vec<Option<String>>>(&buffer[..len]), Ok(original));
}
