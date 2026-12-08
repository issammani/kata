use crate::Error;
use crate::cursor::Cursor;

/// Reads bits and bytes from a caller-provided buffer.
///
/// Bits are read most significant bit first (MSB-first).
/// The reader does not allocate memory.
///
/// ```text
/// Input: 10110011 (0xB3)
///
///        101 10011
///        └─┘ └───┘
///         5    19
///
/// read_bits(3) = 5
/// read_bits(5) = 19
/// ```
pub struct Reader<'a> {
    buffer: &'a [u8],
    cursor: Cursor,
}

impl<'a> Reader<'a> {
    pub fn new(buffer: &'a [u8]) -> Self {
        Self {
            buffer,
            cursor: Cursor::new(),
        }
    }

    /// Returns the current position in bits.
    pub fn position(&self) -> usize {
        self.cursor.position()
    }

    /// Reads a single bit at the current position.
    ///
    /// Bits are read from left to right within each byte:
    ///
    /// ```text
    /// Position:  0 1 2 3 4 5 6 7
    /// Bit index: 7 6 5 4 3 2 1 0
    ///            └─────────────┘
    ///                 byte
    /// ```
    pub fn read_bit(&mut self) -> Result<bool, Error> {
        // Locate the byte containing the current bit position.
        let byte = self.cursor.byte_index();

        // Convert the position within the byte to an MSB-first
        // shift. Position 0 corresponds to the highest bit.
        let offset = self.cursor.bit_offset();

        let source = self.buffer.get(byte).ok_or(Error::UnexpectedEof)?;

        // Isolate the requested bit by shifting it to the
        // least significant position.
        //
        // For example, reading bit index 5:
        //
        // 10110011 >> 5 = 00000101
        // 00000101 &  1 = 00000001
        let bit = (source >> offset) & 1 != 0;

        self.cursor.advance(1);

        Ok(bit)
    }

    /// Reads exactly `width` bits into an unsigned integer.
    ///
    /// A width of zero returns zero without advancing the reader.
    ///
    /// Values can span multiple bytes:
    ///
    /// ```text
    /// Byte 0: 1010 1011
    /// Byte 1: 1100 ....
    ///
    /// Result: 1010 1011 1100 (0xABC)
    /// ```
    pub fn read_bits(&mut self, width: u32) -> Result<u64, Error> {
        if width > u64::BITS {
            return Err(Error::InvalidBitWidth);
        }

        // Check capacity before reading anything so a failed
        // operation does not leave a partially consumed value.
        self.ensure_capacity(width as usize)?;

        if width == 0 {
            return Ok(0);
        }

        let width_in_bits = width as usize;

        if self.cursor.is_aligned() && width_in_bits.is_multiple_of(Cursor::BITS_PER_BYTE) {
            return self.read_aligned(width);
        }

        Ok(self.read_unaligned(width_in_bits))
    }

    /// Advances to the next byte boundary.
    ///
    /// Does nothing if the reader is already byte-aligned.
    /// Padding bits are skipped without validating their values.
    ///
    /// ```text
    /// Before:
    /// [10100000] [........]
    ///     ^
    ///     position = 3
    ///
    /// After:
    /// [10100000] [........]
    ///             ^
    ///             position = 8
    /// ```
    pub fn align(&mut self) -> Result<(), Error> {
        let padding = self.cursor.padding();

        self.ensure_capacity(padding)?;
        self.cursor.advance(padding);

        Ok(())
    }

