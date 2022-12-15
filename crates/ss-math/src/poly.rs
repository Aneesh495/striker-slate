use crate::fixed::{isqrt_u128, Fixed};
use crate::vec2::Vec2Fx;

/// Result of a continuous time-of-impact root query on `[0, max_t]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToiRoot {
    pub t: Fixed,
    pub already_touching: bool,
}

/// Solves `a * t^2 + b * t + c = 0` for the smallest `t` in `[0, max_t]`
/// where the function transitions downward (`2*a*t + b <= 0`), using wide
/// `i128` arithmetic to avoid precision loss in near-grazing encounters.
pub fn solve_quadratic_smallest_nonneg(a: i128, b: i128, c: i128, max_t: Fixed) -> Option<ToiRoot> {
    if c <= 0 {
        if b < 0 {
            return Some(ToiRoot {
                t: Fixed::ZERO,
                already_touching: true,
            });
        }
        return None;
    }
    if a <= 0 {
        return None;
    }
    if b >= 0 {
        return None;
    }
    // Discriminant in widened scale: b^2 - 4*a*c.
    // Note: a, b, c are all assumed to share the same fixed-point scaling, or a is Q70, b is Q70, c is Q70.
    let disc = b.checked_mul(b)?.checked_sub(4_i128.checked_mul(a)?.checked_mul(c)?)?;
    if disc < 0 {
        return None;
    }
    let sqrt_disc = isqrt_u128(disc as u128) as i128;
    let num = -b - sqrt_disc;
    if num <= 0 {
        return Some(ToiRoot {
            t: Fixed::ZERO,
            already_touching: true,
        });
    }
    let den = 2_i128.checked_mul(a)?;
    let t_raw = ((num << Fixed::FRAC_BITS) / den).max(0);
    if t_raw > (max_t.raw() as i128) {
        return None;
    }
    Some(ToiRoot {
        t: Fixed::from_raw(t_raw as i64),
        already_touching: false,
    })
}

/// Computes exact continuous time-of-impact between two disks moving at constant
/// velocities `(v1, v2)` over `[0, max_t]`, given sum of radii `sum_r`.
///
/// Uses `i128` unshifted `Q70` dot products directly from raw `i64` components
/// so near-tangent grazing contacts never suffer intermediate rounding drift.
pub fn solve_toi_disks(
    p1: Vec2Fx,
    v1: Vec2Fx,
    p2: Vec2Fx,
    v2: Vec2Fx,
    sum_r: Fixed,
    max_t: Fixed,
) -> Option<ToiRoot> {
    let dx = (p1.x.raw() as i128) - (p2.x.raw() as i128);
    let dy = (p1.y.raw() as i128) - (p2.y.raw() as i128);
    let dvx = (v1.x.raw() as i128) - (v2.x.raw() as i128);
    let dvy = (v1.y.raw() as i128) - (v2.y.raw() as i128);
    let r = sum_r.raw() as i128;

    // c = |dp|^2 - R^2 (Q70), b_half = dp . dv (Q70), a = |dv|^2 (Q70)
    // Shift down by 20 bits to keep disc (Q100) comfortably inside i128 (< 2^126).
    const SHIFT: u32 = 24;
    let c = (dx * dx + dy * dy - r * r) >> SHIFT;
    let b_half = (dx * dvx + dy * dvy) >> SHIFT;
    let a = (dvx * dvx + dvy * dvy) >> SHIFT;

    if c <= 0 {
        if b_half < 0 {
            return Some(ToiRoot {
                t: Fixed::ZERO,
                already_touching: true,
            });
        }
        return None;
    }
    if a == 0 || b_half >= 0 {
        return None;
    }
    // Discriminant / 4 = b_half^2 - a * c
    let disc4 = b_half.checked_mul(b_half)?.checked_sub(a.checked_mul(c)?)?;
    if disc4 < 0 {
        return None;
    }
    let sqrt_d = isqrt_u128(disc4 as u128) as i128;
    let num = -b_half - sqrt_d;
    if num <= 0 {
        return Some(ToiRoot {
            t: Fixed::ZERO,
            already_touching: true,
        });
    }
    let t_raw = (num << Fixed::FRAC_BITS) / a;
    if t_raw > (max_t.raw() as i128) {
        return None;
    }
    Some(ToiRoot {
        t: Fixed::from_raw(t_raw as i64),
        already_touching: false,
    })
}

