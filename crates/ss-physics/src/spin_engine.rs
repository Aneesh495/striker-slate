use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample, Vec2Fx};
use ss_rules::{BoardSpec, BoardState, RulesProfile, ShotIntent};

use crate::engine::{build_initial_bodies, PhysicsBody, PhysicsConfig, STRIKER_BODY_INDEX, TOTAL_BODIES};
use crate::error::PhysicsError;
use crate::geometry::check_pocket_capture_now;
use crate::spin::{resolve_spin_coupled_impact, DiskSpinState};
use crate::surface::SurfaceField;

/// Extended body state including angular spin velocity `omega_rad_s` and total travel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpinBodySnapshot {
    pub index: usize,
    pub active: bool,
    pub x_cm: f64,
    pub y_cm: f64,
    pub vx_cm_s: f64,
    pub vy_cm_s: f64,
    pub omega_rad_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpinShotResult {
    pub duration_s: f64,
    pub initial_total_ke_ergs: f64,
    pub final_total_ke_ergs: f64,
    pub translational_friction_work: f64,
    pub rotational_friction_work: f64,
    pub collision_dissipation: f64,
    pub energy_residual_ergs: f64,
    pub magnus_lateral_deflection_cm: f64,
    pub final_bodies: Vec<SpinBodySnapshot>,
}

