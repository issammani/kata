/// Determines how an encoded representation is optimized.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Optimization {
    /// Uses the minimum number of bits required to represent a value.
    #[default]
    Size,
    /// Uses native integer widths to allow more efficient encoding and decoding.
    Speed,
}

impl Optimization {
    /// Returns the bit width required to represent any unsigned
    /// integer between zero and `max`, inclusive.
    ///
    /// For example, a maximum value of 100 requires:
    ///
    /// ```text
    /// Size:  1100100  (7 bits)
    /// Speed: 01100100 (8 bits)
    /// ```
    ///
    /// A maximum of zero requires no bits because there is
    /// only one possible value.
    pub fn width(self, max: u64) -> u32 {
        let bits = required_bits(max);

        match self {
            Self::Size => bits,
            Self::Speed => native_width(bits),
        }
    }
}

/// Returns the minimum number of bits required to represent
/// an unsigned integer.
///
/// Leading zeros do not contribute to the encoded representation.
///
/// ```text
/// Value:         5
/// Binary:        00000000 ... 00000101
/// Leading zeros: └────────────────┘
///                                 └─┘
///                               3 bits
/// ```
///
/// Zero requires no bits.
fn required_bits(max: u64) -> u32 {
    u64::BITS - max.leading_zeros()
}

/// Rounds a bit width up to the smallest native integer width
/// capable of representing it.
///
/// ```text
/// Required bits    Native width
/// 0                0
/// 1..=8            8
/// 9..=16           16
/// 17..=32          32
/// 33..=64          64
/// ```
fn native_width(bits: u32) -> u32 {
    match bits {
        0 => 0,
        bits if bits <= u8::BITS => u8::BITS,
        bits if bits <= u16::BITS => u16::BITS,
        bits if bits <= u32::BITS => u32::BITS,
        _ => u64::BITS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_is_default_optimization() {
        assert_eq!(Optimization::default(), Optimization::Size);
    }

    #[test]
    fn required_bits_for_zero() {
        assert_eq!(required_bits(0), 0);
    }

    #[test]
    fn required_bits_for_single_bit() {
        assert_eq!(required_bits(1), 1);
    }

    #[test]
    fn required_bits_for_small_values() {
        assert_eq!(required_bits(2), 2);
        assert_eq!(required_bits(3), 2);
        assert_eq!(required_bits(4), 3);
        assert_eq!(required_bits(7), 3);
        assert_eq!(required_bits(8), 4);
        assert_eq!(required_bits(100), 7);
    }

    #[test]
    fn required_bits_at_integer_boundaries() {
        assert_eq!(required_bits(u8::MAX as u64), u8::BITS);
        assert_eq!(required_bits(u16::MAX as u64), u16::BITS);
        assert_eq!(required_bits(u32::MAX as u64), u32::BITS);
        assert_eq!(required_bits(u64::MAX), u64::BITS);
    }

    #[test]
    fn required_bits_at_power_of_two_boundaries() {
        for bits in 1..u64::BITS {
            let value = 1u64 << bits;

            assert_eq!(required_bits(value - 1), bits);
            assert_eq!(required_bits(value), bits + 1);
        }
    }

    #[test]
    fn native_width_preserves_zero() {
        assert_eq!(native_width(0), 0);
    }

    #[test]
    fn native_width_rounds_up_to_u8() {
        for bits in 1..=u8::BITS {
            assert_eq!(native_width(bits), u8::BITS);
        }
    }

    #[test]
    fn native_width_rounds_up_to_u16() {
        for bits in (u8::BITS + 1)..=u16::BITS {
            assert_eq!(native_width(bits), u16::BITS);
        }
    }

    #[test]
    fn native_width_rounds_up_to_u32() {
        for bits in (u16::BITS + 1)..=u32::BITS {
            assert_eq!(native_width(bits), u32::BITS);
        }
    }

    #[test]
    fn native_width_rounds_up_to_u64() {
        for bits in (u32::BITS + 1)..=u64::BITS {
            assert_eq!(native_width(bits), u64::BITS);
        }
    }

    #[test]
    fn size_optimization_uses_minimum_width() {
        let optimization = Optimization::Size;

        assert_eq!(optimization.width(0), 0);
        assert_eq!(optimization.width(1), 1);
        assert_eq!(optimization.width(100), 7);
        assert_eq!(optimization.width(1000), 10);
        assert_eq!(optimization.width(65536), 17);
        assert_eq!(optimization.width(u64::MAX), 64);
    }

    #[test]
    fn speed_optimization_uses_native_width() {
        let optimization = Optimization::Speed;

        assert_eq!(optimization.width(0), 0);
        assert_eq!(optimization.width(1), 8);
        assert_eq!(optimization.width(100), 8);
        assert_eq!(optimization.width(1000), 16);
        assert_eq!(optimization.width(65536), 32);
        assert_eq!(optimization.width(u64::MAX), 64);
    }

    #[test]
    fn speed_width_is_never_smaller_than_size_width() {
        for bits in 0..u64::BITS {
            let max = 1u64 << bits;

            assert!(Optimization::Speed.width(max) >= Optimization::Size.width(max));
        }
    }
}
