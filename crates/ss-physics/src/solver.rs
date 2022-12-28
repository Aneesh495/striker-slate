use ss_math::Vec2Fx;
use ss_rules::BoardSpec;

use crate::engine::PhysicsBody;
use crate::geometry::{boundary_inward_normal, BoardBoundaryHit};
use crate::surface::SurfaceProfile;

/// Resolves a single boundary wall or corner bounce and returns kinetic energy dissipated.
pub fn resolve_wall_impulse(
    body: &mut PhysicsBody,
    spec: &BoardSpec,
    profile: &SurfaceProfile,
    hit: BoardBoundaryHit,
) -> f64 {
    let n = boundary_inward_normal(spec, body.pos, hit).to_f64_pair();
    let v = body.vel.to_f64_pair();
    let vn = v.0 * n.0 + v.1 * n.1;
    if vn >= 0.0 {
        // Push gently out of wall overlap if needed
        clamp_body_inside_walls(body, spec);
        return 0.0;
    }

    let e = profile.restitution_rail.to_f64();
    let mu_c = profile.contact_friction_mu.to_f64();
    let m = body.mass_g.to_f64();

    let ke_before = 0.5 * m * (v.0 * v.0 + v.1 * v.1);

    // Normal impulse
    let jn = -(1.0 + e) * vn;
    let mut vx = v.0 + jn * n.0;
    let mut vy = v.1 + jn * n.1;

    // Tangential Coulomb friction impulse during rail contact
    let tx = -n.1;
    let ty = n.0;
    let vt = vx * tx + vy * ty;
    if vt.abs() > 1e-12 && mu_c > 0.0 {
        let jt_max = mu_c * jn.abs();
        let jt = (-vt).clamp(-jt_max, jt_max);
        vx += jt * tx;
        vy += jt * ty;
    }

    body.vel = Vec2Fx::from_f64(vx, vy);
    clamp_body_inside_walls(body, spec);
    let ke_after = 0.5 * m * (vx * vx + vy * vy);
    (ke_before - ke_after).max(0.0)
}

fn clamp_body_inside_walls(body: &mut PhysicsBody, spec: &BoardSpec) {
    let limit = (spec.half_board_cm - body.radius).to_f64();
    let corner_cut = spec.pocket_center_offset_cm.to_f64();
    let (mut x, mut y) = body.pos.to_f64_pair();
    if y.abs() <= corner_cut {
        x = x.clamp(-limit, limit);
    }
    if x.abs() <= corner_cut {
        y = y.clamp(-limit, limit);
    }
    body.pos = Vec2Fx::from_f64(x, y);
}

