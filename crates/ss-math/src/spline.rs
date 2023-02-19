use serde::{Deserialize, Serialize};
use ss_math_types::Vec2Fx;

mod ss_math_types {
    pub use crate::fixed::Fixed;
    pub use crate::vec2::Vec2Fx;
}

/// Timestamped 2D trajectory sample used for arc fitting and smooth frame interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrajectorySample {
    pub t_s: f64,
    pub x_cm: f64,
    pub y_cm: f64,
}

/// Piecewise cubic Hermite trajectory interpolator preserving C^1 tangent continuity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HermiteTrajectory {
    pub samples: Vec<TrajectorySample>,
    pub tangents: Vec<(f64, f64)>,
}

impl HermiteTrajectory {
    pub fn from_samples(samples: Vec<TrajectorySample>) -> Self {
        let n = samples.len();
        let mut tangents = vec![(0.0, 0.0); n];
        if n >= 2 {
            for i in 0..n {
                let (i0, i1) = if i == 0 {
                    (0, 1)
                } else if i == n - 1 {
                    (n - 2, n - 1)
                } else {
                    (i - 1, i + 1)
                };
                let dt = (samples[i1].t_s - samples[i0].t_s).max(1e-6);
                tangents[i] = (
                    (samples[i1].x_cm - samples[i0].x_cm) / dt,
                    (samples[i1].y_cm - samples[i0].y_cm) / dt,
                );
            }
        }
        Self { samples, tangents }
    }

    pub fn eval_at(&self, t_s: f64) -> Option<Vec2Fx> {
        let n = self.samples.len();
        if n == 0 {
            return None;
        }
        if n == 1 || t_s <= self.samples[0].t_s {
            return Some(Vec2Fx::from_f64(self.samples[0].x_cm, self.samples[0].y_cm));
        }
        if t_s >= self.samples[n - 1].t_s {
            return Some(Vec2Fx::from_f64(
                self.samples[n - 1].x_cm,
                self.samples[n - 1].y_cm,
            ));
        }
        let seg = self
            .samples
            .windows(2)
            .position(|w| t_s >= w[0].t_s && t_s <= w[1].t_s)
            .unwrap_or(n - 2);
        let p0 = &self.samples[seg];
        let p1 = &self.samples[seg + 1];
        let dt = (p1.t_s - p0.t_s).max(1e-9);
        let u = ((t_s - p0.t_s) / dt).clamp(0.0, 1.0);
        let u2 = u * u;
        let u3 = u2 * u;

        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;

        let m0 = self.tangents[seg];
        let m1 = self.tangents[seg + 1];
        let x = h00 * p0.x_cm + h10 * dt * m0.0 + h01 * p1.x_cm + h11 * dt * m1.0;
        let y = h00 * p0.y_cm + h10 * dt * m0.1 + h01 * p1.y_cm + h11 * dt * m1.1;
        Some(Vec2Fx::from_f64(x, y))
    }

    pub fn total_arc_length_cm(&self) -> f64 {
        let mut len = 0.0;
        for w in self.samples.windows(2) {
            len += (w[1].x_cm - w[0].x_cm).hypot(w[1].y_cm - w[0].y_cm);
        }
        len
    }
}
