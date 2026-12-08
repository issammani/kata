//! Invalid schema declarations.
//!
//! Kata rejects unsupported declarations and malformed encoding
//! constraints during macro expansion or trait resolution.
//!
//! ## Unknown container attributes
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! #[kata(unknown = true)]
//! struct Message(u8);
//! ```
//!
//! ## Invalid optimization strategies
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! #[kata(optimize = "unknown")]
//! struct Message(u8);
//! ```
//!
//! ## Reversed ranges
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! struct Message {
//!     #[kata(range = 100..=0)]
//!     value: u8,
//! }
//! ```
//!
//! ## Multiple field constraints
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! struct Message {
//!     #[kata(range = 0..=100, max_len = 255)]
//!     value: u8,
//! }
//! ```
//!
//! ## Unsupported range types
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! struct Message {
//!     #[kata(range = 0..=100)]
//!     value: bool,
//! }
//! ```
//!
//! ## Unsupported length types
//!
//! ```compile_fail
//! use kata::{Decode, decode};
//!
//! #[derive(Decode)]
//! struct Message {
//!     #[kata(max_len = 255)]
//!     value: u32,
//! }
//!
//! let _ = decode::<Message>(&[]);
//! ```
//!
//! ## Explicit enum discriminants
//!
//! ```compile_fail
//! use kata::Encode;
//!
//! #[derive(Encode)]
//! enum Status {
//!     Ready = 1,
//!     Busy = 2,
//! }
//! ```
//!
//! ## Empty enums
//!
//! ```compile_fail
//! use kata::Decode;
//!
//! #[derive(Decode)]
//! enum Empty {}
//! ```
