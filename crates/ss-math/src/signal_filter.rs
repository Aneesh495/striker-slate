use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KinematicsSample {
    pub time_s: f64,
    pub x_cm: f64,
    pub y_cm: f64,
    pub vx_cm_s: f64,
    pub vy_cm_s: f64,
    pub accel_cm_s2: f64,
}

/// Applies 5-point Savitzky-Golay cubic smoothing and analytic first/second derivative
/// estimation to uniform-rate 2D centroid captures `(time_s, x_cm, y_cm)`.
pub fn smooth_savitzky_golay_5pt(samples: &[(f64, f64, f64)]) -> Vec<KinematicsSample> {
    let n = samples.len();
    if n == 0 {
        return Vec::new();
    }
    if n < 5 {
        return samples
            .iter()
            .enumerate()
            .map(|(i, &(t, x, y))| {
                let (vx, vy) = if i + 1 < n {
                    let dt = (samples[i + 1].0 - t).max(1e-6);
                    ((samples[i + 1].1 - x) / dt, (samples[i + 1].2 - y) / dt)
                } else if i > 0 {
                    let dt = (t - samples[i - 1].0).max(1e-6);
                    ((x - samples[i - 1].1) / dt, (y - samples[i - 1].2) / dt)
                } else {
                    (0.0, 0.0)
                };
                KinematicsSample {
                    time_s: t,
                    x_cm: x,
                    y_cm: y,
                    vx_cm_s: vx,
                    vy_cm_s: vy,
                    accel_cm_s2: 0.0,
                }
            })
            .collect();
    }

    let dt = ((samples[n - 1].0 - samples[0].0) / ((n - 1) as f64)).max(1e-6);
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        if i < 2 || i + 2 >= n {
            let (vx, vy) = if i == 0 {
                (
                    (samples[1].1 - samples[0].1) / dt,
                    (samples[1].2 - samples[0].2) / dt,
                )
            } else {
                (
                    (samples[i].1 - samples[i - 1].1) / dt,
                    (samples[i].2 - samples[i - 1].2) / dt,
                )
            };
            out.push(KinematicsSample {
                time_s: samples[i].0,
                x_cm: samples[i].1,
                y_cm: samples[i].2,
                vx_cm_s: vx,
                vy_cm_s: vy,
                accel_cm_s2: 0.0,
            });
            continue;
        }

        // 5-pt quadratic/cubic SG weights: smooth [-3, 12, 17, 12, -3]/35
        // first deriv [-2, -1, 0, 1, 2]/(10*dt), second deriv [2, -1, -2, -1, 2]/(7*dt^2)
        let w_s = [-3.0, 12.0, 17.0, 12.0, -3.0];
        let w_d1 = [-2.0, -1.0, 0.0, 1.0, 2.0];
        let w_d2 = [2.0, -1.0, -2.0, -1.0, 2.0];

        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut vx = 0.0;
        let mut vy = 0.0;
        let mut ax = 0.0;
        let mut ay = 0.0;

        for k in 0..5 {
            let p = samples[i + k - 2];
            sx += w_s[k] * p.1 / 35.0;
            sy += w_s[k] * p.2 / 35.0;
            vx += w_d1[k] * p.1 / (10.0 * dt);
            vy += w_d1[k] * p.2 / (10.0 * dt);
            ax += w_d2[k] * p.1 / (7.0 * dt * dt);
            ay += w_d2[k] * p.2 / (7.0 * dt * dt);
        }

        out.push(KinematicsSample {
            time_s: samples[i].0,
            x_cm: sx,
            y_cm: sy,
            vx_cm_s: vx,
            vy_cm_s: vy,
            accel_cm_s2: ax.hypot(ay),
        });
    }
    out
}

/// First-order recursive zero-lag forward-backward low-pass exponential filter for 1D traces.
pub fn zero_phase_lowpass(signal: &[f64], alpha: f64) -> Vec<f64> {
    if signal.len() <= 2 {
        return signal.to_vec();
    }
    let a = alpha.clamp(0.01, 1.0);
    let mut fwd = vec![0.0_f64; signal.len()];
    fwd[0] = signal[0];
    for i in 1..signal.len() {
        fwd[i] = a * signal[i] + (1.0 - a) * fwd[i - 1];
    }
    let mut bwd = vec![0.0_f64; signal.len()];
    let last = signal.len() - 1;
    bwd[last] = fwd[last];
    for i in (0..last).rev() {
        bwd[i] = a * fwd[i] + (1.0 - a) * bwd[i + 1];
    }
    bwd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn savitzky_golay_recovers_quadratic_velocity_and_deceleration() {
        // x(t) = 120*t - 70*t^2 => v(t) = 120 - 140*t, |a| = 140
        let pts: Vec<(f64, f64, f64)> = (0..25)
            .map(|k| {
                let t = k as f64 * 0.01;
                (t, 120.0 * t - 70.0 * t * t, 0.0)
            })
            .collect();
        let sg = smooth_savitzky_golay_5pt(&pts);
        let mid = &sg[12]; // t = 0.12 -> vx = 103.2
        assert!((mid.vx_cm_s - 103.2).abs() < 0.1);
        assert!((mid.accel_cm_s2 - 140.0).abs() < 0.5);
    }
}
