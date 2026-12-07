use std::hint::black_box;
use std::time::Instant;

use kata::constraints::{max_len, range};
use kata::{decode, encode_into, Decode, Encode, Error, Optimization, Reader, Writer};

const ITERATIONS: u64 = 1_000_000;

#[derive(Clone, Copy)]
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

/// Measures the average execution time and throughput of an operation.
fn benchmark<T>(name: &str, mut operation: impl FnMut() -> T) {
    for _ in 0..10_000 {
        black_box(operation());
    }

    let start = Instant::now();

    for _ in 0..ITERATIONS {
        black_box(operation());
    }

    let elapsed = start.elapsed().as_secs_f64();
    let ns_per_op = elapsed * 1_000_000_000.0 / ITERATIONS as f64;
    let ops_per_sec = ITERATIONS as f64 / elapsed;

    println!(
        "{name:<32} {ns_per_op:>10.2} ns/op {:>10.2} Mops/s",
        ops_per_sec / 1_000_000.0
    );
}

fn primitive() {
    println!("\nPrimitive: u64");

    let value = 0x1234_5678_9ABC_DEF0u64;
    let mut buffer = [0u8; 8];
    let encoded = value.to_be_bytes();

    benchmark("kata/encode", || {
        encode_into(black_box(&value), black_box(&mut buffer)).unwrap();

        black_box(buffer)
    });

    benchmark("native/encode", || black_box(value).to_be_bytes());

    benchmark("kata/decode", || {
        decode::<u64>(black_box(&encoded)).unwrap()
    });

    benchmark("native/decode", || u64::from_be_bytes(black_box(encoded)));
}

fn battery() {
    println!("\nConstrained battery");

    let value = Battery {
        level: 85,
        charging: true,
    };

    let mut buffer = [0u8; 1];
    let encoded = [0xAB];

    benchmark("kata/encode", || {
        encode_into(black_box(&value), black_box(&mut buffer)).unwrap();

        black_box(buffer)
    });

    benchmark("manual/encode", || {
        let value = black_box(value);

        assert!(value.level <= 100);

        (value.level << 1) | u8::from(value.charging)
    });

    benchmark("kata/decode", || {
        decode::<Battery>(black_box(&encoded)).unwrap()
    });

    benchmark("manual/decode", || {
        let byte = black_box(encoded[0]);
        let level = byte >> 1;

        assert!(level <= 100);

        Battery {
            level,
            charging: byte & 1 != 0,
        }
    });
}

fn byte_slice() {
    println!("\nBounded byte slice: 128 bytes");

    let payload = [0xABu8; 128];
    let mut buffer = [0u8; 129];
    let mut encoded = [0u8; 129];

    encoded[0] = payload.len() as u8;
    encoded[1..].copy_from_slice(&payload);

    benchmark("kata/encode", || {
        let mut writer = Writer::new(black_box(&mut buffer));

        max_len::encode(
            black_box(payload.as_slice()),
            255,
            Optimization::Size,
            &mut writer,
        )
        .unwrap();

        black_box(writer.as_bytes());
    });

    benchmark("manual/encode", || {
        let payload = black_box(payload.as_slice());
        let buffer = black_box(&mut buffer);

        buffer[0] = u8::try_from(payload.len()).unwrap();
        buffer[1..].copy_from_slice(payload);

        black_box(buffer.as_slice());
    });

    benchmark("kata/decode", || {
        let mut reader = Reader::new(black_box(&encoded));

        max_len::decode::<&[u8]>(255, Optimization::Size, &mut reader).unwrap()
    });

    benchmark("manual/decode", || {
        let encoded = black_box(&encoded);
        let len = usize::from(encoded[0]);

        &encoded[1..1 + len]
    });
}

fn boolean_array() {
    println!("\nBoolean array: 64 elements");

    let values = [true; 64];
    let mut buffer = [0u8; 8];
    let encoded = [0xFFu8; 8];

    benchmark("kata/encode", || {
        encode_into(black_box(&values), black_box(&mut buffer)).unwrap();

        black_box(buffer)
    });

    benchmark("kata/decode", || {
        decode::<[bool; 64]>(black_box(&encoded)).unwrap()
    });
}

fn main() {
    println!("Kata codec benchmarks");
    println!("Iterations per benchmark: {ITERATIONS}");

    primitive();
    battery();
    byte_slice();
    boolean_array();
}
