/// Tracks a bit position independently of its backing buffer.
pub(crate) struct Cursor {
    position: usize,
}

impl Cursor {
    pub(crate) const BITS_PER_BYTE: usize = u8::BITS as usize;

    pub(crate) fn new() -> Self {
        Self { position: 0 }
    }

    pub(crate) fn position(&self) -> usize {
        self.position
    }

    pub(crate) fn byte_index(&self) -> usize {
        self.position / Self::BITS_PER_BYTE
    }

    /// Returns the MSB-first shift within the current byte.
    pub(crate) fn bit_offset(&self) -> usize {
        (Self::BITS_PER_BYTE - 1) - self.position % Self::BITS_PER_BYTE
    }

    /// Returns the number of bits available in the current byte.
    pub(crate) fn remaining_in_byte(&self) -> usize {
        self.bit_offset() + 1
    }

    pub(crate) fn byte_len(&self) -> usize {
        self.position.div_ceil(Self::BITS_PER_BYTE)
    }

    pub(crate) fn is_aligned(&self) -> bool {
        self.position.is_multiple_of(Self::BITS_PER_BYTE)
    }

    pub(crate) fn padding(&self) -> usize {
        (Self::BITS_PER_BYTE - self.position % Self::BITS_PER_BYTE) % Self::BITS_PER_BYTE
    }

    /// Returns the bits required for an aligned byte slice, including padding.
    pub(crate) fn aligned_bits(&self, len: usize) -> Option<usize> {
        len.checked_mul(Self::BITS_PER_BYTE)
            .and_then(|bits| bits.checked_add(self.padding()))
    }

    pub(crate) fn fits(&self, bits: usize, capacity: usize) -> bool {
        // Round up because even a single bit requires an entire
        // byte of backing storage.
        self.position
            .checked_add(bits)
            .is_some_and(|end| end.div_ceil(Self::BITS_PER_BYTE) <= capacity)
    }

    /// Advances after the caller has checked capacity.
    pub(crate) fn advance(&mut self, bits: usize) {
        self.position += bits;
    }
}