/// Resolves simultaneous contact clusters among active disks using Projected Gauss-Seidel (PGS)
/// iterative impulses so stacked racks (e.g. 19-coin break) transfer shock waves symmetrically
/// without tunneling or energy blowup.
pub fn resolve_disk_contact_cluster(
    bodies: &mut [PhysicsBody],
    seed_a: usize,
    seed_b: usize,
    profile: &SurfaceProfile,
) -> (u32, f64) {
    let n = bodies.len();
    // Collect active contact pairs within tight physical contact tolerance (20 microns)
    let touch_tol = 0.002_f64;
    let mut visited = vec![false; n];
    let mut queue = vec![seed_a, seed_b];
    visited[seed_a] = true;
    visited[seed_b] = true;
    let mut cluster = Vec::new();

    let mut head = 0;
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        cluster.push(u);
        if !bodies[u].active {
            continue;
        }
        let pu = bodies[u].pos.to_f64_pair();
        let ru = bodies[u].radius.to_f64();
        for v in 0..n {
            if visited[v] || !bodies[v].active {
                continue;
            }
            let pv = bodies[v].pos.to_f64_pair();
            let rv = bodies[v].radius.to_f64();
            let dx = pv.0 - pu.0;
            let dy = pv.1 - pu.1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= ru + rv + touch_tol {
                visited[v] = true;
                queue.push(v);
            }
        }
    }

    let mut contacts: Vec<(usize, usize, f64, f64, f64, f64)> = Vec::new();
    for ii in 0..cluster.len() {
        for jj in (ii + 1)..cluster.len() {
            let a = cluster[ii];
            let b = cluster[jj];
            if !bodies[a].active || !bodies[b].active {
                continue;
            }
            let pa = bodies[a].pos.to_f64_pair();
            let pb = bodies[b].pos.to_f64_pair();
            let dx = pb.0 - pa.0;
            let dy = pb.1 - pa.1;
            let dist = (dx * dx + dy * dy).sqrt();
            let sum_r = bodies[a].radius.to_f64() + bodies[b].radius.to_f64();
            if dist <= sum_r + touch_tol {
                let (nx, ny) = if dist > 1e-12 {
                    (dx / dist, dy / dist)
                } else {
                    (1.0, 0.0)
                };
                contacts.push((a, b, nx, ny, sum_r, dist));
            }
        }
    }

    if contacts.is_empty() {
        return (0, 0.0);
    }

    let mut vel_f: Vec<(f64, f64)> = bodies.iter().map(|b| b.vel.to_f64_pair()).collect();
    let inv_m: Vec<f64> = bodies
        .iter()
        .map(|b| {
            let m = b.mass_g.to_f64();
            if m > 0.0 { 1.0 / m } else { 0.0 }
        })
        .collect();

    let ke_before: f64 = cluster
        .iter()
        .map(|&idx| {
            let m = bodies[idx].mass_g.to_f64();
            let v = vel_f[idx];
            0.5 * m * (v.0 * v.0 + v.1 * v.1)
        })
        .sum();

    let e = profile.restitution_disk.to_f64();
    let mu_c = profile.contact_friction_mu.to_f64();
    let run_pgs = |restitution: f64, initial_v: &[(f64, f64)]| -> Vec<(f64, f64)> {
        let mut v = initial_v.to_vec();
        let mut jn_acc = vec![0.0_f64; contacts.len()];
        let mut jt_acc = vec![0.0_f64; contacts.len()];
        let target_vn: Vec<f64> = contacts
            .iter()
            .map(|&(a, b, nx, ny, _, _)| {
                let rvx = v[b].0 - v[a].0;
                let rvy = v[b].1 - v[a].1;
                let vn = rvx * nx + rvy * ny;
                if vn < -1e-6 { -restitution * vn } else { 0.0 }
            })
            .collect();
        let iterations = if contacts.len() == 1 { 1 } else { 24 };
        for _ in 0..iterations {
            for (c_idx, &(a, b, nx, ny, _, _)) in contacts.iter().enumerate() {
                let w_sum = inv_m[a] + inv_m[b];
                if w_sum <= 0.0 {
                    continue;
                }
                let rvx = v[b].0 - v[a].0;
                let rvy = v[b].1 - v[a].1;
                let vn = rvx * nx + rvy * ny;

                let d_jn = (target_vn[c_idx] - vn) / w_sum;
                let old_jn = jn_acc[c_idx];
                let new_jn = (old_jn + d_jn).max(0.0);
                let applied_jn = new_jn - old_jn;
                jn_acc[c_idx] = new_jn;

                v[a].0 -= applied_jn * inv_m[a] * nx;
                v[a].1 -= applied_jn * inv_m[a] * ny;
                v[b].0 += applied_jn * inv_m[b] * nx;
                v[b].1 += applied_jn * inv_m[b] * ny;

                if mu_c > 0.0 {
                    let tx = -ny;
                    let ty = nx;
                    let rvx2 = v[b].0 - v[a].0;
                    let rvy2 = v[b].1 - v[a].1;
                    let vt = rvx2 * tx + rvy2 * ty;
                    let d_jt = -vt / w_sum;
                    let limit = mu_c * jn_acc[c_idx];
                    let old_jt = jt_acc[c_idx];
                    let new_jt = (old_jt + d_jt).clamp(-limit, limit);
                    let applied_jt = new_jt - old_jt;
                    jt_acc[c_idx] = new_jt;

                    v[a].0 -= applied_jt * inv_m[a] * tx;
                    v[a].1 -= applied_jt * inv_m[a] * ty;
                    v[b].0 += applied_jt * inv_m[b] * tx;
                    v[b].1 += applied_jt * inv_m[b] * ty;
                }
            }
        }
        v
    };

    let v_elastic = run_pgs(e, &vel_f);
    let cluster_ke = |v: &[(f64, f64)]| -> f64 {
        cluster
            .iter()
            .map(|&idx| {
                let m = bodies[idx].mass_g.to_f64();
                0.5 * m * (v[idx].0 * v[idx].0 + v[idx].1 * v[idx].1)
            })
            .sum()
    };

    let ke_elastic = cluster_ke(&v_elastic);
    if ke_elastic <= ke_before + 1e-9 || contacts.len() == 1 {
        vel_f = v_elastic;
    } else {
        // Thermodynamic passivity projection: blend from inelastic (e=0) toward elastic
        let v_inelastic = run_pgs(0.0, &vel_f);
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        for _ in 0..32 {
            let mid = 0.5 * (lo + hi);
            let mut ke_mid = 0.0;
            for &idx in &cluster {
                let m = bodies[idx].mass_g.to_f64();
                let vx = v_inelastic[idx].0 * (1.0 - mid) + v_elastic[idx].0 * mid;
                let vy = v_inelastic[idx].1 * (1.0 - mid) + v_elastic[idx].1 * mid;
                ke_mid += 0.5 * m * (vx * vx + vy * vy);
            }
            if ke_mid <= ke_before {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for &idx in &cluster {
            vel_f[idx].0 = v_inelastic[idx].0 * (1.0 - lo) + v_elastic[idx].0 * lo;
            vel_f[idx].1 = v_inelastic[idx].1 * (1.0 - lo) + v_elastic[idx].1 * lo;
        }
    }

    // Minimal positional separation only if bodies slightly overlapped
    for &(a, b, nx, ny, sum_r, dist) in &contacts {
        if dist < sum_r {
            let pen = (sum_r - dist) + 1e-4;
            let w_sum = inv_m[a] + inv_m[b];
            if w_sum > 0.0 {
                let pa = bodies[a].pos.to_f64_pair();
                let pb = bodies[b].pos.to_f64_pair();
                let wa = inv_m[a] / w_sum;
                let wb = inv_m[b] / w_sum;
                bodies[a].pos = Vec2Fx::from_f64(pa.0 - nx * pen * wa, pa.1 - ny * pen * wa);
                bodies[b].pos = Vec2Fx::from_f64(pb.0 + nx * pen * wb, pb.1 + ny * pen * wb);
            }
        }
    }

    let mut ke_after = 0.0_f64;
    for &idx in &cluster {
        let m = bodies[idx].mass_g.to_f64();
        let v = vel_f[idx];
        ke_after += 0.5 * m * (v.0 * v.0 + v.1 * v.1);
        bodies[idx].vel = Vec2Fx::from_f64(v.0, v.1);
    }

    let dissipated = (ke_before - ke_after).max(0.0);
    (contacts.len() as u32, dissipated)
}
