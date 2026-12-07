use core::fmt;

/// An error encountered while encoding or decoding a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The output buffer has insufficient space.
    BufferTooSmall,

    /// The input buffer contains insufficient data.
    UnexpectedEof,

    /// The requested bit width is unsupported.
    InvalidBitWidth,

    /// The value cannot be represented using the requested bit width.
    ValueExceedsBitWidth,

    /// The encoded length exceeds the platform's addressable size.
    LengthOverflow,

    /// The value falls outside the supported range.
    ValueOutOfRange,

    /// The specified range is invalid or unsupported by the type.
    InvalidRange,

    /// The input contains an invalid UTF-8 sequence.
    InvalidUtf8,

    /// Memory could not be allocated for the decoded value.
    AllocationFailed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl core::error::Error for Error {}