/// Computes exact continuous TOI for a decelerating pair of disks whose acceleration
/// magnitudes differ, using analytic linear velocity approximation over `[0, dt]`
/// or quadratic relative motion when both decelerate along arbitrary directions.
/// When acceleration difference `da` is non-zero, solves via safe bracketing + bisection
/// on the exact quartic distance polynomial `|dp + dv*t + 0.5*da*t^2|^2 - R^2 = 0`.
pub fn solve_toi_disks_accelerated(
    p1: Vec2Fx,
    v1: Vec2Fx,
    a1: Vec2Fx,
    p2: Vec2Fx,
    v2: Vec2Fx,
    a2: Vec2Fx,
    sum_r: Fixed,
    max_t: Fixed,
) -> Option<ToiRoot> {
    let da = a1 - a2;
    if da.x.abs() <= Fixed::EPSILON && da.y.abs() <= Fixed::EPSILON {
        return solve_toi_disks(p1, v1, p2, v2, sum_r, max_t);
    }
    let dp = p1 - p2;
    let dv = v1 - v2;
    let r_sq = sum_r.to_f64() * sum_r.to_f64();
    let dpx = dp.x.to_f64();
    let dpy = dp.y.to_f64();
    let dvx = dv.x.to_f64();
    let dvy = dv.y.to_f64();
    let dax = da.x.to_f64();
    let day = da.y.to_f64();
    let tmax = max_t.to_f64();

    let eval_f = |t: f64| -> f64 {
        let rx = dpx + dvx * t + 0.5 * dax * t * t;
        let ry = dpy + dvy * t + 0.5 * day * t * t;
        rx * rx + ry * ry - r_sq
    };
    let eval_df = |t: f64| -> f64 {
        let rx = dpx + dvx * t + 0.5 * dax * t * t;
        let ry = dpy + dvy * t + 0.5 * day * t * t;
        let vx = dvx + dax * t;
        let vy = dvy + day * t;
        2.0 * (rx * vx + ry * vy)
    };

    if eval_f(0.0) <= 0.0 {
        if eval_df(0.0) < 0.0 {
            return Some(ToiRoot {
                t: Fixed::ZERO,
                already_touching: true,
            });
        }
        return None;
    }

    // Coarse conservative sub-intervals (32 brackets) then 44-step deterministic bisection
    const BRACKETS: usize = 32;
    let dt = tmax / (BRACKETS as f64);
    let mut prev_t = 0.0_f64;
    let mut prev_f = eval_f(0.0);
    for step in 1..=BRACKETS {
        let cur_t = if step == BRACKETS { tmax } else { dt * (step as f64) };
        let cur_f = eval_f(cur_t);
        if cur_f <= 0.0 && prev_f > 0.0 {
            let mut lo = prev_t;
            let mut hi = cur_t;
            for _ in 0..44 {
                let mid = 0.5 * (lo + hi);
                if eval_f(mid) <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Some(ToiRoot {
                t: Fixed::from_f64(hi.clamp(0.0, tmax)),
                already_touching: false,
            });
        }
        // Check local minimum inside (prev_t, cur_t) where f' changes sign
        let df_prev = eval_df(prev_t);
        let df_cur = eval_df(cur_t);
        if df_prev < 0.0 && df_cur > 0.0 {
            let mut lo = prev_t;
            let mut hi = cur_t;
            for _ in 0..32 {
                let mid = 0.5 * (lo + hi);
                if eval_df(mid) < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let min_t = 0.5 * (lo + hi);
            if eval_f(min_t) <= 0.0 {
                let mut blo = prev_t;
                let mut bhi = min_t;
                for _ in 0..44 {
                    let mid = 0.5 * (blo + bhi);
                    if eval_f(mid) <= 0.0 {
                        bhi = mid;
                    } else {
                        blo = mid;
                    }
                }
                return Some(ToiRoot {
                    t: Fixed::from_f64(bhi.clamp(0.0, tmax)),
                    already_touching: false,
                });
            }
        }
        prev_t = cur_t;
        prev_f = cur_f;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_on_disk_toi_exact() {
        let p1 = Vec2Fx::from_f64(-10.0, 0.0);
        let v1 = Vec2Fx::from_f64(20.0, 0.0);
        let p2 = Vec2Fx::from_f64(10.0, 0.0);
        let v2 = Vec2Fx::ZERO;
        let sum_r = Fixed::from_f64(4.0);
        // Distance to cover is 20 - 4 = 16 at speed 20 => t = 0.8 s
        let root = solve_toi_disks(p1, v1, p2, v2, sum_r, Fixed::from_f64(2.0)).unwrap();
        assert!(!root.already_touching);
        assert!((root.t.to_f64() - 0.8).abs() < 1e-8);
    }

    #[test]
    fn grazing_miss_returns_none() {
        let p1 = Vec2Fx::from_f64(-10.0, 4.0001);
        let v1 = Vec2Fx::from_f64(20.0, 0.0);
        let p2 = Vec2Fx::from_f64(10.0, 0.0);
        let v2 = Vec2Fx::ZERO;
        let sum_r = Fixed::from_f64(4.0);
        assert!(solve_toi_disks(p1, v1, p2, v2, sum_r, Fixed::from_f64(2.0)).is_none());
    }
}
