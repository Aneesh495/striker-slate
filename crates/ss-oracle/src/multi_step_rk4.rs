use serde::{Deserialize, Serialize};
use ss_physics::{PhysicsBody, SurfaceProfile, TOTAL_BODIES};
use ss_rules::BoardSpec;

use crate::analytic::OracleBody;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rk4OracleResult {
    pub final_bodies: Vec<OracleBody>,
    pub max_penetration_cm: f64,
    pub total_steps: usize,
    pub final_ke_ergs: f64,
}

/// Independent soft-contact penalty spring-damper 4th-order Runge-Kutta (RK4) solver.
///
/// Serves as a smooth continuous-time cross-check on non-smooth impulse contacts.
pub fn simulate_soft_contact_rk4(
    initial: &[PhysicsBody; TOTAL_BODIES],
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    max_time_s: f64,
    dt_s: f64,
    k_stiff: f64,
) -> Rk4OracleResult {
    let n = initial.len();
    let mut active: Vec<bool> = initial.iter().map(|b| b.active).collect();
    let mut pos: Vec<(f64, f64)> = initial.iter().map(|b| b.pos.to_f64_pair()).collect();
    let mut vel: Vec<(f64, f64)> = initial.iter().map(|b| b.vel.to_f64_pair()).collect();
    let radii: Vec<f64> = initial.iter().map(|b| b.radius.to_f64()).collect();
    let masses: Vec<f64> = initial.iter().map(|b| b.mass_g.to_f64()).collect();
    let is_striker: Vec<bool> = initial.iter().map(|b| b.is_striker).collect();

    let half_b = spec.half_board_cm.to_f64();
    let p_off = spec.pocket_center_offset_cm.to_f64();
    let p_r = spec.pocket_radius_cm.to_f64();
    let g = surface.gravity_cm_s2.to_f64();
    let mu_c = surface.mu_kinetic_coin.to_f64();
    let mu_s = surface.mu_kinetic_striker.to_f64();
    let e_disk = surface.restitution_disk.to_f64().clamp(0.1, 0.999);
    let stop_v = surface.stop_speed_threshold_cm_s.to_f64();

    // Equivalent viscous damping from desired restitution coefficient
    let ln_e = e_disk.ln();
    let zeta = -ln_e / (core::f64::consts::PI * core::f64::consts::PI + ln_e * ln_e).sqrt();

    let eval_deriv = |p: &[(f64, f64)], v: &[(f64, f64)], act: &[bool]| -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
        let mut dp = vec![(0.0, 0.0); n];
        let mut dv = vec![(0.0, 0.0); n];

        for i in 0..n {
            if !act[i] {
                continue;
            }
            dp[i] = v[i];
            let spd = v[i].0.hypot(v[i].1);
            if spd > stop_v {
                let mu = if is_striker[i] { mu_s } else { mu_c };
                let dec = mu * g;
                dv[i].0 -= dec * (v[i].0 / spd);
                dv[i].1 -= dec * (v[i].1 / spd);
            }
            // Wall spring-damper
            let lim = half_b - radii[i];
            if p[i].1.abs() <= p_off {
                if p[i].0 > lim {
                    let pen = p[i].0 - lim;
                    let c_wall = 2.0 * zeta * (k_stiff * masses[i]).sqrt();
                    dv[i].0 -= (k_stiff * pen + c_wall * v[i].0) / masses[i];
                } else if p[i].0 < -lim {
                    let pen = -lim - p[i].0;
                    let c_wall = 2.0 * zeta * (k_stiff * masses[i]).sqrt();
                    dv[i].0 += (k_stiff * pen - c_wall * v[i].0) / masses[i];
                }
            }
            if p[i].x_abs_ok(p_off) {
                if p[i].1 > lim {
                    let pen = p[i].1 - lim;
                    let c_wall = 2.0 * zeta * (k_stiff * masses[i]).sqrt();
                    dv[i].1 -= (k_stiff * pen + c_wall * v[i].1) / masses[i];
                } else if p[i].1 < -lim {
                    let pen = -lim - p[i].1;
                    let c_wall = 2.0 * zeta * (k_stiff * masses[i]).sqrt();
                    dv[i].1 += (k_stiff * pen - c_wall * v[i].1) / masses[i];
                }
            }
        }

        for i in 0..n {
            if !act[i] {
                continue;
            }
            for j in (i + 1)..n {
                if !act[j] {
                    continue;
                }
                let dx = p[j].0 - p[i].0;
                let dy = p[j].1 - p[i].1;
                let dist = dx.hypot(dy);
                let sum_r = radii[i] + radii[j];
                if dist < sum_r && dist > 1e-9 {
                    let pen = sum_r - dist;
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let m_eff = (masses[i] * masses[j]) / (masses[i] + masses[j]);
                    let c_damp = 2.0 * zeta * (k_stiff * m_eff).sqrt();
                    let vn = (v[j].0 - v[i].0) * nx + (v[j].1 - v[i].1) * ny;
                    let f_mag = (k_stiff * pen - c_damp * vn).max(0.0);
                    dv[i].0 -= (f_mag / masses[i]) * nx;
                    dv[i].1 -= (f_mag / masses[i]) * ny;
                    dv[j].0 += (f_mag / masses[j]) * nx;
                    dv[j].1 += (f_mag / masses[j]) * ny;
                }
            }
        }
        (dp, dv)
    };

    let pockets = [
        (p_off, p_off),
        (-p_off, p_off),
        (-p_off, -p_off),
        (p_off, -p_off),
    ];

    let max_steps = ((max_time_s / dt_s).ceil() as usize).max(1);
    let mut steps = 0_usize;
    let mut max_pen = 0.0_f64;

    for _ in 0..max_steps {
        let mut moving = false;
        for i in 0..n {
            if active[i] && vel[i].0.hypot(vel[i].1) >= stop_v {
                moving = true;
                break;
            }
        }
        if !moving {
            break;
        }
        steps += 1;

        let (k1p, k1v) = eval_deriv(&pos, &vel, &active);
        let p2: Vec<_> = pos.iter().zip(&k1p).map(|(a, b)| (a.0 + 0.5 * dt_s * b.0, a.1 + 0.5 * dt_s * b.1)).collect();
        let v2: Vec<_> = vel.iter().zip(&k1v).map(|(a, b)| (a.0 + 0.5 * dt_s * b.0, a.1 + 0.5 * dt_s * b.1)).collect();
        let (k2p, k2v) = eval_deriv(&p2, &v2, &active);
        let p3: Vec<_> = pos.iter().zip(&k2p).map(|(a, b)| (a.0 + 0.5 * dt_s * b.0, a.1 + 0.5 * dt_s * b.1)).collect();
        let v3: Vec<_> = vel.iter().zip(&k2v).map(|(a, b)| (a.0 + 0.5 * dt_s * b.0, a.1 + 0.5 * dt_s * b.1)).collect();
        let (k3p, k3v) = eval_deriv(&p3, &v3, &active);
        let p4: Vec<_> = pos.iter().zip(&k3p).map(|(a, b)| (a.0 + dt_s * b.0, a.1 + dt_s * b.1)).collect();
        let v4: Vec<_> = vel.iter().zip(&k3v).map(|(a, b)| (a.0 + dt_s * b.0, a.1 + dt_s * b.1)).collect();
        let (k4p, k4v) = eval_deriv(&p4, &v4, &active);

        for i in 0..n {
            if !active[i] {
                continue;
            }
            pos[i].0 += (dt_s / 6.0) * (k1p[i].0 + 2.0 * k2p[i].0 + 2.0 * k3p[i].0 + k4p[i].0);
            pos[i].1 += (dt_s / 6.0) * (k1p[i].1 + 2.0 * k2p[i].1 + 2.0 * k3p[i].1 + k4p[i].1);
            vel[i].0 += (dt_s / 6.0) * (k1v[i].0 + 2.0 * k2v[i].0 + 2.0 * k3v[i].0 + k4v[i].0);
            vel[i].1 += (dt_s / 6.0) * (k1v[i].1 + 2.0 * k2v[i].1 + 2.0 * k3v[i].1 + k4v[i].1);
            if vel[i].0.hypot(vel[i].1) < stop_v {
                vel[i] = (0.0, 0.0);
            }
            let r_cap = p_r - 0.08 * radii[i];
            if pockets.iter().any(|&(px, py)| (pos[i].0 - px).hypot(pos[i].1 - py) <= r_cap) {
                active[i] = false;
                vel[i] = (0.0, 0.0);
            }
        }
        for i in 0..n {
            if !active[i] { continue; }
            for j in (i + 1)..n {
                if !active[j] { continue; }
                let pen = (radii[i] + radii[j]) - (pos[i].0 - pos[j].0).hypot(pos[i].1 - pos[j].1);
                if pen > max_pen { max_pen = pen; }
            }
        }
    }

    let final_ke: f64 = (0..n)
        .filter(|&i| active[i])
        .map(|i| 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1))
        .sum();
    let final_bodies = (0..n)
        .map(|i| OracleBody {
            index: i,
            is_striker: is_striker[i],
            active: active[i],
            x: pos[i].0,
            y: pos[i].1,
            vx: vel[i].0,
            vy: vel[i].1,
            radius: radii[i],
            mass: masses[i],
        })
        .collect();

    Rk4OracleResult {
        final_bodies,
        max_penetration_cm: max_pen,
        total_steps: steps,
        final_ke_ergs: final_ke,
    }
}

trait TupleCoordExt {
    fn x_abs_ok(self, lim: f64) -> bool;
}
impl TupleCoordExt for (f64, f64) {
    #[inline]
    fn x_abs_ok(self, lim: f64) -> bool {
        self.0.abs() <= lim
    }
}
