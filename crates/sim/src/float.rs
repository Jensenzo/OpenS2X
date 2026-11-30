//! Single-precision values kept as bits (ECO-TIME-5.1).
//!
//! The game state holds some values as `f32`, stored as their bits in `u32`
//! fields: a walker's progress and rate, the game clock, levelling, the
//! production statistics, the military and distribution settings. That is
//! deterministic on every target as long as those values are touched only by
//! `+ - * /`, comparisons, `trunc`/`floor`/`ceil`/`round`, `min`/`max`/
//! `clamp` and casts: IEEE 754 gives the same bits for these everywhere. No
//! `sin`, `sqrt`, `powf` or `exp` (their results differ between libraries).
//!
//! The one thing IEEE 754 leaves open is the bits of a NaN: a `0.0 / 0.0` has
//! another sign or payload on another CPU. A rule value a project sets to 0
//! (a speed, a duration) can make one. So every store goes through
//! [`Bits::bits`], which gives every NaN the same bits; `f32::to_bits` is
//! refused in this crate (`clippy.toml`).

/// The bits every NaN is stored as: the quiet NaN of positive sign and no
/// payload.
pub const CANONICAL_NAN: u32 = 0x7fc0_0000;

/// The bits of a game-state float, every NaN as [`CANONICAL_NAN`].
pub trait Bits {
    /// The value's bits for the game state.
    fn bits(self) -> u32;
}

impl Bits for f32 {
    #[inline]
    #[allow(clippy::disallowed_methods)]
    fn bits(self) -> u32 {
        if self.is_nan() {
            CANONICAL_NAN
        } else {
            self.to_bits()
        }
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    // spec: ECO-TIME-5.1 (float32 values kept as bits; our own rule: every NaN
    // the same bits, so a NaN cannot make the state hash differ between CPUs)
    #[test]
    fn every_nan_is_stored_with_the_same_bits() {
        let zero = std::hint::black_box(0.0f32);
        let nans = [
            zero / zero,
            -(zero / zero),
            f32::NAN,
            -f32::NAN,
            f32::from_bits(0x7f80_0001), // signalling, payload 1
            f32::from_bits(0xffc0_1234), // negative, payload
            f32::INFINITY - f32::INFINITY,
            f32::INFINITY * zero,
        ];
        for n in nans {
            assert!(n.is_nan());
            assert_eq!(n.bits(), CANONICAL_NAN, "{:#x}", f32::to_bits(n));
        }
    }

    // spec: ECO-TIME-5.1 (every other value keeps its exact bits)
    #[test]
    fn every_other_value_keeps_its_bits() {
        for v in [
            0.0f32,
            -0.0,
            1.0,
            0.1,
            -1.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MIN_POSITIVE,
            f32::from_bits(1),
            f32::MAX,
        ] {
            let raw = v.to_bits();
            assert_eq!(v.bits(), raw);
        }
    }
}
