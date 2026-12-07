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
    position: usize,
}

impl<'a> Writer<'a> {
    const BITS_PER_BYTE: usize = u8::BITS as usize;
    const BUFFER_TOO_SMALL: &'static str = "buffer too small";

    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self {
            buffer,
            position: 0,
        }
    }

    /// Returns the current position in bits.
    pub fn position(&self) -> usize {
        self.position
    }

    /// Returns the number of bytes occupied by the written bits,
    /// including any partially written byte.
    pub fn len(&self) -> usize {
        self.position.div_ceil(Self::BITS_PER_BYTE)
    }

    /// Returns whether no bits have been written.
    pub fn is_empty(&self) -> bool {
        self.position == 0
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
    pub fn write_bit(&mut self, bit: bool) -> Result<(), &'static str> {
        // Locate the byte containing the current bit position.
        let byte = self.position / Self::BITS_PER_BYTE;

        // Convert the position within the byte to an MSB-first
        // shift. Position 0 corresponds to the highest bit.
        let offset = (Self::BITS_PER_BYTE - 1) - self.position % Self::BITS_PER_BYTE;

        let target = self.buffer
            .get_mut(byte)
            .ok_or(Self::BUFFER_TOO_SMALL)?;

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

        self.position += 1;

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
    pub fn write_bits(
        &mut self,
        value: u64,
        width: u32,
    ) -> Result<(), &'static str> {
        if width > u64::BITS {
            return Err("invalid bit width");
        }

        // Any remaining set bits after shifting indicate that
        // the value cannot be represented using the given width.
        if width < u64::BITS && value >> width != 0 {
            return Err("value exceeds bit width");
        }

        // Check capacity before writing anything so a failed
        // operation does not leave a partially written value.
        self.ensure_capacity(width as usize)?;

        // Visit the requested bits from most significant to least
        // significant.
        //
        // For value = 5 and width = 3:
        //
        // shift 2: (101 >> 2) & 1 = 1
        // shift 1: (101 >> 1) & 1 = 0
        // shift 0: (101 >> 0) & 1 = 1
        for shift in (0..width).rev() {
            self.write_bit((value >> shift) & 1 != 0)?;
        }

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
    pub fn align(&mut self) -> Result<(), &'static str> {
        // The second modulo ensures that an already aligned
        // position requires zero padding rather than eight bits.
        //
        // position = 3: (8 - 3) % 8 = 5
        // position = 8: (8 - 0) % 8 = 0
        let padding = self.padding();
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
    pub fn write_bytes(
        &mut self,
        bytes: &[u8],
    ) -> Result<(), &'static str> {
        // Include alignment padding in the capacity check.
        // Checked arithmetic prevents integer overflow when
        // calculating the required number of bits.
        let required = bytes.len()
            .checked_mul(Self::BITS_PER_BYTE)
            .and_then(|bits| bits.checked_add(self.padding()))
            .ok_or(Self::BUFFER_TOO_SMALL)?;

        self.ensure_capacity(required)?;
        self.align()?;

        // Once aligned, the payload can be copied directly
        // instead of writing each individual bit.
        let start = self.position / Self::BITS_PER_BYTE;
        let end = start + bytes.len();

        self.buffer[start..end].copy_from_slice(bytes);
        self.position += bytes.len() * Self::BITS_PER_BYTE;

        Ok(())
    }

    fn padding(&self) -> usize {
        (Self::BITS_PER_BYTE - self.position % Self::BITS_PER_BYTE) % Self::BITS_PER_BYTE
    }

    /// Checks whether the buffer can accommodate additional bits
    /// without modifying its contents or the current position.
    fn ensure_capacity(&self, bits: usize) -> Result<(), &'static str> {
        let end = self.position
            .checked_add(bits)
            .ok_or(Self::BUFFER_TOO_SMALL)?;

        // Round up because even a single bit requires an entire
        // byte of backing storage.
        if end.div_ceil(Self::BITS_PER_BYTE) > self.buffer.len() {
            return Err(Self::BUFFER_TOO_SMALL);
        }

        Ok(())
    }
}