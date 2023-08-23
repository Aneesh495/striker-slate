use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicBezier2D {
    pub p0: (f64, f64),
    pub p1: (f64, f64),
    pub p2: (f64, f64),
    pub p3: (f64, f64),
}

impl CubicBezier2D {
    #[inline]
    pub fn eval(&self, t: f64) -> (f64, f64) {
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        let a = u2 * u;
        let b = 3.0 * u2 * t;
        let c = 3.0 * u * t2;
        let d = t2 * t;
        (
            a * self.p0.0 + b * self.p1.0 + c * self.p2.0 + d * self.p3.0,
            a * self.p0.1 + b * self.p1.1 + c * self.p2.1 + d * self.p3.1,
        )
    }

    #[inline]
    pub fn derivative(&self, t: f64) -> (f64, f64) {
        let u = 1.0 - t;
        let a = 3.0 * u * u;
        let b = 6.0 * u * t;
        let c = 3.0 * t * t;
        (
            a * (self.p1.0 - self.p0.0) + b * (self.p2.0 - self.p1.0) + c * (self.p3.0 - self.p2.0),
            a * (self.p1.1 - self.p0.1) + b * (self.p2.1 - self.p1.1) + c * (self.p3.1 - self.p2.1),
        )
    }

    /// Computes total chord-approximated arc length across `steps` uniform parameter segments.
    pub fn arc_length(&self, steps: usize) -> f64 {
        let n = steps.max(4);
        let mut total = 0.0_f64;
        let mut prev = self.p0;
        for i in 1..=n {
            let cur = self.eval(i as f64 / n as f64);
            total += (cur.0 - prev.0).hypot(cur.1 - prev.1);
            prev = cur;
        }
        total
    }

    /// Uniformly samples `count` arc-length-parameterized points along the curve.
    pub fn resample_uniform_arc(&self, count: usize) -> Vec<(f64, f64)> {
        if count <= 1 {
            return vec![self.p0];
        }
        let fine = (count * 8).max(64);
        let mut cum = Vec::with_capacity(fine + 1);
        let mut pts = Vec::with_capacity(fine + 1);
        cum.push(0.0_f64);
        pts.push(self.p0);
        for i in 1..=fine {
            let cur = self.eval(i as f64 / fine as f64);
            let prev = *pts.last().unwrap();
            let d = (cur.0 - prev.0).hypot(cur.1 - prev.1);
            cum.push(cum.last().unwrap() + d);
            pts.push(cur);
        }
        let total = *cum.last().unwrap();
        let mut out = Vec::with_capacity(count);
        for k in 0..count {
            let target_s = (k as f64 / (count - 1) as f64) * total;
            let pos = cum.partition_point(|&v| v < target_s).min(fine);
            out.push(pts[pos]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_bezier_arc_length_and_resampling_match_straight_line() {
        let seg = CubicBezier2D {
            p0: (0.0, 0.0),
            p1: (10.0, 0.0),
            p2: (20.0, 0.0),
            p3: (30.0, 0.0),
        };
        assert!((seg.arc_length(32) - 30.0).abs() < 1e-6);
        let samples = seg.resample_uniform_arc(7);
        assert_eq!(samples.len(), 7);
        assert!((samples[3].0 - 15.0).abs() < 0.25);
    }
}
