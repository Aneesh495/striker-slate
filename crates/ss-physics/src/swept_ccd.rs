use ss_math::{Fixed, Vec2Fx};
use ss_rules::BoardSpec;

/// Analytic swept-disk vs inside curved corner fillet query for corner pocket jaws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CornerFilletHit {
    pub corner_index: u8,
    pub t: Fixed,
    pub inward_normal: Vec2Fx,
}

/// Queries whether a disk moving with `(pos, vel)` hits the quarter-circle wooden frame
/// boundary behind corner pocket `corner_index` within `[0, max_t]`.
pub fn query_corner_fillet_toi(
    spec: &BoardSpec,
    pos: Vec2Fx,
    vel: Vec2Fx,
    disk_radius: Fixed,
    max_t: Fixed,
) -> Option<CornerFilletHit> {
    let offset = spec.pocket_center_offset_cm.to_f64();
    let r_bound = (spec.corner_inner_radius_cm - disk_radius).to_f64().max(0.15);
    let corners = [
        (offset, offset, 1.0, 1.0),
        (-offset, offset, -1.0, 1.0),
        (-offset, -offset, -1.0, -1.0),
        (offset, -offset, 1.0, -1.0),
    ];

    let (px, py) = pos.to_f64_pair();
    let (vx, vy) = vel.to_f64_pair();
    let tmax = max_t.to_f64();
    let a = vx * vx + vy * vy;
    if a <= 1e-9 {
        return None;
    }

    let mut best: Option<CornerFilletHit> = None;
    for (idx, &(cx, cy, sx, sy)) in corners.iter().enumerate() {
        let dx = px - cx;
        let dy = py - cy;
        let b = 2.0 * (dx * vx + dy * vy);
        let c = dx * dx + dy * dy - r_bound * r_bound;
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            continue;
        }
        let sd = disc.sqrt();
        // Outward crossing from interior of quarter-circle to rim (`(-b + sd) / 2a`)
        let t_hit = (-b + sd) / (2.0 * a);
        if t_hit >= 0.0 && t_hit <= tmax {
            let hx = px + vx * t_hit;
            let hy = py + vy * t_hit;
            if (hx - cx) * sx >= 0.0 && (hy - cy) * sy >= 0.0 {
                let t_fx = Fixed::from_f64(t_hit);
                if best.map_or(true, |b_hit| t_fx < b_hit.t) {
                    let n = Vec2Fx::from_f64(cx - hx, cy - hy)
                        .normalized()
                        .unwrap_or(Vec2Fx::ZERO);
                    best = Some(CornerFilletHit {
                        corner_index: idx as u8,
                        t: t_fx,
                        inward_normal: n,
                    });
                }
            }
        }
    }
    best
}