    /// Reads a byte slice starting at the next byte boundary.
    ///
    /// The returned slice borrows directly from the input buffer.
    /// No allocation or copying is performed.
    ///
    /// This method does not read a length prefix.
    ///
    /// ```text
    /// Buffer:
    /// [10100000] [ h ] [ e ] [ l ]
    ///     ^       └─────────────┘
    ///  position    returned slice
    ///
    /// read_bytes(3) = b"hel"
    /// ```
    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], Error> {
        // Include alignment padding in the capacity check.
        // Checked arithmetic prevents integer overflow when
        // calculating the required number of bits.
        let required = self.cursor.aligned_bits(len).ok_or(Error::UnexpectedEof)?;

        self.ensure_capacity(required)?;
        self.align()?;

        // Once aligned, borrow the requested bytes directly
        // from the original buffer instead of reconstructing
        // their contents bit by bit.
        let start = self.cursor.byte_index();
        let end = start + len;

        self.cursor.advance(len * Cursor::BITS_PER_BYTE);

        Ok(&self.buffer[start..end])
    }

    /// Reads the largest available chunk from each successive byte.
    /// The caller must validate the width and capacity first.
    /// Benchmarks show that inlining this method reduces aligned
    /// integer throughput.
    #[inline(never)]
    fn read_unaligned(&mut self, width: usize) -> u64 {
        let mut remaining = width;
        let mut value = 0u64;

        while remaining > 0 {
            let available = self.cursor.remaining_in_byte();
            let count = remaining.min(available);
            let shift = available - count;
            let mask = u8::MAX >> (Cursor::BITS_PER_BYTE - count);
            let byte = self.buffer[self.cursor.byte_index()];
            let chunk = (byte >> shift) & mask;

            value = (value << count) | u64::from(chunk);
            self.cursor.advance(count);
            remaining -= count;
        }

        value
    }

    /// Reads a whole number of bytes at a byte-aligned position.
    ///
    /// Native integer widths use fixed-size big-endian conversions
    /// to avoid bit-by-bit processing and dynamically sized copies.
    /// Other byte widths use the generic byte-copy path.
    ///
    /// The caller must validate the width and buffer capacity first.
    #[inline]
    fn read_aligned(&mut self, width: u32) -> Result<u64, Error> {
        let width_in_bits = width as usize;
        let start = self.cursor.byte_index();
        let len = width_in_bits / Cursor::BITS_PER_BYTE;
        let end = start + len;
        let bytes = &self.buffer[start..end];

        let value = match width {
            u8::BITS => u64::from(bytes[0]),
            u16::BITS => u64::from(u16::from_be_bytes([bytes[0], bytes[1]])),
            u32::BITS => u64::from(u32::from_be_bytes(
                bytes.try_into().map_err(|_| Error::UnexpectedEof)?,
            )),
            u64::BITS => u64::from_be_bytes(bytes.try_into().map_err(|_| Error::UnexpectedEof)?),
            _ => {
                let mut value = [0u8; core::mem::size_of::<u64>()];
                let offset = value.len() - len;

                value[offset..].copy_from_slice(bytes);
                u64::from_be_bytes(value)
            }
        };

        self.cursor.advance(width_in_bits);

        Ok(value)
    }

    /// Checks whether the buffer contains enough remaining bits
    /// without modifying the current position.
    fn ensure_capacity(&self, bits: usize) -> Result<(), Error> {
        if !self.cursor.fits(bits, self.buffer.len()) {
            return Err(Error::UnexpectedEof);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Writer;

    #[test]
    fn new_reader_starts_at_zero() {
        let reader = Reader::new(&[0xFF]);

        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn reads_values_msb_first() {
        let mut reader = Reader::new(&[0xB3]);

        assert_eq!(reader.read_bits(3), Ok(5));
        assert_eq!(reader.read_bits(5), Ok(19));
        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn read_bit_extracts_individual_bits() {
        let mut reader = Reader::new(&[0b1010_0000]);

        assert_eq!(reader.read_bit(), Ok(true));
        assert_eq!(reader.read_bit(), Ok(false));
        assert_eq!(reader.read_bit(), Ok(true));
        assert_eq!(reader.position(), 3);
    }

    #[test]
    fn read_bits_spans_bytes() {
        let mut reader = Reader::new(&[0b1010_1011, 0b1100_0000]);

        assert_eq!(reader.read_bits(12), Ok(0xABC));
        assert_eq!(reader.position(), 12);
    }

    #[test]
    fn read_bits_accepts_full_width() {
        let mut reader = Reader::new(&[0xFF; 8]);

        assert_eq!(reader.read_bits(u64::BITS), Ok(u64::MAX));
    }

    #[test]
    fn read_bits_zero_width() {
        let mut reader = Reader::new(&[]);

        assert_eq!(reader.read_bits(0), Ok(0));
        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn read_bits_rejects_invalid_width() {
        let mut reader = Reader::new(&[0xFF; 16]);

        assert_eq!(reader.read_bits(u64::BITS + 1), Err(Error::InvalidBitWidth));

        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn read_bits_failure_leaves_position_untouched() {
        let mut reader = Reader::new(&[0b1010_0000]);

        assert_eq!(reader.read_bits(3), Ok(5));
        assert_eq!(reader.read_bits(6), Err(Error::UnexpectedEof));
        assert_eq!(reader.position(), 3);
    }

    #[test]
    fn read_bit_fails_when_exhausted() {
        let mut reader = Reader::new(&[]);

        assert_eq!(reader.read_bit(), Err(Error::UnexpectedEof));
        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn align_skips_padding() {
        let mut reader = Reader::new(&[0b1010_0000, 0xFF]);

        assert_eq!(reader.read_bits(3), Ok(5));

        reader.align().unwrap();

        assert_eq!(reader.position(), 8);
        assert_eq!(reader.read_bits(8), Ok(0xFF));
    }

    #[test]
    fn align_is_noop_when_aligned() {
        let mut reader = Reader::new(&[0xAB]);

        reader.align().unwrap();
        assert_eq!(reader.position(), 0);

        reader.read_bits(8).unwrap();
        reader.align().unwrap();

        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn read_bytes_aligns_first() {
        let mut reader = Reader::new(b"\xA0hel");

        assert_eq!(reader.read_bits(3), Ok(5));
        assert_eq!(reader.read_bytes(3), Ok(&b"hel"[..]));
        assert_eq!(reader.position(), 32);
    }

    #[test]
    fn read_bytes_when_aligned_skips_no_bits() {
        let mut reader = Reader::new(b"hi");

        assert_eq!(reader.read_bytes(2), Ok(&b"hi"[..]));
        assert_eq!(reader.position(), 16);
    }

    #[test]
    fn read_bytes_empty_slice_still_aligns() {
        let mut reader = Reader::new(&[0x80]);

        reader.read_bit().unwrap();

        assert_eq!(reader.read_bytes(0), Ok(&[][..]));
        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn read_bytes_failure_leaves_state_untouched() {
        let mut reader = Reader::new(&[0xA0, b'a']);

        reader.read_bits(3).unwrap();

        assert_eq!(reader.read_bytes(2), Err(Error::UnexpectedEof));

        assert_eq!(reader.position(), 3);
    }

    #[test]
    fn read_bytes_rejects_length_overflow() {
        let mut reader = Reader::new(&[]);

        assert_eq!(reader.read_bytes(usize::MAX), Err(Error::UnexpectedEof));

        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn read_bytes_borrows_original_buffer() {
        let buffer = b"hello";
        let mut reader = Reader::new(buffer);

        let bytes = reader.read_bytes(5).unwrap();

        // Both slices must point to the same memory.
        assert_eq!(bytes.as_ptr(), buffer.as_ptr());
    }

    #[test]
    fn borrowed_slices_survive_subsequent_reads() {
        let mut reader = Reader::new(b"helloworld");

        let first = reader.read_bytes(5).unwrap();
        let second = reader.read_bytes(5).unwrap();

        assert_eq!(first, b"hello");
        assert_eq!(second, b"world");
    }

    #[test]
    fn mixed_reads_round_trip_layout() {
        let mut buffer = [0u8; 5];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(1, 1).unwrap();
        writer.write_bytes(b"ok").unwrap();
        writer.write_bits(0xF, 4).unwrap();
        writer.align().unwrap();
        writer.write_bits(0x7F, 7).unwrap();

        let mut reader = Reader::new(writer.as_bytes());

        assert_eq!(reader.read_bits(1), Ok(1));
        assert_eq!(reader.read_bytes(2), Ok(&b"ok"[..]));
        assert_eq!(reader.read_bits(4), Ok(0xF));

        reader.align().unwrap();

        assert_eq!(reader.read_bits(7), Ok(0x7F));
        assert_eq!(reader.position(), 39);
    }

    #[test]
    fn aligned_read_supports_non_native_byte_widths() {
        let mut reader = Reader::new(&[0x12, 0x34, 0x56, 0x78, 0xFF]);

        assert_eq!(reader.read_bits(8), Ok(0x12));
        assert_eq!(reader.read_bits(24), Ok(0x345678));
        assert_eq!(reader.position(), 32);
        assert_eq!(reader.read_bits(8), Ok(0xFF));
    }

    #[test]
    fn unaligned_full_width_read() {
        let mut reader = Reader::new(&[0xFF; 9]);
        assert_eq!(reader.read_bits(3), Ok(7));
        assert_eq!(reader.read_bits(64), Ok(u64::MAX));
        assert_eq!(reader.position(), 67);
        assert_eq!(reader.read_bits(5), Ok(31));
    }
}
