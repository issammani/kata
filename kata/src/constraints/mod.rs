//! Constraints that restrict the representation of encoded values.

pub mod max_len;
pub mod range;

pub use max_len::{DecodeLength, EncodeLength};
pub use range::Range;
