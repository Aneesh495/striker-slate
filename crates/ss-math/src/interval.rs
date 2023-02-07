use core::ops::{Add, Mul, Sub};
use serde::{Deserialize, Serialize};

use crate::fixed::Fixed;

/// Closed deterministic interval `[lo, hi]` in Q28.35 fixed-point units
/// for certified grazing-boundary inclusion and uncertainty propagation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntervalFx {
    pub lo: Fixed,
    pub hi: Fixed,
}

impl IntervalFx {
    #[inline]
    pub fn new(a: Fixed, b: Fixed) -> Self {
        if a <= b {
            Self { lo: a, hi: b }
        } else {
            Self { lo: b, hi: a }
        }
    }

    #[inline]
    pub fn point(v: Fixed) -> Self {
        Self { lo: v, hi: v }
    }

    #[inline]
    pub fn from_center_radius(center: Fixed, radius: Fixed) -> Self {
        let r = radius.abs();
        Self {
            lo: center - r,
            hi: center + r,
        }
    }

    #[inline]
    pub fn width(self) -> Fixed {
        self.hi - self.lo
    }

    #[inline]
    pub fn midpoint(self) -> Fixed {
        (self.lo + self.hi) * Fixed::HALF
    }

    #[inline]
    pub fn contains(self, x: Fixed) -> bool {
        x >= self.lo && x <= self.hi
    }

    #[inline]
    pub fn overlaps(self, other: Self) -> bool {
        self.lo <= other.hi && self.hi >= other.lo
    }

    pub fn sq(self) -> Self {
        if self.lo >= Fixed::ZERO {
            Self::new(self.lo.sq(), self.hi.sq())
        } else if self.hi <= Fixed::ZERO {
            Self::new(self.hi.sq(), self.lo.sq())
        } else {
            let m = self.lo.abs().max(self.hi.abs());
            Self::new(Fixed::ZERO, m.sq())
        }
    }

    pub fn abs(self) -> Self {
        if self.lo >= Fixed::ZERO {
            self
        } else if self.hi <= Fixed::ZERO {
            Self::new(-self.hi, -self.lo)
        } else {
            Self::new(Fixed::ZERO, self.lo.abs().max(self.hi.abs()))
        }
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let lo = self.lo.max(other.lo);
        let hi = self.hi.min(other.hi);
        if lo <= hi {
            Some(Self { lo, hi })
        } else {
            None
        }
    }

    pub fn hull(self, other: Self) -> Self {
        Self {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
        }
    }
}

impl Add for IntervalFx {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            lo: self.lo + rhs.lo,
            hi: self.hi + rhs.hi,
        }
    }
}

impl Sub for IntervalFx {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            lo: self.lo - rhs.hi,
            hi: self.hi - rhs.lo,
        }
    }
}

impl Mul for IntervalFx {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        let p1 = self.lo * rhs.lo;
        let p2 = self.lo * rhs.hi;
        let p3 = self.hi * rhs.lo;
        let p4 = self.hi * rhs.hi;
        Self {
            lo: p1.min(p2).min(p3).min(p4),
            hi: p1.max(p2).max(p3).max(p4),
        }
    }
}

/// Evaluates whether a disk-pair distance under positional uncertainty intervals
/// is guaranteed clear, guaranteed colliding, or ambiguous (grazing boundary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrazingInclusion {
    GuaranteedSeparate,
    GuaranteedContact,
    AmbiguousGrazing,
}

pub fn classify_interval_disk_separation(
    dx: IntervalFx,
    dy: IntervalFx,
    sum_r: Fixed,
) -> GrazingInclusion {
    let dist_sq = dx.sq() + dy.sq();
    let r_sq = sum_r.sq();
    if dist_sq.lo > r_sq {
        GrazingInclusion::GuaranteedSeparate
    } else if dist_sq.hi <= r_sq {
        GrazingInclusion::GuaranteedContact
    } else {
        GrazingInclusion::AmbiguousGrazing
    }
}
