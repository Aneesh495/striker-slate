use core::fmt;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::MathError;

/// Q28.35 deterministic signed fixed-point scalar.
///
/// Represents values in `[-2^28, 2^28)` with resolution `2^-35 ~= 2.91e-11`.
/// All arithmetic uses `i128` intermediates with deterministic rounding so
/// results are bit-identical across x86_64, arm64, and WASM targets.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct Fixed(pub i64);

impl Fixed {
    pub const FRAC_BITS: u32 = 35;
    pub const ONE_RAW: i64 = 1_i64 << Self::FRAC_BITS;
    pub const HALF_RAW: i64 = 1_i64 << (Self::FRAC_BITS - 1);
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(Self::ONE_RAW);
    pub const NEG_ONE: Self = Self(-Self::ONE_RAW);
    pub const TWO: Self = Self(Self::ONE_RAW * 2);
    pub const HALF: Self = Self(Self::HALF_RAW);
    pub const MIN: Self = Self(i64::MIN + 1);
    pub const MAX: Self = Self(i64::MAX);

    /// Fixed-point pi (`3.14159265358979323846... * 2^35`).
    pub const PI: Self = Self(107_944_301_636);
    /// Fixed-point 2*pi.
    pub const TAU: Self = Self(215_888_603_272);
    /// Fixed-point pi/2.
    pub const FRAC_PI_2: Self = Self(53_972_150_818);
    /// Fixed-point pi/4.
    pub const FRAC_PI_4: Self = Self(26_986_075_409);
    /// Small epsilon `1e-7` in fixed-point units (~3436 raw units).
    pub const EPSILON: Self = Self(3_436);

    #[inline]
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    #[inline]
    pub const fn raw(self) -> i64 {
        self.0
    }

    #[inline]
    pub const fn from_int(v: i32) -> Self {
        Self((v as i64) << Self::FRAC_BITS)
    }

    /// Creates a fixed-point scalar from a numerator/denominator integer ratio.
    pub fn from_ratio(num: i64, den: i64) -> Result<Self, MathError> {
        if den == 0 {
            return Err(MathError::DivisionByZero);
        }
        let wide = ((num as i128) << Self::FRAC_BITS) / (den as i128);
        Self::clamp_i128(wide, "from_ratio")
    }

    /// Converts a finite `f64` into deterministic `Fixed`.
    pub fn from_f64_checked(v: f64, field: &'static str) -> Result<Self, MathError> {
        if !v.is_finite() {
            return Err(MathError::NonFiniteInput { field });
        }
        let scaled = v * (Self::ONE_RAW as f64);
        if scaled >= (i64::MAX as f64) || scaled <= (i64::MIN as f64) {
            return Err(MathError::Overflow { op: field });
        }
        Ok(Self(scaled.round() as i64))
    }

    /// Lossy conversion for constants/literals where finite bounds are guaranteed.
    #[inline]
    pub fn from_f64(v: f64) -> Self {
        debug_assert!(v.is_finite());
        let scaled = (v * (Self::ONE_RAW as f64)).round();
        if scaled >= (i64::MAX as f64) {
            Self::MAX
        } else if scaled <= (i64::MIN as f64) {
            Self::MIN
        } else {
            Self(scaled as i64)
        }
    }

    #[inline]
    pub fn to_f64(self) -> f64 {
        (self.0 as f64) / (Self::ONE_RAW as f64)
    }

    #[inline]
    pub const fn abs(self) -> Self {
        if self.0 == i64::MIN {
            Self::MAX
        } else {
            Self(self.0.abs())
        }
    }

    #[inline]
    pub const fn signum(self) -> i64 {
        self.0.signum()
    }

    #[inline]
    pub const fn min(self, other: Self) -> Self {
        if self.0 <= other.0 { self } else { other }
    }

    #[inline]
    pub const fn max(self, other: Self) -> Self {
        if self.0 >= other.0 { self } else { other }
    }

    #[inline]
    pub const fn clamp(self, lo: Self, hi: Self) -> Self {
        if self.0 < lo.0 {
            lo
        } else if self.0 > hi.0 {
            hi
        } else {
            self
        }
    }

