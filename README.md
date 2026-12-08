
# kata

[![CI](https://github.com/issammani/kata/actions/workflows/ci.yml/badge.svg)](https://github.com/issammani/kata/actions/workflows/ci.yml)

A minimal, dependency-free binary codec for Rust.

Kata aims to generate compact binary representations from native Rust types and explicit encoding constraints.

## Design goals

- Zero runtime dependencies.
- No unsafe code.
- Native Rust types.
- Composable traits.
- Explicit encoding constraints.
- Compile-time optimization.

## Usage

```toml
[dependencies]
kata = { version = "0.1.0", features = ["derive"] }
```

```rust
use kata::{Decode, Encode, decode, encode_into};

#[derive(Encode, Decode, Debug, PartialEq)]
struct Battery {
    #[kata(range = 0..=100)]
    level: u8,
    charging: bool,
}

let battery = Battery {
    level: 85,
    charging: true,
};

let mut buffer = [0u8; 1];

let len = encode_into(&battery, &mut buffer).unwrap();
let decoded: Battery = decode(&buffer[..len]).unwrap();

assert_eq!(buffer, [0xAB]);
assert_eq!(battery, decoded);
```

Custom types can also implement `Encode` and `Decode` directly without enabling the derive feature.

## Supported types

- Booleans.
- Signed and unsigned integers up to 64 bits.
- Borrowed byte slices.
- Fixed-size arrays.
- `Option<T>`.
- `Vec<T>` and `String` with the `alloc` feature.
- Structs and enums with the `derive` feature.

Derived codecs support generic parameters, lifetimes and borrowed fields.

## Constraints

| Attribute | Description |
|---|---|
| `#[kata(range = min..=max)]` | Restricts a value to an inclusive range. |
| `#[kata(max_len = n)]` | Restricts the length of a sequence. |
| `#[kata(optimize = "size")]` | Uses the minimum required bit width. |
| `#[kata(optimize = "speed")]` | Uses the smallest supported native integer width. |

Size optimization is enabled by default.

Constraints are exposed through the `Range`, `EncodeLength`, and `DecodeLength` traits.

## Encoding

Values are encoded most significant bit first, using big-endian byte order. Consecutive values are bit-packed, with byte alignment for borrowed byte slices and strings.

Enum tags are assigned in declaration order. Changing field or variant order may change the encoded representation.

Borrowed byte slices are decoded directly from the input buffer without copying.

## Features

| Feature | Default | Description |
|---|---|---|
| `alloc` | Yes | Enables allocation-backed types. |
| `derive` | No | Enables procedural derive macros. |

The runtime is `no_std` and has no third-party dependencies. The optional derive crate uses `syn`, `quote`, and `proc-macro2`.

For heap-free environments:

```toml
[dependencies]
kata = { version = "0.1.0", default-features = false }
```

## Benchmarks

```sh
cargo bench --bench codec
cargo bench --features derive --bench derive
```

Historical benchmark results are available in [`benchmarks/`](benchmarks/).

## License

MIT
