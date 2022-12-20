use ss_math::{solve_toi_disks_accelerated, Fixed, Vec2Fx};
use ss_rules::BoardSpec;

use crate::geometry::{pocket_capture_radius, pocket_centers, BoardBoundaryHit};

/// Earliest continuous TOI event discovered within a search window `[0, max_t]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToiEventKind {
    DiskDisk { a: usize, b: usize },
    Wall { body: usize, hit: BoardBoundaryHit },
    PocketCapture { body: usize, pocket_index: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToiCandidate {
    pub t: Fixed,
    pub kind: ToiEventKind,
}

/// Solves 1D quadratic `x0 + v0*t + 0.5*a*t^2 = target` for smallest `t in [0, max_t]`
/// where velocity is directed toward the boundary.
fn solve_1d_wall_toi(
    pos: f64,
    vel: f64,
    acc: f64,
    target: f64,
    moving_positive: bool,
    max_t: f64,
) -> Option<Fixed> {
    if moving_positive {
        if pos >= target - 1e-9 && vel > 0.0 {
            return Some(Fixed::ZERO);
        }
        if vel <= 0.0 {
            return None;
        }
    } else {
        if pos <= target + 1e-9 && vel < 0.0 {
            return Some(Fixed::ZERO);
        }
        if vel >= 0.0 {
            return None;
        }
    }
    let a = 0.5 * acc;
    let b = vel;
    let c = pos - target;
    let t = if a.abs() < 1e-12 {
        -c / b
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let sd = disc.sqrt();
        let t1 = (-b - sd) / (2.0 * a);
        let t2 = (-b + sd) / (2.0 * a);
        let mut best = f64::INFINITY;
        if t1 >= 0.0 && t1 <= max_t {
            best = best.min(t1);
        }
        if t2 >= 0.0 && t2 <= max_t {
            best = best.min(t2);
        }
        best
    };
    if t.is_finite() && t >= 0.0 && t <= max_t {
        Some(Fixed::from_f64(t))
    } else {
        None
    }
}

/// Queries earliest TOI for a moving body hitting straight board rails (`|x| = H - r` or `|y| = H - r`)
/// outside the corner pocket cutouts, plus pocket capture events.
pub fn query_boundary_and_pocket_toi(
    spec: &BoardSpec,
    body_idx: usize,
    pos: Vec2Fx,
    vel: Vec2Fx,
    acc: Vec2Fx,
    radius: Fixed,
    max_t: Fixed,
) -> Option<ToiCandidate> {
    let mut best: Option<ToiCandidate> = None;
    let mut consider = |t: Fixed, kind: ToiEventKind| {
        if best.map_or(true, |b| t < b.t) {
            best = Some(ToiCandidate { t, kind });
        }
    };

    let tmax = max_t.to_f64();
    let px = pos.x.to_f64();
    let py = pos.y.to_f64();
    let vx = vel.x.to_f64();
    let vy = vel.y.to_f64();
    let ax = acc.x.to_f64();
    let ay = acc.y.to_f64();
    let r = radius.to_f64();
    let limit = spec.half_board_cm.to_f64() - r;
    let corner_cut = spec.pocket_center_offset_cm.to_f64();

    // Check straight rails only where contact point lies outside corner arc cutoff
    if vx > 0.0 {
        if let Some(t) = solve_1d_wall_toi(px, vx, ax, limit, true, tmax) {
            let tf = t.to_f64();
            let y_hit = py + vy * tf + 0.5 * ay * tf * tf;
            if y_hit.abs() <= corner_cut {
                consider(t, ToiEventKind::Wall { body: body_idx, hit: BoardBoundaryHit::EastWall });
            }
        }
    } else if vx < 0.0 {
        if let Some(t) = solve_1d_wall_toi(px, vx, ax, -limit, false, tmax) {
            let tf = t.to_f64();
            let y_hit = py + vy * tf + 0.5 * ay * tf * tf;
            if y_hit.abs() <= corner_cut {
                consider(t, ToiEventKind::Wall { body: body_idx, hit: BoardBoundaryHit::WestWall });
            }
        }
    }

    if vy > 0.0 {
        if let Some(t) = solve_1d_wall_toi(py, vy, ay, limit, true, tmax) {
            let tf = t.to_f64();
            let x_hit = px + vx * tf + 0.5 * ax * tf * tf;
            if x_hit.abs() <= corner_cut {
                consider(t, ToiEventKind::Wall { body: body_idx, hit: BoardBoundaryHit::NorthWall });
            }
        }
    } else if vy < 0.0 {
        if let Some(t) = solve_1d_wall_toi(py, vy, ay, -limit, false, tmax) {
            let tf = t.to_f64();
            let x_hit = px + vx * tf + 0.5 * ax * tf * tf;
            if x_hit.abs() <= corner_cut {
                consider(t, ToiEventKind::Wall { body: body_idx, hit: BoardBoundaryHit::SouthWall });
            }
        }
    }

    // Check pocket capture entry against each corner pocket circle
    let r_cap = pocket_capture_radius(spec, radius);
    let centers = pocket_centers(spec);
    for (p_idx, p_center) in centers.into_iter().enumerate() {
        if let Some(root) = solve_toi_disks_accelerated(
            pos,
            vel,
            acc,
            p_center,
            Vec2Fx::ZERO,
            Vec2Fx::ZERO,
            r_cap,
            max_t,
        ) {
            consider(
                root.t,
                ToiEventKind::PocketCapture {
                    body: body_idx,
                    pocket_index: p_idx as u8,
                },
            );
        }
    }

    // Check corner arc rebound only if center is inside outer corner quadrant beyond corner_cut
    // (acts as safety wall behind pockets if capture radius wasn't triggered).
    for (c_idx, c_center) in centers.into_iter().enumerate() {
        let sign_x = if c_center.x > Fixed::ZERO { 1.0 } else { -1.0 };
        let sign_y = if c_center.y > Fixed::ZERO { 1.0 } else { -1.0 };
        let cx = c_center.x.to_f64();
        let cy = c_center.y.to_f64();
        let r_corner_bound = (spec.corner_inner_radius_cm - radius).to_f64().max(0.2);
        // Quick directional filter: moving further into corner quadrant
        if (px * sign_x > corner_cut - r - 1.0 && vx * sign_x > 0.0)
            || (py * sign_y > corner_cut - r - 1.0 && vy * sign_y > 0.0)
        {
            // Check crossing outer corner boundary |x|>corner_cut && |y|>corner_cut outside r_corner_bound
            let dx = px - cx;
            let dy = py - cy;
            if dx * sign_x >= 0.0 && dy * sign_y >= 0.0 {
                let d_now = (dx * dx + dy * dy).sqrt();
                if d_now > r_corner_bound && d_now < r_corner_bound + 4.0 {
                    // Already past corner wall; treat as immediate corner bounce if moving outward
                    let outward = dx * vx + dy * vy > 0.0;
                    if outward {
                        consider(
                            Fixed::ZERO,
                            ToiEventKind::Wall {
                                body: body_idx,
                                hit: BoardBoundaryHit::CornerArc { corner_index: c_idx as u8 },
                            },
                        );
                    }
                }
            }
        }
    }

    best
}

/// Queries earliest disk-disk TOI between body `i` and body `j` in `[0, max_t]`.
pub fn query_disk_pair_toi(
    i: usize,
    pi: Vec2Fx,
    vi: Vec2Fx,
    ai: Vec2Fx,
    ri: Fixed,
    j: usize,
    pj: Vec2Fx,
    vj: Vec2Fx,
    aj: Vec2Fx,
    rj: Fixed,
    max_t: Fixed,
) -> Option<ToiCandidate> {
    if vi == Vec2Fx::ZERO && vj == Vec2Fx::ZERO {
        return None;
    }
    let sum_r = ri + rj;
    solve_toi_disks_accelerated(pi, vi, ai, pj, vj, aj, sum_r, max_t).map(|root| ToiCandidate {
        t: root.t,
        kind: ToiEventKind::DiskDisk { a: i, b: j },
    })
}
