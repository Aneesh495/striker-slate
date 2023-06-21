use serde::{Deserialize, Serialize};

/// 4-state Extended Kalman Filter tracking a sliding Carrom disk `[x, y, vx, vy]`
/// under nonlinear Coulomb deceleration `-mu * g * v / |v|`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskStateEkf {
    pub state: [f64; 4],
    pub cov: [f64; 16],
    pub mu_kinetic: f64,
    pub gravity_cm_s2: f64,
    pub process_noise_pos: f64,
    pub process_noise_vel: f64,
    pub meas_noise_cm2: f64,
}

impl DiskStateEkf {
    pub fn new(x0: f64, y0: f64, vx0: f64, vy0: f64, mu_kinetic: f64) -> Self {
        let mut cov = [0.0_f64; 16];
        cov[0] = 0.2;
        cov[5] = 0.2;
        cov[10] = 15.0;
        cov[15] = 15.0;
        Self {
            state: [x0, y0, vx0, vy0],
            cov,
            mu_kinetic,
            gravity_cm_s2: 981.0,
            process_noise_pos: 0.002,
            process_noise_vel: 1.5,
            meas_noise_cm2: 0.04,
        }
    }

    pub fn predict(&mut self, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let [x, y, vx, vy] = self.state;
        let spd = vx.hypot(vy);
        let (ax, ay) = if spd > 0.5 {
            let dec = self.mu_kinetic * self.gravity_cm_s2;
            (-dec * vx / spd, -dec * vy / spd)
        } else {
            (0.0, 0.0)
        };
        self.state[0] = x + vx * dt + 0.5 * ax * dt * dt;
        self.state[1] = y + vy * dt + 0.5 * ay * dt * dt;
        self.state[2] = if spd > 0.5 {
            let nvx = vx + ax * dt;
            if nvx * vx < 0.0 { 0.0 } else { nvx }
        } else {
            0.0
        };
        self.state[3] = if spd > 0.5 {
            let nvy = vy + ay * dt;
            if nvy * vy < 0.0 { 0.0 } else { nvy }
        } else {
            0.0
        };

        // Linearized F = [[1, 0, dt, 0], [0, 1, 0, dt], [0, 0, 1, 0], [0, 0, 0, 1]]
        let mut f = [0.0_f64; 16];
        f[0] = 1.0;
        f[2] = dt;
        f[5] = 1.0;
        f[7] = dt;
        f[10] = 1.0;
        f[15] = 1.0;

        let mut fp = [0.0_f64; 16];
        for r in 0..4 {
            for c in 0..4 {
                let mut s = 0.0;
                for k in 0..4 {
                    s += f[r * 4 + k] * self.cov[k * 4 + c];
                }
                fp[r * 4 + c] = s;
            }
        }
        let mut next_p = [0.0_f64; 16];
        for r in 0..4 {
            for c in 0..4 {
                let mut s = 0.0;
                for k in 0..4 {
                    s += fp[r * 4 + k] * f[c * 4 + k];
                }
                next_p[r * 4 + c] = s;
            }
        }
        next_p[0] += self.process_noise_pos * dt;
        next_p[5] += self.process_noise_pos * dt;
        next_p[10] += self.process_noise_vel * dt;
        next_p[15] += self.process_noise_vel * dt;
        self.cov = next_p;
    }

    pub fn update_position(&mut self, meas_x: f64, meas_y: f64) {
        // H = [[1, 0, 0, 0], [0, 1, 0, 0]]
        let y0 = meas_x - self.state[0];
        let y1 = meas_y - self.state[1];

        let s00 = self.cov[0] + self.meas_noise_cm2;
        let s01 = self.cov[1];
        let s10 = self.cov[4];
        let s11 = self.cov[5] + self.meas_noise_cm2;
        let det = (s00 * s11 - s01 * s10).max(1e-12);
        let inv_s00 = s11 / det;
        let inv_s01 = -s01 / det;
        let inv_s10 = -s10 / det;
        let inv_s11 = s00 / det;

        // K = P H^T S^-1 (4x2)
        let mut k_gain = [0.0_f64; 8];
        for r in 0..4 {
            let p0 = self.cov[r * 4];
            let p1 = self.cov[r * 4 + 1];
            k_gain[r * 2] = p0 * inv_s00 + p1 * inv_s10;
            k_gain[r * 2 + 1] = p0 * inv_s01 + p1 * inv_s11;
        }
        for r in 0..4 {
            self.state[r] += k_gain[r * 2] * y0 + k_gain[r * 2 + 1] * y1;
        }

        // P = (I - K H) P
        let old_p = self.cov;
        for r in 0..4 {
            for c in 0..4 {
                self.cov[r * 4 + c] = old_p[r * 4 + c]
                    - (k_gain[r * 2] * old_p[c] + k_gain[r * 2 + 1] * old_p[4 + c]);
            }
        }
    }
}