/// Simulates a Carrom shot with explicit 2D angular spin (`omega_z`), tangential
/// spin-transfer impulses on disk and rail impacts, and subtle Magnus swerve.
pub fn simulate_shot_with_spin(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    intent: &ShotIntent,
    config: &PhysicsConfig,
    striker_initial_spin_rad_s: f64,
    magnus_coeff: f64,
    noise: NoiseSample,
) -> Result<SpinShotResult, PhysicsError> {
    spec.validate()?;
    profile.validate()?;
    config.validate()?;
    board.validate(spec)?;
    intent.validate(spec, profile)?;

    let mut bodies: [PhysicsBody; TOTAL_BODIES] = build_initial_bodies(board, spec, intent, noise);
    let mut spins: [DiskSpinState; TOTAL_BODIES] = core::array::from_fn(|i| {
        let b = &bodies[i];
        let w0 = if i == STRIKER_BODY_INDEX {
            striker_initial_spin_rad_s
        } else {
            0.0
        };
        DiskSpinState::for_disk(b.mass_g.to_f64(), b.radius.to_f64(), w0)
    });

    let field = SurfaceField::new(config.surface.clone());
    let g = config.surface.gravity_cm_s2.to_f64();
    let e_disk = config.surface.restitution_disk.to_f64();
    let e_rail = config.surface.restitution_rail.to_f64();
    let mu_c = config.surface.contact_friction_mu.to_f64().max(0.05);
    let mu_spin = (config.surface.mu_kinetic_coin.to_f64() * 0.45).max(0.01);
    let stop_v = config.surface.stop_speed_threshold_cm_s.to_f64();
    let half_board = spec.half_board_cm.to_f64();
    let corner_cut = spec.pocket_center_offset_cm.to_f64();

    let total_ke = |bs: &[PhysicsBody; TOTAL_BODIES], sp: &[DiskSpinState; TOTAL_BODIES]| -> f64 {
        let mut s = 0.0;
        for i in 0..TOTAL_BODIES {
            if !bs[i].active {
                continue;
            }
            let (vx, vy) = bs[i].vel.to_f64_pair();
            s += 0.5 * bs[i].mass_g.to_f64() * (vx * vx + vy * vy)
                + 0.5 * sp[i].inertia_g_cm2 * sp[i].omega_rad_s * sp[i].omega_rad_s;
        }
        s
    };

    let init_ke = total_ke(&bodies, &spins);
    let mut trans_work = 0.0_f64;
    let mut rot_work = 0.0_f64;
    let mut coll_diss = 0.0_f64;

    let dt = 0.0005_f64;
    let max_t = config.max_sim_time_s.to_f64();
    let mut t = 0.0_f64;
    let mut magnus_disp = 0.0_f64;

    while t < max_t {
        let mut any_active = false;
        for i in 0..TOTAL_BODIES {
            if !bodies[i].active {
                continue;
            }
            let (mut vx, mut vy) = bodies[i].vel.to_f64_pair();
            let spd = vx.hypot(vy);
            if spd < stop_v && spins[i].omega_rad_s.abs() < 0.05 {
                let m = bodies[i].mass_g.to_f64();
                trans_work += 0.5 * m * (vx * vx + vy * vy);
                rot_work += 0.5 * spins[i].inertia_g_cm2 * spins[i].omega_rad_s * spins[i].omega_rad_s;
                bodies[i].vel = Vec2Fx::ZERO;
                spins[i].omega_rad_s = 0.0;
                continue;
            }
            any_active = true;

            let m = bodies[i].mass_g.to_f64();
            let ke0 = 0.5 * m * (vx * vx + vy * vy);

            if spd >= stop_v {
                let decel = field.deceleration_at(bodies[i].pos, bodies[i].is_striker).to_f64();
                let ux = vx / spd;
                let uy = vy / spd;
                // Subtle energy-neutral Magnus lateral curve perpendicular to velocity
                if magnus_coeff > 0.0 && spins[i].omega_rad_s.abs() > 0.1 {
                    let swerve_angle = (magnus_coeff * spins[i].omega_rad_s * dt).clamp(-0.02, 0.02);
                    let c = swerve_angle.cos();
                    let s = swerve_angle.sin();
                    let nvx = vx * c - vy * s;
                    let nvy = vx * s + vy * c;
                    if i == STRIKER_BODY_INDEX {
                        magnus_disp += spd * swerve_angle.abs() * dt;
                    }
                    vx = nvx;
                    vy = nvy;
                }
                let spd2 = vx.hypot(vy);
                let ux2 = vx / spd2;
                let uy2 = vy / spd2;
                let t_stop = if decel > 1e-12 { spd2 / decel } else { 1e9 };
                let eff = dt.min(t_stop);
                let (px, py) = bodies[i].pos.to_f64_pair();
                bodies[i].pos = Vec2Fx::from_f64(
                    px + vx * eff - 0.5 * decel * ux2 * eff * eff,
                    py + vy * eff - 0.5 * decel * uy2 * eff * eff,
                );
                if dt >= t_stop {
                    vx = 0.0;
                    vy = 0.0;
                } else {
                    vx -= decel * ux2 * eff;
                    vy -= decel * uy2 * eff;
                }
                let _ = (ux, uy);
                bodies[i].vel = Vec2Fx::from_f64(vx, vy);
            }
            let ke1 = 0.5 * m * (vx * vx + vy * vy);
            trans_work += (ke0 - ke1).max(0.0);
            rot_work += spins[i].decay_surface_spin(mu_spin, g, dt);
        }

        if !any_active {
            break;
        }
        t += dt;

        // Pocket check
        for i in 0..TOTAL_BODIES {
            if !bodies[i].active {
                continue;
            }
            if check_pocket_capture_now(spec, bodies[i].pos, bodies[i].radius).is_some() {
                let (vx, vy) = bodies[i].vel.to_f64_pair();
                let m = bodies[i].mass_g.to_f64();
                coll_diss += 0.5 * m * (vx * vx + vy * vy)
                    + 0.5 * spins[i].inertia_g_cm2 * spins[i].omega_rad_s * spins[i].omega_rad_s;
                bodies[i].active = false;
                bodies[i].vel = Vec2Fx::ZERO;
                spins[i].omega_rad_s = 0.0;
            }
        }

        // Rail impacts with spin transfer
        for i in 0..TOTAL_BODIES {
            if !bodies[i].active {
                continue;
            }
            let r = bodies[i].radius.to_f64();
            let lim = half_board - r;
            let (mut px, mut py) = bodies[i].pos.to_f64_pair();
            let (mut vx, mut vy) = bodies[i].vel.to_f64_pair();
            let mut hit_n: Option<(f64, f64)> = None;

            if py.abs() <= corner_cut {
                if px > lim && vx > 0.0 {
                    px = lim;
                    hit_n = Some((-1.0, 0.0));
                } else if px < -lim && vx < 0.0 {
                    px = -lim;
                    hit_n = Some((1.0, 0.0));
                }
            }
            if px.abs() <= corner_cut {
                if py > lim && vy > 0.0 {
                    py = lim;
                    hit_n = Some((0.0, -1.0));
                } else if py < -lim && vy < 0.0 {
                    py = -lim;
                    hit_n = Some((0.0, 1.0));
                }
            }
            if let Some((nx, ny)) = hit_n {
                let m = bodies[i].mass_g.to_f64();
                let ke0 = 0.5 * m * (vx * vx + vy * vy)
                    + 0.5 * spins[i].inertia_g_cm2 * spins[i].omega_rad_s * spins[i].omega_rad_s;
                let vn = vx * nx + vy * ny;
                let jn = -(1.0 + e_rail) * vn;
                vx += jn * nx;
                vy += jn * ny;
                let tx = -ny;
                let ty = nx;
                let vt_surface = (vx * tx + vy * ty) - spins[i].omega_rad_s * r;
                let inv_m_t = (1.0 / m) + (r * r) / spins[i].inertia_g_cm2.max(1e-9);
                let jt = (-vt_surface / inv_m_t).clamp(-mu_c * jn.abs(), mu_c * jn.abs());
                vx += (jt / m) * tx;
                vy += (jt / m) * ty;
                spins[i].omega_rad_s -= (jt * r) / spins[i].inertia_g_cm2.max(1e-9);
                bodies[i].pos = Vec2Fx::from_f64(px, py);
                bodies[i].vel = Vec2Fx::from_f64(vx, vy);
                let ke1 = 0.5 * m * (vx * vx + vy * vy)
                    + 0.5 * spins[i].inertia_g_cm2 * spins[i].omega_rad_s * spins[i].omega_rad_s;
                coll_diss += (ke0 - ke1).max(0.0);
            }
        }

        // Disk-disk collisions with coupled spin transfer
        for i in 0..TOTAL_BODIES {
            if !bodies[i].active {
                continue;
            }
            for j in (i + 1)..TOTAL_BODIES {
                if !bodies[j].active {
                    continue;
                }
                let (pix, piy) = bodies[i].pos.to_f64_pair();
                let (pjx, pjy) = bodies[j].pos.to_f64_pair();
                let dx = pjx - pix;
                let dy = pjy - piy;
                let dist = dx.hypot(dy);
                let ri = bodies[i].radius.to_f64();
                let rj = bodies[j].radius.to_f64();
                let sum_r = ri + rj;
                if dist <= sum_r && dist > 1e-9 {
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let (vix, viy) = bodies[i].vel.to_f64_pair();
                    let (vjx, vjy) = bodies[j].vel.to_f64_pair();
                    let vn = (vjx - vix) * nx + (vjy - viy) * ny;
                    if vn < 0.0 {
                        let mi = bodies[i].mass_g.to_f64();
                        let mj = bodies[j].mass_g.to_f64();
                        let ke_pre = 0.5 * mi * (vix * vix + viy * viy)
                            + 0.5 * mj * (vjx * vjx + vjy * vjy)
                            + 0.5 * spins[i].inertia_g_cm2 * spins[i].omega_rad_s * spins[i].omega_rad_s
                            + 0.5 * spins[j].inertia_g_cm2 * spins[j].omega_rad_s * spins[j].omega_rad_s;
                        let jn = -(1.0 + e_disk) * vn / (1.0 / mi + 1.0 / mj);
                        let mut va = Vec2Fx::from_f64(vix - (jn / mi) * nx, viy - (jn / mi) * ny);
                        let mut vb = Vec2Fx::from_f64(vjx + (jn / mj) * nx, vjy + (jn / mj) * ny);
                        let (mut si, mut sj) = (spins[i], spins[j]);
                        let _ = resolve_spin_coupled_impact(
                            &mut va,
                            &mut vb,
                            &mut si,
                            &mut sj,
                            mi,
                            mj,
                            ri,
                            rj,
                            (-ny, nx),
                            jn,
                            mu_c,
                        );
                        bodies[i].vel = va;
                        bodies[j].vel = vb;
                        spins[i] = si;
                        spins[j] = sj;

                        let va_f = va.to_f64_pair();
                        let vb_f = vb.to_f64_pair();
                        let ke_post = 0.5 * mi * (va_f.0 * va_f.0 + va_f.1 * va_f.1)
                            + 0.5 * mj * (vb_f.0 * vb_f.0 + vb_f.1 * vb_f.1)
                            + 0.5 * si.inertia_g_cm2 * si.omega_rad_s * si.omega_rad_s
                            + 0.5 * sj.inertia_g_cm2 * sj.omega_rad_s * sj.omega_rad_s;
                        coll_diss += (ke_pre - ke_post).max(0.0);
                    }
                    // Separate slight penetration
                    let pen = (sum_r - dist) + 1e-5;
                    let wi = 1.0 / bodies[i].mass_g.to_f64();
                    let wj = 1.0 / bodies[j].mass_g.to_f64();
                    let ws = wi + wj;
                    bodies[i].pos = Vec2Fx::from_f64(pix - nx * pen * wi / ws, piy - ny * pen * wi / ws);
                    bodies[j].pos = Vec2Fx::from_f64(pjx + nx * pen * wj / ws, pjy + ny * pen * wj / ws);
                }
            }
        }
    }

    let final_ke = total_ke(&bodies, &spins);
    let residual = init_ke - final_ke - trans_work - rot_work - coll_diss;
    let final_bodies = (0..TOTAL_BODIES)
        .map(|i| {
            let b = &bodies[i];
            let (x, y) = b.pos.to_f64_pair();
            let (vx, vy) = b.vel.to_f64_pair();
            SpinBodySnapshot {
                index: i,
                active: b.active,
                x_cm: x,
                y_cm: y,
                vx_cm_s: vx,
                vy_cm_s: vy,
                omega_rad_s: spins[i].omega_rad_s,
            }
        })
        .collect();

    let _ = Fixed::ZERO;
    Ok(SpinShotResult {
        duration_s: t,
        initial_total_ke_ergs: init_ke,
        final_total_ke_ergs: final_ke,
        translational_friction_work: trans_work,
        rotational_friction_work: rot_work,
        collision_dissipation: coll_diss,
        energy_residual_ergs: residual,
        magnus_lateral_deflection_cm: magnus_disp,
        final_bodies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{standard_icf_rack, Seat, RULES_SCHEMA_VERSION};

    #[test]
    fn spin_simulation_conserves_energy_and_curves_striker() {
        let spec = BoardSpec::icf_standard();
        let profile = RulesProfile::icf_official(false);
        let board = standard_icf_rack(&spec, Seat::South);
        let cfg = PhysicsConfig::default();
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::FRAC_PI_2,
            power_speed_cm_s: Fixed::from_f64(240.0),
            claim_queen: false,
        };
        let res = simulate_shot_with_spin(
            &board,
            &spec,
            &profile,
            &intent,
            &cfg,
            18.0,
            0.004,
            NoiseSample::zero(),
        )
        .unwrap();
        assert!(res.energy_residual_ergs.abs() < 1e-2, "res={}", res.energy_residual_ergs);
        assert!(res.magnus_lateral_deflection_cm > 0.0);
    }
}
