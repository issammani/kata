//! A minimal, dependency-free binary codec for Rust.

#![forbid(unsafe_code)]
mod error;
mod layout;
mod reader;
mod writer;

pub use error::Error;
pub use layout::Optimization;
pub use reader::Reader;
pub use writer::Writer;