    #[inline]
    pub fn checked_mul(self, rhs: Self) -> Result<Self, MathError> {
        let prod = (self.0 as i128) * (rhs.0 as i128);
        let rounded = if prod >= 0 {
            (prod + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS
        } else {
            -(((-prod) + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS)
        };
        Self::clamp_i128(rounded, "mul")
    }

    #[inline]
    pub fn checked_div(self, rhs: Self) -> Result<Self, MathError> {
        if rhs.0 == 0 {
            return Err(MathError::DivisionByZero);
        }
        let num = (self.0 as i128) << Self::FRAC_BITS;
        let den = rhs.0 as i128;
        let q = num / den;
        Self::clamp_i128(q, "div")
    }

    #[inline]
    pub fn saturating_mul(self, rhs: Self) -> Self {
        let prod = (self.0 as i128) * (rhs.0 as i128);
        let rounded = if prod >= 0 {
            (prod + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS
        } else {
            -(((-prod) + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS)
        };
        if rounded > (i64::MAX as i128) {
            Self::MAX
        } else if rounded < (i64::MIN as i128) {
            Self::MIN
        } else {
            Self(rounded as i64)
        }
    }

    #[inline]
    pub fn sq(self) -> Self {
        self.saturating_mul(self)
    }

    /// Deterministic integer square root over widened `u128` fixed-point value.
    pub fn sqrt(self) -> Self {
        if self.0 <= 0 {
            return Self::ZERO;
        }
        let shifted = (self.0 as u128) << Self::FRAC_BITS;
        let root = isqrt_u128(shifted);
        Self(root.min(i64::MAX as u128) as i64)
    }

    /// Computes `(a*b + c*d)` with a single wide intermediate rounding step.
    #[inline]
    pub fn dot2(a: Self, b: Self, c: Self, d: Self) -> Self {
        let sum = (a.0 as i128) * (b.0 as i128) + (c.0 as i128) * (d.0 as i128);
        let rounded = if sum >= 0 {
            (sum + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS
        } else {
            -(((-sum) + (Self::HALF_RAW as i128)) >> Self::FRAC_BITS)
        };
        Self(rounded.clamp(i64::MIN as i128 + 1, i64::MAX as i128) as i64)
    }

    /// Wraps an angle in radians into `(-PI, PI]`.
    pub fn wrap_angle(mut angle: Self) -> Self {
        let tau = Self::TAU.0;
        let pi = Self::PI.0;
        let mut raw = angle.0 % tau;
        if raw > pi {
            raw -= tau;
        } else if raw <= -pi {
            raw += tau;
        }
        angle.0 = raw;
        angle
    }

    /// Deterministic CORDIC `(sin, cos)` using 40 fixed-point micro-rotations.
    pub fn sincos(self) -> (Self, Self) {
        let a = Self::wrap_angle(self);
        let (mut theta, negate_x, negate_y) = if a > Self::FRAC_PI_2 {
            (Self::PI - a, true, false)
        } else if a < -Self::FRAC_PI_2 {
            (-Self::PI - a, true, false)
        } else {
            (a, false, false)
        };

        // Q2.60 internal angle & vector precision for CORDIC convergence
        const SHIFT: u32 = 60 - 35; // 25
        let mut x: i128 = 0x09B7_4EDA_8435_E8A4_i128; // K_40 * 2^60 (~0.6072529350088814)
        let mut y: i128 = 0;
        let mut z: i128 = (theta.0 as i128) << SHIFT;

        for (i, &atan_i) in CORDIC_ATAN_Q60.iter().enumerate() {
            if z >= 0 {
                let nx = x - (y >> i);
                let ny = y + (x >> i);
                x = nx;
                y = ny;
                z -= atan_i;
            } else {
                let nx = x + (y >> i);
                let ny = y - (x >> i);
                x = nx;
                y = ny;
                z += atan_i;
            }
        }
        let mut cos_raw = ((x + (1_i128 << (SHIFT - 1))) >> SHIFT) as i64;
        let mut sin_raw = ((y + (1_i128 << (SHIFT - 1))) >> SHIFT) as i64;
        if negate_x {
            cos_raw = -cos_raw;
        }
        if negate_y {
            sin_raw = -sin_raw;
        }
        let _ = &mut theta;
        (Self(sin_raw), Self(cos_raw))
    }

    #[inline]
    pub fn sin(self) -> Self {
        self.sincos().0
    }

    #[inline]
    pub fn cos(self) -> Self {
        self.sincos().1
    }

    /// Deterministic CORDIC `atan2(y, x)` in `(-PI, PI]`.
    pub fn atan2(y: Self, x: Self) -> Self {
        if x.0 == 0 && y.0 == 0 {
            return Self::ZERO;
        }
        const SHIFT: u32 = 25;
        let mut vx = (x.0 as i128).abs();
        let mut vy = (y.0 as i128).abs();
        // Scale down if very large to avoid overflow in Q60, keeping ratio identical
        while (vx | vy) > (1_i128 << 36) {
            vx >>= 1;
            vy >>= 1;
        }
        while (vx | vy) > 0 && (vx | vy) < (1_i128 << 30) {
            vx <<= 1;
            vy <<= 1;
        }
        let mut px = vx << 20;
        let mut py = vy << 20;
        let mut angle_q60: i128 = 0;

        for (i, &atan_i) in CORDIC_ATAN_Q60.iter().enumerate() {
            if py > 0 {
                let nx = px + (py >> i);
                let ny = py - (px >> i);
                px = nx;
                py = ny;
                angle_q60 += atan_i;
            } else {
                let nx = px - (py >> i);
                let ny = py + (px >> i);
                px = nx;
                py = ny;
                angle_q60 -= atan_i;
            }
        }
        let base = Self(((angle_q60 + (1_i128 << (SHIFT - 1))) >> SHIFT) as i64);
        match (x.0 >= 0, y.0 >= 0) {
            (true, true) => base,
            (false, true) => Self::PI - base,
            (false, false) => base - Self::PI,
            (true, false) => -base,
        }
    }

    #[inline]
    fn clamp_i128(v: i128, op: &'static str) -> Result<Self, MathError> {
        if v > (i64::MAX as i128) || v < (i64::MIN as i128 + 1) {
            Err(MathError::Overflow { op })
        } else {
            Ok(Self(v as i64))
        }
    }
}

/// Exact integer square root for `u128`.
#[inline]
pub fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1_u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Precomputed `round(atan(2^-i) * 2^60)` for `i = 0..40`.
const CORDIC_ATAN_Q60: [i128; 40] = [
    905_502_432_259_640_355,
    534_549_298_976_576_474,
    282_441_168_888_798_124,
    143_371_547_418_228_444,
    71_963_988_336_308_046,
    36_017_075_762_092_179,
    18_012_932_708_689_205,
    9_007_016_009_513_623,
    4_503_576_721_087_964,
    2_251_796_950_380_271,
    1_125_899_548_928_887,
    562_949_908_682_076,
    281_474_971_118_251,
    140_737_487_656_277,
    70_368_744_090_283,
    35_184_372_077_909,
    17_592_186_043_051,
    8_796_093_022_037,
    4_398_046_511_083,
    2_199_023_255_549,
    1_099_511_627_776,
    549_755_813_888,
    274_877_906_944,
    137_438_953_472,
    68_719_476_736,
    34_359_738_368,
    17_179_869_184,
    8_589_934_592,
    4_294_967_296,
    2_147_483_648,
    1_073_741_824,
    536_870_912,
    268_435_456,
    134_217_728,
    67_108_864,
    33_554_432,
    16_777_216,
    8_388_608,
    4_194_304,
    2_097_152,
];

impl Add for Fixed {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Fixed {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_add(rhs.0);
    }
}

impl Sub for Fixed {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Fixed {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_sub(rhs.0);
    }
}

impl Neg for Fixed {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        if self.0 == i64::MIN {
            Self::MAX
        } else {
            Self(-self.0)
        }
    }
}

impl Mul for Fixed {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        self.saturating_mul(rhs)
    }
}

impl Div for Fixed {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Self) -> Self {
        if rhs.0 == 0 {
            if self.0 >= 0 { Self::MAX } else { Self::MIN }
        } else {
            let wide = ((self.0 as i128) << Self::FRAC_BITS) / (rhs.0 as i128);
            Self(wide.clamp(i64::MIN as i128 + 1, i64::MAX as i128) as i64)
        }
    }
}

impl fmt::Debug for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fixed({:.8}, raw={})", self.to_f64(), self.0)
    }
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.6}", self.to_f64())
    }
}

