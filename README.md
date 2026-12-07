
# kata

A minimal, dependency-free binary codec for Rust.

Kata aims to generate compact binary representations from native Rust types and explicit encoding constraints.

## Design goals

- Zero third-party dependencies.
- No unsafe code.
- Native Rust types.
- Composable traits.
- Explicit encoding constraints.
- Compile-time optimization.

## Usage

```rust
use kata::{decode, encode_into};

let mut buffer = [0u8; 8];

let len = encode_into(&42u16, &mut buffer).unwrap();
let value: u16 = decode(&buffer[..len]).unwrap();

assert_eq!(value, 42);
```

Custom types implement `Encode` and `Decode`. Constraints are exposed through the `Range`, `EncodeLength`, and `DecodeLength` traits.

## Supported types

- Booleans.
- Signed and unsigned integers up to 64 bits.
- Borrowed byte slices.
- Fixed-size arrays.
- `Option<T>`.
- `Vec<T>` and `String` with the `alloc` feature.

## Encoding

Values are encoded most significant bit first, using big-endian byte order. Consecutive values are bit-packed, with byte alignment for borrowed byte slices and strings.

Range and length constraints support two optimization strategies:

- `Size`: minimum required bit width.
- `Speed`: smallest supported native integer width.

## no_std

The runtime is `no_std`. The default `alloc` feature enables allocation-backed types and can be disabled for heap-free environments.

## Benchmarks

```sh
cargo bench --bench codec
```

Historical benchmark results are available in `benchmarks/`.

## License

MIT
