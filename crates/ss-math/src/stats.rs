use serde::{Deserialize, Serialize};

/// Welford online summary statistics accumulator.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunningStats {
    pub count: u64,
    pub mean: f64,
    m2: f64,
    pub min: f64,
    pub max: f64,
}

impl RunningStats {
    pub fn new() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }

    pub fn push(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        self.count += 1;
        if value < self.min {
            self.min = value;
        }
        if value > self.max {
            self.max = value;
        }
        let delta = value - self.mean;
        self.mean += delta / (self.count as f64);
        let delta2 = value - self.mean;
        self.m2 += delta * delta2;
    }

    pub fn variance(&self) -> f64 {
        if self.count < 2 {
            0.0
        } else {
            self.m2 / ((self.count - 1) as f64)
        }
    }

    pub fn std_dev(&self) -> f64 {
        self.variance().sqrt()
    }

    pub fn std_err(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.std_dev() / (self.count as f64).sqrt()
        }
    }
}

/// Wilson score 95% confidence interval for binomial proportions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WilsonBounds {
    pub successes: u64,
    pub total: u64,
    pub rate: f64,
    pub lower_95: f64,
    pub upper_95: f64,
}

pub fn wilson_interval(successes: u64, total: u64) -> WilsonBounds {
    if total == 0 {
        return WilsonBounds {
            successes: 0,
            total: 0,
            rate: 0.0,
            lower_95: 0.0,
            upper_95: 0.0,
        };
    }
    let n = total as f64;
    let p = (successes as f64) / n;
    let z = 1.959963984540054_f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let margin = (z / denom) * ((p * (1.0 - p) / n) + z2 / (4.0 * n * n)).sqrt();
    WilsonBounds {
        successes,
        total,
        rate: p,
        lower_95: (center - margin).clamp(0.0, 1.0),
        upper_95: (center + margin).clamp(0.0, 1.0),
    }
}

pub fn mean_std(values: &[f64]) -> (f64, f64) {
    let mut rs = RunningStats::new();
    for &v in values {
        rs.push(v);
    }
    (rs.mean, rs.std_dev())
}

pub fn quantile(sorted_or_unsorted: &[f64], q: f64) -> f64 {
    if sorted_or_unsorted.is_empty() {
        return 0.0;
    }
    let mut copy: Vec<f64> = sorted_or_unsorted.iter().copied().filter(|x| x.is_finite()).collect();
    if copy.is_empty() {
        return 0.0;
    }
    copy.sort_by(|a, b| a.total_cmp(b));
    let q_clamped = q.clamp(0.0, 1.0);
    let pos = q_clamped * ((copy.len() - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    copy[lo] * (1.0 - frac) + copy[hi] * frac
}