impl Serialize for Fixed {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Fixed {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = i64::deserialize(deserializer)?;
        Ok(Self(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_arithmetic_and_sqrt() {
        let a = Fixed::from_f64(3.5);
        let b = Fixed::from_f64(2.25);
        assert!(((a * b).to_f64() - 7.875).abs() < 1e-9);
        assert!(((a / b).to_f64() - (3.5 / 2.25)).abs() < 1e-9);
        let s = Fixed::from_int(2).sqrt();
        assert!((s.to_f64() - std::f64::consts::SQRT_2).abs() < 1e-9);
    }

    #[test]
    fn cordic_trig_matches_libm_closely() {
        for deg in (-180..=180).step_by(15) {
            let rad = (deg as f64).to_radians();
            let fx = Fixed::from_f64(rad);
            let (s, c) = fx.sincos();
            assert!((s.to_f64() - rad.sin()).abs() < 2e-8, "deg={deg} s={} sin={}", s.to_f64(), rad.sin());
            assert!((c.to_f64() - rad.cos()).abs() < 2e-8, "deg={deg} c={} cos={}", c.to_f64(), rad.cos());
            let recovered = Fixed::atan2(s, c);
            let diff = Fixed::wrap_angle(recovered - fx).to_f64().abs();
            assert!(diff < 2e-7, "atan2 diff at deg={deg}: {diff}");
        }
    }
}
