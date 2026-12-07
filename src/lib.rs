//! A minimal, dependency-free binary codec for Rust.

#![forbid(unsafe_code)]
mod reader;
mod writer;

pub use reader::Reader;
pub use writer::Writer;
