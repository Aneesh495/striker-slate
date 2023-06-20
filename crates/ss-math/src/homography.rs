use serde::{Deserialize, Serialize};

use crate::error::MathError;
use crate::lin_alg::{solve_linear_system, DenseMat};

/// 3x3 projective homography mapping overhead camera pixels `(u, v)` to
/// physical Carrom board coordinates `(x_cm, y_cm)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Homography3x3 {
    pub h: [f64; 9],
}

/// Brown-Conrady radial + tangential camera distortion parameters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LensDistortion {
    pub cx: f64,
    pub cy: f64,
    pub fx: f64,
    pub fy: f64,
    pub k1: f64,
    pub k2: f64,
    pub p1: f64,
    pub p2: f64,
}

impl LensDistortion {
    /// Applies iterative Brown-Conrady undistortion to a raw pixel `(u, v)`.
    pub fn undistort_pixel(&self, u: f64, v: f64) -> (f64, f64) {
        let xd = (u - self.cx) / self.fx.max(1e-6);
        let yd = (v - self.cy) / self.fy.max(1e-6);
        let mut x = xd;
        let mut y = yd;
        for _ in 0..6 {
            let r2 = x * x + y * y;
            let r4 = r2 * r2;
            let radial = 1.0 + self.k1 * r2 + self.k2 * r4;
            let dx = 2.0 * self.p1 * x * y + self.p2 * (r2 + 2.0 * x * x);
            let dy = self.p1 * (r2 + 2.0 * y * y) + 2.0 * self.p2 * x * y;
            x = (xd - dx) / radial.max(1e-6);
            y = (yd - dy) / radial.max(1e-6);
        }
        (x * self.fx + self.cx, y * self.fy + self.cy)
    }
}

impl Homography3x3 {
    pub fn apply(&self, u: f64, v: f64) -> Result<(f64, f64), MathError> {
        let w = self.h[6] * u + self.h[7] * v + self.h[8];
        if w.abs() < 1e-12 {
            return Err(MathError::DegenerateGeometry {
                reason: "homography denominator near zero".to_string(),
            });
        }
        let x = (self.h[0] * u + self.h[1] * v + self.h[2]) / w;
        let y = (self.h[3] * u + self.h[4] * v + self.h[5]) / w;
        Ok((x, y))
    }
}

/// Estimates a planar 3x3 homography via normalized Direct Linear Transform (DLT)
/// from at least 4 point correspondences `((u_px, v_px), (x_cm, y_cm))`.
pub fn estimate_homography_dlt(
    correspondences: &[((f64, f64), (f64, f64))],
) -> Result<(Homography3x3, f64), MathError> {
    if correspondences.len() < 4 {
        return Err(MathError::InvalidParameter {
            reason: "homography DLT requires >= 4 point pairs".to_string(),
        });
    }
    let m = correspondences.len();
    let mut a = DenseMat::zeros(8, 8);
    let mut b = vec![0.0_f64; 8];

    // Normal equations `(J^T J) h = J^T rhs` with h_22 = 1 normalization
    let mut jt_j = DenseMat::zeros(8, 8);
    let mut jt_b = vec![0.0_f64; 8];

    for &((u, v), (x, y)) in correspondences {
        let row1 = [u, v, 1.0, 0.0, 0.0, 0.0, -u * x, -v * x];
        let rhs1 = x;
        let row2 = [0.0, 0.0, 0.0, u, v, 1.0, -u * y, -v * y];
        let rhs2 = y;

        for (row, rhs) in [(row1, rhs1), (row2, rhs2)] {
            for r in 0..8 {
                jt_b[r] += row[r] * rhs;
                for c in 0..8 {
                    let cur = jt_j.get(r, c);
                    jt_j.set(r, c, cur + row[r] * row[c]);
                }
            }
        }
    }

    for r in 0..8 {
        b[r] = jt_b[r];
        for c in 0..8 {
            a.set(r, c, jt_j.get(r, c));
        }
        a.set(r, r, a.get(r, r) + 1e-10);
    }

    let sol = solve_linear_system(&a, &b)?;
    let hom = Homography3x3 {
        h: [
            sol[0], sol[1], sol[2], sol[3], sol[4], sol[5], sol[6], sol[7], 1.0,
        ],
    };

    let mut sq_err = 0.0_f64;
    for &((u, v), (x, y)) in correspondences {
        let (px, py) = hom.apply(u, v)?;
        sq_err += (px - x) * (px - x) + (py - y) * (py - y);
    }
    let rmse = (sq_err / (m as f64)).sqrt();
    Ok((hom, rmse))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dlt_recovers_scaled_rotated_planar_homography() {
        let pairs = [
            ((100.0, 100.0), (-34.4, 34.4)),
            ((900.0, 100.0), (34.4, 34.4)),
            ((900.0, 900.0), (34.4, -34.4)),
            ((100.0, 900.0), (-34.4, -34.4)),
            ((500.0, 500.0), (0.0, 0.0)),
        ];
        let (h, rmse) = estimate_homography_dlt(&pairs).unwrap();
        assert!(rmse < 1e-8, "rmse={rmse}");
        let (x, y) = h.apply(500.0, 100.0).unwrap();
        assert!((x - 0.0).abs() < 1e-7 && (y - 34.4).abs() < 1e-7);
    }
}
