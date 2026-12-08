use std::hint::black_box;
use std::time::Instant;

use kata::constraints::{max_len, range};
use kata::{decode, encode_into, Decode, Encode, Error, Optimization, Reader, Writer};

const ITERATIONS: u64 = 1_000_000;

#[derive(Encode, Decode)]
struct DerivedBattery {
    #[kata(range = 0..=100)]
    level: u8,
    charging: bool,
}

struct ManualBattery {
    level: u8,
    charging: bool,
}

impl Encode for ManualBattery {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        range::encode(&self.level, 0, 100, Optimization::Size, writer)?;
        self.charging.encode_to(writer)
    }
}

impl Decode<'_> for ManualBattery {
    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(Self {
            level: range::decode(0, 100, Optimization::Size, reader)?,
            charging: bool::decode_from(reader)?,
        })
    }
}

#[derive(Encode, Decode)]
struct DerivedPayload<'a> {
    #[kata(max_len = 255)]
    bytes: &'a [u8],
}

struct ManualPayload<'a> {
    bytes: &'a [u8],
}

impl Encode for ManualPayload<'_> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        max_len::encode(&self.bytes, 255, Optimization::Size, writer)
    }
}

impl<'input: 'a, 'a> Decode<'input> for ManualPayload<'a> {
    fn decode_from(reader: &mut Reader<'input>) -> Result<Self, Error> {
        Ok(Self {
            bytes: max_len::decode(255, Optimization::Size, reader)?,
        })
    }
}

#[derive(Encode, Decode)]
enum DerivedRequest<'a> {
    Get {
        #[kata(max_len = 255)]
        key: &'a [u8],
    },
    Put {
        #[kata(max_len = 255)]
        key: &'a [u8],

        #[kata(max_len = 65535)]
        value: &'a [u8],
    },
    Delete {
        #[kata(max_len = 255)]
        key: &'a [u8],
    },
}

enum ManualRequest<'a> {
    Get { key: &'a [u8] },
    Put { key: &'a [u8], value: &'a [u8] },
    Delete { key: &'a [u8] },
}

impl Encode for ManualRequest<'_> {
    fn encode_to(&self, writer: &mut Writer<'_>) -> Result<(), Error> {
        match self {
            Self::Get { key } => {
                range::encode(&0u64, 0, 2, Optimization::Size, writer)?;
                max_len::encode(key, 255, Optimization::Size, writer)?;
            }
            Self::Put { key, value } => {
                range::encode(&1u64, 0, 2, Optimization::Size, writer)?;
                max_len::encode(key, 255, Optimization::Size, writer)?;
                max_len::encode(value, 65535, Optimization::Size, writer)?;
            }
            Self::Delete { key } => {
                range::encode(&2u64, 0, 2, Optimization::Size, writer)?;
                max_len::encode(key, 255, Optimization::Size, writer)?;
            }
        }

        Ok(())
    }
}

impl<'input: 'a, 'a> Decode<'input> for ManualRequest<'a> {
    fn decode_from(reader: &mut Reader<'input>) -> Result<Self, Error> {
        match range::decode::<u64>(0, 2, Optimization::Size, reader)? {
            0 => Ok(Self::Get {
                key: max_len::decode(255, Optimization::Size, reader)?,
            }),
            1 => Ok(Self::Put {
                key: max_len::decode(255, Optimization::Size, reader)?,
                value: max_len::decode(65535, Optimization::Size, reader)?,
            }),
            2 => Ok(Self::Delete {
                key: max_len::decode(255, Optimization::Size, reader)?,
            }),
            _ => Err(Error::ValueOutOfRange),
        }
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

/// Verifies that both implementations produce identical representations.
fn verify_encoding(derived: &impl Encode, manual: &impl Encode, buffer: &mut [u8]) -> usize {
    let mut expected = [0u8; 256];

    let derived_len = encode_into(derived, buffer).unwrap();
    let manual_len = encode_into(manual, &mut expected).unwrap();

    assert_eq!(derived_len, manual_len);
    assert_eq!(buffer[..derived_len], expected[..manual_len]);

    derived_len
}

/// Compares derived and handwritten encoders.
fn benchmark_encode(derived: &impl Encode, manual: &impl Encode, buffer: &mut [u8]) {
    benchmark("derived/encode", || {
        let len = encode_into(black_box(derived), black_box(&mut *buffer)).unwrap();

        black_box(&buffer[..len]);

        len
    });

    benchmark("manual/encode", || {
        let len = encode_into(black_box(manual), black_box(&mut *buffer)).unwrap();

        black_box(&buffer[..len]);

        len
    });
}

/// Compares derived and handwritten decoders.
fn benchmark_decode<'a, D, M>(encoded: &'a [u8])
where
    D: Decode<'a>,
    M: Decode<'a>,
{
    benchmark("derived/decode", || {
        decode::<D>(black_box(encoded)).unwrap()
    });

    benchmark("manual/decode", || decode::<M>(black_box(encoded)).unwrap());
}

fn battery() {
    println!("\nConstrained battery");

    let derived = DerivedBattery {
        level: 85,
        charging: true,
    };

    let manual = ManualBattery {
        level: 85,
        charging: true,
    };

    let mut buffer = [0u8; 1];

    let len = verify_encoding(&derived, &manual, &mut buffer);

    println!("Encoded size: {len} bytes");

    benchmark_encode(&derived, &manual, &mut buffer);

    benchmark_decode::<DerivedBattery, ManualBattery>(&buffer[..len]);
}

fn payload() {
    println!("\nBorrowed payload: 128 bytes");

    let bytes = [42u8; 128];

    let derived = DerivedPayload { bytes: &bytes };
    let manual = ManualPayload { bytes: &bytes };

    let mut buffer = [0u8; 129];

    let len = verify_encoding(&derived, &manual, &mut buffer);

    println!("Encoded size: {len} bytes");

    benchmark_encode(&derived, &manual, &mut buffer);

    benchmark_decode::<DerivedPayload<'_>, ManualPayload<'_>>(&buffer[..len]);
}

fn request() {
    println!("\nRequest: Put");

    let key = b"example";
    let value = [42u8; 128];

    let derived = DerivedRequest::Put { key, value: &value };

    let manual = ManualRequest::Put { key, value: &value };

    let mut buffer = [0u8; 256];

    let len = verify_encoding(&derived, &manual, &mut buffer);

    println!("Encoded size: {len} bytes");

    benchmark_encode(&derived, &manual, &mut buffer);

    benchmark_decode::<DerivedRequest<'_>, ManualRequest<'_>>(&buffer[..len]);
}

fn main() {
    println!("Kata derive benchmarks");
    println!("Iterations: {ITERATIONS}");

    battery();
    payload();
    request();
}
