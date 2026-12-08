//! A minimal, dependency-free binary codec for Rust.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

mod bytes;
mod composite;
pub mod constraints;
mod cursor;
mod decode;
#[cfg(all(doctest, feature = "derive"))]
mod diagnostics;
mod encode;
mod error;
mod layout;
#[cfg(feature = "alloc")]
mod owned;
mod reader;
mod types;
mod writer;

pub use constraints::{DecodeLength, EncodeLength, Range};
pub use decode::{Decode, decode};
pub use encode::{Encode, encode_into};
pub use error::Error;
pub use layout::Optimization;
pub use reader::Reader;
pub use writer::Writer;

#[cfg(feature = "derive")]
pub use kata_derive::{Decode, Encode};
