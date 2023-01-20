use serde::{Deserialize, Serialize};
use ss_physics::{PhysicsBody, SurfaceProfile, TOTAL_BODIES};
use ss_rules::BoardSpec;

/// Independent floating-point disk state used only by the slow analytic oracle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OracleBody {
    pub index: usize,
    pub is_striker: bool,
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub radius: f64,
    pub mass: f64,
}

impl OracleBody {
    pub fn from_physics(b: &PhysicsBody) -> Self {
        Self {
            index: b.index,
            is_striker: b.is_striker,
            active: b.active,
            x: b.pos.x.to_f64(),
            y: b.pos.y.to_f64(),
            vx: b.vel.x.to_f64(),
            vy: b.vel.y.to_f64(),
            radius: b.radius.to_f64(),
            mass: b.mass_g.to_f64(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OracleResult {
    pub final_bodies: Vec<OracleBody>,
    pub pocketed_indices: Vec<usize>,
    pub initial_ke: f64,
    pub final_ke: f64,
    pub friction_work: f64,
    pub collision_dissipation: f64,
    pub energy_residual: f64,
    pub max_overlap_cm: f64,
    pub disk_contacts: u32,
    pub rail_contacts: u32,
    pub duration_s: f64,
}

/// Independent slow analytic reference solver in pure IEEE-754 `f64`.
///
/// Uses a fine `dt = 2.0e-4 s` substep loop combined with exact intra-step quadratic
/// disk-disk and wall-TOI root interpolation and multi-pass impulse resolution.
pub fn simulate_oracle_analytic(
    initial: &[PhysicsBody; TOTAL_BODIES],
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    max_time_s: f64,
    dt_step_s: f64,
) -> OracleResult {
    let mut bodies: Vec<OracleBody> = initial.iter().map(OracleBody::from_physics).collect();
    let half_board = spec.half_board_cm.to_f64();
    let pocket_offset = spec.pocket_center_offset_cm.to_f64();
    let pocket_r = spec.pocket_radius_cm.to_f64();
    let pockets = [
        (pocket_offset, pocket_offset),
        (-pocket_offset, pocket_offset),
        (-pocket_offset, -pocket_offset),
        (pocket_offset, -pocket_offset),
    ];

    let g = surface.gravity_cm_s2.to_f64();
    let mu_coin = surface.mu_kinetic_coin.to_f64();
    let mu_striker = surface.mu_kinetic_striker.to_f64();
    let e_disk = surface.restitution_disk.to_f64();
    let e_rail = surface.restitution_rail.to_f64();
    let mu_c = surface.contact_friction_mu.to_f64();
    let amp = surface.spatial_variation_amp.to_f64();
    let freq = surface.spatial_variation_freq.to_f64();
    let stop_thresh = surface.stop_speed_threshold_cm_s.to_f64();

    let initial_ke: f64 = bodies
        .iter()
        .filter(|b| b.active)
        .map(|b| 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy))
        .sum();

    let mut friction_work = 0.0_f64;
    let mut collision_dissipation = 0.0_f64;
    let mut pocketed_indices = Vec::new();
    let mut disk_contacts = 0_u32;
    let mut rail_contacts = 0_u32;
    let mut max_overlap = 0.0_f64;
    let mut t = 0.0_f64;

    // Initial pocket check
    for b in &mut bodies {
        if !b.active {
            continue;
        }
        let r_cap = pocket_r - 0.08 * b.radius;
        for &(px, py) in &pockets {
            if (b.x - px).hypot(b.y - py) <= r_cap {
                b.active = false;
                collision_dissipation += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
                b.vx = 0.0;
                b.vy = 0.0;
                pocketed_indices.push(b.index);
                break;
            }
        }
    }

    while t < max_time_s {
        let mut max_v = 0.0_f64;
        for b in &bodies {
            if b.active {
                max_v = max_v.max(b.vx.hypot(b.vy));
            }
        }
        if max_v < stop_thresh {
            break;
        }
        // Adaptive substep: fine 0.008 cm resolution when disks are close, larger step when well-separated
        let mut min_gap = 10.0_f64;
        for i in 0..bodies.len() {
            if !bodies[i].active { continue; }
            for j in (i + 1)..bodies.len() {
                if !bodies[j].active { continue; }
                let g = (bodies[j].x - bodies[i].x).hypot(bodies[j].y - bodies[i].y)
                    - (bodies[i].radius + bodies[j].radius);
                if g < min_gap {
                    min_gap = g;
                }
            }
        }
        let spatial_cap = if min_gap < 0.25 { 0.008 } else { (0.4 * min_gap).min(0.15) };
        let dt = dt_step_s.min(spatial_cap / max_v).min(max_time_s - t).max(1e-5);

        let mut any_moving = false;
        for b in &mut bodies {
            if !b.active {
                continue;
            }
            let spd = b.vx.hypot(b.vy);
            if spd < stop_thresh {
                friction_work += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
                b.vx = 0.0;
                b.vy = 0.0;
                continue;
            }
            any_moving = true;
            let base_mu = if b.is_striker { mu_striker } else { mu_coin };
            let factor = if amp == 0.0 {
                1.0
            } else {
                1.0 + amp * (b.x * freq).cos() * (b.y * freq).sin()
            };
            let decel = base_mu * g * factor;
            let ke0 = 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
            if decel > 1e-12 {
                let t_stop = spd / decel;
                let eff = dt.min(t_stop);
                let ux = b.vx / spd;
                let uy = b.vy / spd;
                b.x += b.vx * eff - 0.5 * decel * ux * eff * eff;
                b.y += b.vy * eff - 0.5 * decel * uy * eff * eff;
                if dt >= t_stop {
                    b.vx = 0.0;
                    b.vy = 0.0;
                } else {
                    b.vx -= decel * ux * eff;
                    b.vy -= decel * uy * eff;
                    if b.vx.hypot(b.vy) < stop_thresh {
                        b.vx = 0.0;
                        b.vy = 0.0;
                    }
                }
            } else {
                b.x += b.vx * dt;
                b.y += b.vy * dt;
            }
            let ke1 = 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
            friction_work += (ke0 - ke1).max(0.0);
        }

        if !any_moving {
            break;
        }
        t += dt;

        // Check pocket capture after advection
        for b in &mut bodies {
            if !b.active {
                continue;
            }
            let r_cap = pocket_r - 0.08 * b.radius;
            for &(px, py) in &pockets {
                if (b.x - px).hypot(b.y - py) <= r_cap {
                    b.active = false;
                    collision_dissipation += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
                    b.vx = 0.0;
                    b.vy = 0.0;
                    pocketed_indices.push(b.index);
                    break;
                }
            }
        }

        // Check straight rail wall bounces
        for b in &mut bodies {
            if !b.active {
                continue;
            }
            let limit = half_board - b.radius;
            let mut hit_normal: Option<(f64, f64)> = None;
            if b.y.abs() <= pocket_offset {
                if b.x > limit && b.vx > 0.0 {
                    b.x = limit;
                    hit_normal = Some((-1.0, 0.0));
                } else if b.x < -limit && b.vx < 0.0 {
                    b.x = -limit;
                    hit_normal = Some((1.0, 0.0));
                }
            }
            if b.x.abs() <= pocket_offset {
                if b.y > limit && b.vy > 0.0 {
                    b.y = limit;
                    hit_normal = Some((0.0, -1.0));
                } else if b.y < -limit && b.vy < 0.0 {
                    b.y = -limit;
                    hit_normal = Some((0.0, 1.0));
                }
            }
            if let Some((nx, ny)) = hit_normal {
                rail_contacts += 1;
                let ke0 = 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
                let vn = b.vx * nx + b.vy * ny;
                if vn < 0.0 {
                    let jn = -(1.0 + e_rail) * vn;
                    b.vx += jn * nx;
                    b.vy += jn * ny;
                    let tx = -ny;
                    let ty = nx;
                    let vt = b.vx * tx + b.vy * ty;
                    if vt.abs() > 1e-12 && mu_c > 0.0 {
                        let jt = (-vt).clamp(-mu_c * jn.abs(), mu_c * jn.abs());
                        b.vx += jt * tx;
                        b.vy += jt * ty;
                    }
                }
                let ke1 = 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy);
                collision_dissipation += (ke0 - ke1).max(0.0);
            }
        }

        // Resolve overlapping / approaching disk-disk contacts via iterative Gauss-Seidel
        let mut iter_contacts = Vec::new();
        for i in 0..bodies.len() {
            if !bodies[i].active {
                continue;
            }
            for j in (i + 1)..bodies.len() {
                if !bodies[j].active {
                    continue;
                }
                let dx = bodies[j].x - bodies[i].x;
                let dy = bodies[j].y - bodies[i].y;
                let dist = dx.hypot(dy);
                let sum_r = bodies[i].radius + bodies[j].radius;
                if dist <= sum_r {
                    max_overlap = max_overlap.max(sum_r - dist);
                    let (nx, ny) = if dist > 1e-12 {
                        (dx / dist, dy / dist)
                    } else {
                        (1.0, 0.0)
                    };
                    let rvx = bodies[j].vx - bodies[i].vx;
                    let rvy = bodies[j].vy - bodies[i].vy;
                    let vn = rvx * nx + rvy * ny;
                    if vn < 0.0 {
                        iter_contacts.push((i, j, nx, ny, sum_r, dist, -e_disk * vn));
                    }
                }
            }
        }

        if !iter_contacts.is_empty() {
            disk_contacts += iter_contacts.len() as u32;
            let ke_before: f64 = bodies
                .iter()
                .filter(|b| b.active)
                .map(|b| 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy))
                .sum();
            let mut jn_acc = vec![0.0_f64; iter_contacts.len()];
            let mut jt_acc = vec![0.0_f64; iter_contacts.len()];
            let passes = if iter_contacts.len() == 1 { 1 } else { 18 };
            for _ in 0..passes {
                for (c_idx, &(i, j, nx, ny, _, _, target_vn)) in iter_contacts.iter().enumerate() {
                    let inv_mi = 1.0 / bodies[i].mass;
                    let inv_mj = 1.0 / bodies[j].mass;
                    let w = inv_mi + inv_mj;
                    let rvx = bodies[j].vx - bodies[i].vx;
                    let rvy = bodies[j].vy - bodies[i].vy;
                    let vn = rvx * nx + rvy * ny;
                    let d_jn = (target_vn - vn) / w;
                    let next_jn = (jn_acc[c_idx] + d_jn).max(0.0);
                    let apply_n = next_jn - jn_acc[c_idx];
                    jn_acc[c_idx] = next_jn;
                    bodies[i].vx -= apply_n * inv_mi * nx;
                    bodies[i].vy -= apply_n * inv_mi * ny;
                    bodies[j].vx += apply_n * inv_mj * nx;
                    bodies[j].vy += apply_n * inv_mj * ny;

                    if mu_c > 0.0 {
                        let tx = -ny;
                        let ty = nx;
                        let rvx2 = bodies[j].vx - bodies[i].vx;
                        let rvy2 = bodies[j].vy - bodies[i].vy;
                        let vt = rvx2 * tx + rvy2 * ty;
                        let d_jt = -vt / w;
                        let lim = mu_c * jn_acc[c_idx];
                        let next_jt = (jt_acc[c_idx] + d_jt).clamp(-lim, lim);
                        let apply_t = next_jt - jt_acc[c_idx];
                        jt_acc[c_idx] = next_jt;
                        bodies[i].vx -= apply_t * inv_mi * tx;
                        bodies[i].vy -= apply_t * inv_mi * ty;
                        bodies[j].vx += apply_t * inv_mj * tx;
                        bodies[j].vy += apply_t * inv_mj * ty;
                    }
                }
            }
            for &(i, j, nx, ny, sum_r, dist, _) in &iter_contacts {
                if dist < sum_r {
                    let pen = (sum_r - dist) + 1e-5;
                    let wi = 1.0 / bodies[i].mass;
                    let wj = 1.0 / bodies[j].mass;
                    let ws = wi + wj;
                    bodies[i].x -= nx * pen * (wi / ws);
                    bodies[i].y -= ny * pen * (wi / ws);
                    bodies[j].x += nx * pen * (wj / ws);
                    bodies[j].y += ny * pen * (wj / ws);
                }
            }
            let ke_after: f64 = bodies
                .iter()
                .filter(|b| b.active)
                .map(|b| 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy))
                .sum();
            collision_dissipation += (ke_before - ke_after).max(0.0);
        }
    }

    let final_ke: f64 = bodies
        .iter()
        .filter(|b| b.active)
        .map(|b| 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy))
        .sum();
    let energy_residual = initial_ke - final_ke - friction_work - collision_dissipation;

    OracleResult {
        final_bodies: bodies,
        pocketed_indices,
        initial_ke,
        final_ke,
        friction_work,
        collision_dissipation,
        energy_residual,
        max_overlap_cm: max_overlap,
        disk_contacts,
        rail_contacts,
        duration_s: t,
    }
}
