//! A minimal, dependency-free binary codec for Rust.

#![forbid(unsafe_code)]
mod error;
mod reader;
mod writer;

pub use error::Error;
pub use reader::Reader;
pub use writer::Writer;
