use serde::{Deserialize, Serialize};
use ss_math::{NoiseSample, Vec2Fx};
use ss_rules::{BoardSpec, BoardState, RulesProfile, ShotIntent};

use crate::engine::{build_initial_bodies, PhysicsBody, PhysicsConfig, TOTAL_BODIES};
use crate::error::PhysicsError;
use crate::geometry::check_pocket_capture_now;
use crate::surface::SurfaceField;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerletTraceSummary {
    pub steps: usize,
    pub duration_s: f64,
    pub initial_ke_ergs: f64,
    pub final_ke_ergs: f64,
    pub friction_work_ergs: f64,
    pub collision_dissipation_ergs: f64,
    pub energy_residual_ergs: f64,
    pub max_overlap_cm: f64,
    pub pocketed_indices: Vec<usize>,
    pub final_positions: Vec<(usize, bool, f64, f64)>,
}

/// Symplectic Velocity-Verlet fixed-step disk integrator used as a high-resolution
/// time-domain cross-check alongside the event-driven TOI solver.
pub fn simulate_shot_verlet(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    intent: &ShotIntent,
    config: &PhysicsConfig,
    dt_s: f64,
    noise: NoiseSample,
) -> Result<VerletTraceSummary, PhysicsError> {
    spec.validate()?;
    profile.validate()?;
    config.validate()?;
    board.validate(spec)?;
    intent.validate(spec, profile)?;

    let mut bodies: [PhysicsBody; TOTAL_BODIES] = build_initial_bodies(board, spec, intent, noise);
    let field = SurfaceField::new(config.surface.clone());
    let e_disk = config.surface.restitution_disk.to_f64();
    let e_rail = config.surface.restitution_rail.to_f64();
    let mu_c = config.surface.contact_friction_mu.to_f64();
    let stop_v = config.surface.stop_speed_threshold_cm_s.to_f64();
    let half_b = spec.half_board_cm.to_f64();
    let corner_cut = spec.pocket_center_offset_cm.to_f64();

    let mut pos: Vec<(f64, f64)> = bodies.iter().map(|b| b.pos.to_f64_pair()).collect();
    let mut vel: Vec<(f64, f64)> = bodies.iter().map(|b| b.vel.to_f64_pair()).collect();
    let radii: Vec<f64> = bodies.iter().map(|b| b.radius.to_f64()).collect();
    let masses: Vec<f64> = bodies.iter().map(|b| b.mass_g.to_f64()).collect();
    let mut active: Vec<bool> = bodies.iter().map(|b| b.active).collect();

    let total_ke = |act: &[bool], v: &[(f64, f64)]| -> f64 {
        (0..TOTAL_BODIES)
            .filter(|&i| act[i])
            .map(|i| 0.5 * masses[i] * (v[i].0 * v[i].0 + v[i].1 * v[i].1))
            .sum()
    };

    let init_ke = total_ke(&active, &vel);
    let mut friction_work = 0.0_f64;
    let mut coll_diss = 0.0_f64;
    let mut pocketed_indices = Vec::new();
    let mut max_overlap = 0.0_f64;

    let max_steps = ((config.max_sim_time_s.to_f64() / dt_s.max(1e-5)).ceil() as usize).max(1);
    let mut steps = 0_usize;
    let mut t = 0.0_f64;

    for _ in 0..max_steps {
        let mut any_moving = false;
        for i in 0..TOTAL_BODIES {
            if !active[i] {
                continue;
            }
            let spd = vel[i].0.hypot(vel[i].1);
            if spd < stop_v {
                friction_work += 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
                vel[i] = (0.0, 0.0);
                continue;
            }
            any_moving = true;
            let dec = field
                .deceleration_at(Vec2Fx::from_f64(pos[i].0, pos[i].1), bodies[i].is_striker)
                .to_f64();
            let ke0 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
            let t_stop = if dec > 1e-12 { spd / dec } else { 1e9 };
            let eff = dt_s.min(t_stop);
            let ux = vel[i].0 / spd;
            let uy = vel[i].1 / spd;

            pos[i].0 += vel[i].0 * eff - 0.5 * dec * ux * eff * eff;
            pos[i].1 += vel[i].1 * eff - 0.5 * dec * uy * eff * eff;
            if dt_s >= t_stop {
                vel[i] = (0.0, 0.0);
            } else {
                vel[i].0 -= dec * ux * eff;
                vel[i].1 -= dec * uy * eff;
            }
            let ke1 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
            friction_work += (ke0 - ke1).max(0.0);
        }
        if !any_moving {
            break;
        }
        steps += 1;
        t += dt_s;

        // Pockets
        for i in 0..TOTAL_BODIES {
            if !active[i] {
                continue;
            }
            if check_pocket_capture_now(spec, Vec2Fx::from_f64(pos[i].0, pos[i].1), bodies[i].radius).is_some() {
                coll_diss += 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
                active[i] = false;
                vel[i] = (0.0, 0.0);
                pocketed_indices.push(i);
            }
        }

        // Walls
        for i in 0..TOTAL_BODIES {
            if !active[i] {
                continue;
            }
            let lim = half_b - radii[i];
            let mut hit_n: Option<(f64, f64)> = None;
            if pos[i].1.abs() <= corner_cut {
                if pos[i].0 > lim && vel[i].0 > 0.0 {
                    pos[i].0 = lim;
                    hit_n = Some((-1.0, 0.0));
                } else if pos[i].0 < -lim && vel[i].0 < 0.0 {
                    pos[i].0 = -lim;
                    hit_n = Some((1.0, 0.0));
                }
            }
            if pos[i].0.abs() <= corner_cut {
                if pos[i].1 > lim && vel[i].1 > 0.0 {
                    pos[i].1 = lim;
                    hit_n = Some((0.0, -1.0));
                } else if pos[i].1 < -lim && vel[i].1 < 0.0 {
                    pos[i].1 = -lim;
                    hit_n = Some((0.0, 1.0));
                }
            }
            if let Some((nx, ny)) = hit_n {
                let ke0 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
                let vn = vel[i].0 * nx + vel[i].1 * ny;
                let jn = -(1.0 + e_rail) * vn;
                vel[i].0 += jn * nx;
                vel[i].1 += jn * ny;
                if mu_c > 0.0 {
                    let tx = -ny;
                    let ty = nx;
                    let vt = vel[i].0 * tx + vel[i].1 * ty;
                    let jt = (-vt).clamp(-mu_c * jn.abs(), mu_c * jn.abs());
                    vel[i].0 += jt * tx;
                    vel[i].1 += jt * ty;
                }
                let ke1 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1);
                coll_diss += (ke0 - ke1).max(0.0);
            }
        }

        // Pairwise impulses
        for i in 0..TOTAL_BODIES {
            if !active[i] {
                continue;
            }
            for j in (i + 1)..TOTAL_BODIES {
                if !active[j] {
                    continue;
                }
                let dx = pos[j].0 - pos[i].0;
                let dy = pos[j].1 - pos[i].1;
                let dist = dx.hypot(dy);
                let sum_r = radii[i] + radii[j];
                if dist <= sum_r && dist > 1e-9 {
                    max_overlap = max_overlap.max(sum_r - dist);
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let vn = (vel[j].0 - vel[i].0) * nx + (vel[j].1 - vel[i].1) * ny;
                    if vn < 0.0 {
                        let ke0 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1)
                            + 0.5 * masses[j] * (vel[j].0 * vel[j].0 + vel[j].1 * vel[j].1);
                        let inv_w = 1.0 / masses[i] + 1.0 / masses[j];
                        let jn = -(1.0 + e_disk) * vn / inv_w;
                        vel[i].0 -= (jn / masses[i]) * nx;
                        vel[i].1 -= (jn / masses[i]) * ny;
                        vel[j].0 += (jn / masses[j]) * nx;
                        vel[j].1 += (jn / masses[j]) * ny;
                        if mu_c > 0.0 {
                            let tx = -ny;
                            let ty = nx;
                            let vt = (vel[j].0 - vel[i].0) * tx + (vel[j].1 - vel[i].1) * ty;
                            let jt = (-vt / inv_w).clamp(-mu_c * jn, mu_c * jn);
                            vel[i].0 -= (jt / masses[i]) * tx;
                            vel[i].1 -= (jt / masses[i]) * ty;
                            vel[j].0 += (jt / masses[j]) * tx;
                            vel[j].1 += (jt / masses[j]) * ty;
                        }
                        let ke1 = 0.5 * masses[i] * (vel[i].0 * vel[i].0 + vel[i].1 * vel[i].1)
                            + 0.5 * masses[j] * (vel[j].0 * vel[j].0 + vel[j].1 * vel[j].1);
                        coll_diss += (ke0 - ke1).max(0.0);
                    }
                    let pen = (sum_r - dist) + 1e-5;
                    let wi = 1.0 / masses[i];
                    let wj = 1.0 / masses[j];
                    let ws = wi + wj;
                    pos[i].0 -= nx * pen * wi / ws;
                    pos[i].1 -= ny * pen * wi / ws;
                    pos[j].0 += nx * pen * wj / ws;
                    pos[j].1 += ny * pen * wj / ws;
                }
            }
        }
        let _ = &mut bodies;
    }

    let final_ke = total_ke(&active, &vel);
    let residual = init_ke - final_ke - friction_work - coll_diss;
    let final_positions = (0..TOTAL_BODIES)
        .map(|i| (i, active[i], pos[i].0, pos[i].1))
        .collect();

    Ok(VerletTraceSummary {
        steps,
        duration_s: t,
        initial_ke_ergs: init_ke,
        final_ke_ergs: final_ke,
        friction_work_ergs: friction_work,
        collision_dissipation_ergs: coll_diss,
        energy_residual_ergs: residual,
        max_overlap_cm: max_overlap,
        pocketed_indices,
        final_positions,
    })
}
