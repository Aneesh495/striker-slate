use core::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};
use serde::{Deserialize, Serialize};

use crate::fixed::Fixed;

/// Deterministic 2D vector in Q28.35 fixed-point space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Vec2Fx {
    pub x: Fixed,
    pub y: Fixed,
}

impl Vec2Fx {
    pub const ZERO: Self = Self {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    #[inline]
    pub const fn new(x: Fixed, y: Fixed) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn from_f64(x: f64, y: f64) -> Self {
        Self {
            x: Fixed::from_f64(x),
            y: Fixed::from_f64(y),
        }
    }

    #[inline]
    pub fn from_polar(radius: Fixed, angle: Fixed) -> Self {
        let (s, c) = angle.sincos();
        Self {
            x: radius * c,
            y: radius * s,
        }
    }

    #[inline]
    pub fn to_f64_pair(self) -> (f64, f64) {
        (self.x.to_f64(), self.y.to_f64())
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> Fixed {
        Fixed::dot2(self.x, rhs.x, self.y, rhs.y)
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Fixed {
        Fixed::dot2(self.x, rhs.y, -self.y, rhs.x)
    }

    #[inline]
    pub fn norm_sq(self) -> Fixed {
        self.dot(self)
    }

    #[inline]
    pub fn norm(self) -> Fixed {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn dist_sq(self, other: Self) -> Fixed {
        (self - other).norm_sq()
    }

    #[inline]
    pub fn dist(self, other: Self) -> Fixed {
        self.dist_sq(other).sqrt()
    }

    #[inline]
    pub fn perp(self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }

    #[inline]
    pub fn scale(self, k: Fixed) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
        }
    }

    #[inline]
    pub fn normalized(self) -> Option<Self> {
        let n = self.norm();
        if n <= Fixed::EPSILON {
            None
        } else {
            Some(Self {
                x: self.x / n,
                y: self.y / n,
            })
        }
    }

    #[inline]
    pub fn rotate(self, angle: Fixed) -> Self {
        let (s, c) = angle.sincos();
        Self {
            x: Fixed::dot2(self.x, c, -self.y, s),
            y: Fixed::dot2(self.x, s, self.y, c),
        }
    }

    #[inline]
    pub fn angle(self) -> Fixed {
        Fixed::atan2(self.y, self.x)
    }

    #[inline]
    pub fn reflect(self, unit_normal: Self) -> Self {
        let two_vn = Fixed::TWO * self.dot(unit_normal);
        self - unit_normal.scale(two_vn)
    }

    #[inline]
    pub fn lerp(self, other: Self, t: Fixed) -> Self {
        self + (other - self).scale(t)
    }
}

impl Add for Vec2Fx {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

impl AddAssign for Vec2Fx {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Sub for Vec2Fx {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

impl SubAssign for Vec2Fx {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Neg for Vec2Fx {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }
}

impl Mul<Fixed> for Vec2Fx {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Fixed) -> Self {
        self.scale(rhs)
    }
}

/// Axis-aligned bounding box in fixed-point 2D space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aabb2 {
    pub min: Vec2Fx,
    pub max: Vec2Fx,
}

impl Aabb2 {
    #[inline]
    pub fn from_circle(center: Vec2Fx, radius: Fixed) -> Self {
        let r = Vec2Fx::new(radius, radius);
        Self {
            min: center - r,
            max: center + r,
        }
    }

    #[inline]
    pub fn merge(self, other: Self) -> Self {
        Self {
            min: Vec2Fx::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Vec2Fx::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    #[inline]
    pub fn overlaps(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }

    #[inline]
    pub fn contains_point(self, p: Vec2Fx) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

/// Closed line segment in fixed-point 2D space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment2 {
    pub a: Vec2Fx,
    pub b: Vec2Fx,
}

impl Segment2 {
    #[inline]
    pub const fn new(a: Vec2Fx, b: Vec2Fx) -> Self {
        Self { a, b }
    }

    /// Closest point on segment `[a, b]` to `p` and squared distance.
    pub fn closest_point(self, p: Vec2Fx) -> (Vec2Fx, Fixed) {
        let ab = self.b - self.a;
        let len_sq = ab.norm_sq();
        if len_sq <= Fixed::EPSILON {
            return (self.a, p.dist_sq(self.a));
        }
        let t = ((p - self.a).dot(ab) / len_sq).clamp(Fixed::ZERO, Fixed::ONE);
        let q = self.a + ab.scale(t);
        (q, p.dist_sq(q))
    }

    /// Distance from point `p` to segment `[a, b]`.
    pub fn distance_to_point(self, p: Vec2Fx) -> Fixed {
        self.closest_point(p).1.sqrt()
    }
}
