//! A minimal, dependency-free binary codec for Rust.

#![forbid(unsafe_code)]

mod bytes;
mod decode;
mod encode;
mod error;
mod layout;
mod reader;
mod types;
mod writer;

pub use decode::{decode, Decode};
pub use encode::{encode_into, Encode};
pub use error::Error;
pub use layout::Optimization;
pub use reader::Reader;
pub use writer::Writer;
