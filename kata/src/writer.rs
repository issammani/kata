use crate::Error;
use crate::cursor::Cursor;

/// Writes bits and bytes into a caller-provided buffer.
///
/// Bits are written most significant bit first (MSB-first).
/// The writer does not allocate memory or determine how many
/// bits a value requires. The caller specifies the bit width.
/// The two values are packed into a single byte:
///
/// ```text
/// 5  = 101   (3 bits)
/// 19 = 10011 (5 bits)
///
///      101 10011
///      └─┘ └───┘
///       5    19
///
/// Result: 10110011 (0xB3)
/// ```
pub struct Writer<'a> {
    buffer: &'a mut [u8],
    cursor: Cursor,
}

impl<'a> Writer<'a> {
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self {
            buffer,
            cursor: Cursor::new(),
        }
    }

    /// Returns the current position in bits.
    pub fn position(&self) -> usize {
        self.cursor.position()
    }

    /// Returns the number of bytes occupied by the written bits,
    /// including any partially written byte.
    pub fn len(&self) -> usize {
        self.cursor.byte_len()
    }

    /// Returns whether no bits have been written.
    pub fn is_empty(&self) -> bool {
        self.cursor.position() == 0
    }

    /// Returns the portion of the buffer occupied by written bits.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer[..self.len()]
    }

    /// Writes a single bit at the current position.
    ///
    /// Bits are written from left to right within each byte:
    ///
    /// ```text
    /// Position:  0 1 2 3 4 5 6 7
    /// Bit index: 7 6 5 4 3 2 1 0
    ///            └─────────────┘
    ///                 byte
    /// ```
    pub fn write_bit(&mut self, bit: bool) -> Result<(), Error> {
        // Locate the byte containing the current bit position.
        let byte = self.cursor.byte_index();

        // Convert the position within the byte to an MSB-first
        // shift. Position 0 corresponds to the highest bit.
        let offset = self.cursor.bit_offset();

        let target = self.buffer.get_mut(byte).ok_or(Error::BufferTooSmall)?;

        // Create a mask containing only the bit we want to modify.
        // For example, an offset of 5 produces:
        // 00100000
        let mask = 1u8 << offset;

        if bit {
            // Set the selected bit without affecting other bits.
            *target |= mask;
        } else {
            // Clear the selected bit without affecting other bits.
            *target &= !mask;
        }

        self.cursor.advance(1);

        Ok(())
    }

    /// Writes an integer using exactly `width` bits.
    ///
    /// The value must fit within the requested width.
    /// A width of zero is valid only when the value is zero.
    ///
    /// Values can span multiple bytes:
    ///
    /// ```text
    /// Value:  1010 1011 1100
    ///
    /// Byte 0: 1010 1011
    /// Byte 1: 1100 ....
    /// ```
    pub fn write_bits(&mut self, value: u64, width: u32) -> Result<(), Error> {
        if width > u64::BITS {
            return Err(Error::InvalidBitWidth);
        }

        // Any remaining set bits after shifting indicate that
        // the value cannot be represented using the given width.
        if width < u64::BITS && value >> width != 0 {
            return Err(Error::ValueExceedsBitWidth);
        }

        // Check capacity before writing anything so a failed
        // operation does not leave a partially written value.
        self.ensure_capacity(width as usize)?;

        if width == 0 {
            return Ok(());
        }

        let width_in_bits = width as usize;

        if self.cursor.is_aligned() && width_in_bits.is_multiple_of(Cursor::BITS_PER_BYTE) {
            return self.write_aligned(value, width);
        }

        self.write_unaligned(value, width_in_bits);

        Ok(())
    }

    /// Advances to the next byte boundary by writing zero bits.
    /// Does nothing if the writer is already byte-aligned.
    ///
    /// ```text
    /// Before: 101.....
    /// After:  10100000
    ///            └───┘
    ///            padding
    /// ```
    pub fn align(&mut self) -> Result<(), Error> {
        // The second modulo ensures that an already aligned
        // position requires zero padding rather than eight bits.
        //
        // position = 3: (8 - 3) % 8 = 5
        // position = 8: (8 - 0) % 8 = 0
        let padding = self.cursor.padding();
        self.write_bits(0, padding as u32)
    }

    /// Writes a byte slice starting at the next byte boundary.
    ///
    /// Byte alignment allows a corresponding reader to borrow
    /// the encoded slice directly without reconstructing its
    /// contents bit by bit.
    ///
    /// This method does not write a length prefix.
    ///
    /// ```text
    /// Before:
    /// [101.....] [........] [........] ...
    ///
    /// After:
    /// [10100000] [   h    ] [   e    ] [   l    ] ...
    ///     ↑
    /// Zero padding
    /// ```
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Error> {
        // Include alignment padding in the capacity check.
        // Checked arithmetic prevents integer overflow when
        // calculating the required number of bits.
        let required = self
            .cursor
            .aligned_bits(bytes.len())
            .ok_or(Error::BufferTooSmall)?;

        self.ensure_capacity(required)?;
        self.align()?;

        // Once aligned, the payload can be copied directly
        // instead of writing each individual bit.
        let start = self.cursor.byte_index();
        let end = start + bytes.len();

        self.buffer[start..end].copy_from_slice(bytes);
        self.cursor.advance(bytes.len() * Cursor::BITS_PER_BYTE);

        Ok(())
    }

    /// Writes the largest available chunk into each successive byte.
    /// The caller must validate the value, width and capacity first.
    /// Benchmarks show that inlining this method reduces aligned
    /// integer throughput.
    #[inline(never)]
    fn write_unaligned(&mut self, value: u64, width: usize) {
        let mut remaining = width;

        while remaining > 0 {
            let available = self.cursor.remaining_in_byte();
            let count = remaining.min(available);
            let shift = available - count;
            let mask = u8::MAX >> (Cursor::BITS_PER_BYTE - count);
            let chunk = ((value >> (remaining - count)) as u8) & mask;
            let target = &mut self.buffer[self.cursor.byte_index()];

            // Clear only the destination bits, then insert the chunk.
            *target = (*target & !(mask << shift)) | (chunk << shift);
            self.cursor.advance(count);
            remaining -= count;
        }
    }

    /// Writes a whole number of bytes at a byte-aligned position.
    ///
    /// Native integer widths use fixed-size big-endian conversions
    /// to avoid bit-by-bit processing and dynamically sized copies.
    /// Other byte widths use the generic byte-copy path.
    ///
    /// The caller must validate the width and buffer capacity first.
    #[inline]
    fn write_aligned(&mut self, value: u64, width: u32) -> Result<(), Error> {
        let width_in_bits = width as usize;
        let start = self.cursor.byte_index();
        let len = width_in_bits / Cursor::BITS_PER_BYTE;
        let end = start + len;
        let target = &mut self.buffer[start..end];

        match width {
            u8::BITS => target[0] = value as u8,
            u16::BITS => target.copy_from_slice(&(value as u16).to_be_bytes()),
            u32::BITS => target.copy_from_slice(&(value as u32).to_be_bytes()),
            u64::BITS => target.copy_from_slice(&value.to_be_bytes()),
            _ => {
                let bytes = value.to_be_bytes();
                target.copy_from_slice(&bytes[bytes.len() - len..]);
            }
        }

        self.cursor.advance(width_in_bits);

        Ok(())
    }

    /// Checks whether the buffer can accommodate additional bits
    /// without modifying its contents or the current position.
    fn ensure_capacity(&self, bits: usize) -> Result<(), Error> {
        if !self.cursor.fits(bits, self.buffer.len()) {
            return Err(Error::BufferTooSmall);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_writer_is_empty() {
        let mut buffer = [0u8; 1];
        let writer = Writer::new(&mut buffer);

        assert!(writer.is_empty());
        assert_eq!(writer.position(), 0);
        assert_eq!(writer.len(), 0);
        assert_eq!(writer.as_bytes(), &[]);
    }

    #[test]
    fn packs_values_msb_first() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(5, 3).unwrap();
        writer.write_bits(19, 5).unwrap();

        assert_eq!(writer.as_bytes(), &[0xB3]);
        assert_eq!(writer.position(), 8);
    }

    #[test]
    fn write_bit_sets_and_clears_without_touching_neighbours() {
        let mut buffer = [0b0101_0101];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bit(true).unwrap();
        writer.write_bit(false).unwrap();

        assert_eq!(writer.as_bytes(), &[0b1001_0101]);
    }

    #[test]
    fn len_counts_partial_bytes() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bit(true).unwrap();
        assert_eq!(writer.len(), 1);

        writer.write_bits(0, 8).unwrap();
        assert_eq!(writer.len(), 2);
        assert!(!writer.is_empty());
    }

    #[test]
    fn write_bits_spans_bytes() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0b1010_1011_1100, 12).unwrap();

        assert_eq!(writer.as_bytes(), &[0b1010_1011, 0b1100_0000]);
        assert_eq!(writer.position(), 12);
    }

    #[test]
    fn write_bits_accepts_full_width() {
        let mut buffer = [0u8; 8];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(u64::MAX, u64::BITS).unwrap();

        assert_eq!(writer.as_bytes(), &[0xFF; 8]);
    }

    #[test]
    fn write_bits_zero_width() {
        let mut buffer = [];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(writer.write_bits(0, 0), Ok(()));
        assert_eq!(writer.write_bits(1, 0), Err(Error::ValueExceedsBitWidth));
        assert!(writer.is_empty());
    }

    #[test]
    fn write_bits_rejects_invalid_width() {
        let mut buffer = [0u8; 16];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(
            writer.write_bits(0, u64::BITS + 1),
            Err(Error::InvalidBitWidth)
        );
        assert!(writer.is_empty());
    }

    #[test]
    fn write_bits_rejects_value_wider_than_width() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(writer.write_bits(8, 3), Err(Error::ValueExceedsBitWidth));
        assert!(writer.is_empty());
    }

    #[test]
    fn write_bits_failure_leaves_no_partial_write() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0b101, 3).unwrap();

        assert_eq!(writer.write_bits(0x3F, 6), Err(Error::BufferTooSmall));
        assert_eq!(writer.position(), 3);
        assert_eq!(writer.as_bytes(), &[0b1010_0000]);
    }

    #[test]
    fn write_bit_fails_when_full() {
        let mut buffer = [];
        let mut writer = Writer::new(&mut buffer);

        assert_eq!(writer.write_bit(true), Err(Error::BufferTooSmall));
        assert_eq!(writer.position(), 0);
    }

    #[test]
    fn align_pads_with_zeros() {
        let mut buffer = [0xFF; 1];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0b101, 3).unwrap();
        writer.align().unwrap();

        assert_eq!(writer.as_bytes(), &[0b1010_0000]);
        assert_eq!(writer.position(), 8);
    }

    #[test]
    fn align_is_noop_when_aligned() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        writer.align().unwrap();
        assert_eq!(writer.position(), 0);

        writer.write_bits(0xAB, 8).unwrap();
        writer.align().unwrap();
        assert_eq!(writer.position(), 8);
    }

    #[test]
    fn write_bytes_aligns_first() {
        let mut buffer = [0u8; 4];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0b101, 3).unwrap();
        writer.write_bytes(b"hel").unwrap();

        assert_eq!(writer.as_bytes(), &[0b1010_0000, b'h', b'e', b'l']);
        assert_eq!(writer.position(), 32);
    }

    #[test]
    fn write_bytes_when_aligned_adds_no_padding() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bytes(b"hi").unwrap();

        assert_eq!(writer.as_bytes(), b"hi");
    }

    #[test]
    fn write_bytes_empty_slice_still_aligns() {
        let mut buffer = [0u8; 1];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bit(true).unwrap();
        writer.write_bytes(&[]).unwrap();

        assert_eq!(writer.position(), 8);
    }

    #[test]
    fn write_bytes_failure_leaves_state_untouched() {
        let mut buffer = [0u8; 2];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0b101, 3).unwrap();

        // Fits without padding, but not with it.
        assert_eq!(writer.write_bytes(b"ab"), Err(Error::BufferTooSmall));
        assert_eq!(writer.position(), 3);
        assert_eq!(writer.as_bytes(), &[0b1010_0000]);
    }

    #[test]
    fn mixed_writes_round_trip_layout() {
        let mut buffer = [0u8; 5];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(1, 1).unwrap();
        writer.write_bytes(b"ok").unwrap();
        writer.write_bits(0xF, 4).unwrap();
        writer.align().unwrap();
        writer.write_bits(0x7F, 7).unwrap();

        assert_eq!(writer.as_bytes(), &[0x80, b'o', b'k', 0xF0, 0xFE]);
    }

    #[test]
    fn aligned_write_preserves_surrounding_bytes() {
        let mut buffer = [0xFF; 5];
        let mut writer = Writer::new(&mut buffer);

        writer.write_bits(0x12, 8).unwrap();
        writer.write_bits(0x345678, 24).unwrap();

        assert_eq!(writer.position(), 32);
        assert_eq!(buffer, [0x12, 0x34, 0x56, 0x78, 0xFF]);
    }

    #[test]
    fn unaligned_full_width_write_preserves_neighbors() {
        let mut buffer = [0xFF; 9];
        let mut writer = Writer::new(&mut buffer);
        writer.write_bits(7, 3).unwrap();
        writer.write_bits(0, 64).unwrap();
        assert_eq!(writer.position(), 67);
        assert_eq!(buffer, [0xE0, 0, 0, 0, 0, 0, 0, 0, 0x1F]);
    }
}
