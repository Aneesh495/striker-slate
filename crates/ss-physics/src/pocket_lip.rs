use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_rules::BoardSpec;

use crate::geometry::pocket_centers;

/// Classification of a disk's interaction with a corner pocket rim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PocketRimOutcome {
    CleanDrop { pocket_index: u8 },
    JawDeflection { pocket_index: u8 },
    ClearOfPocket,
}

/// Evaluates whether a disk near a corner pocket cleanly drops in or grazes
/// the bevel rim based on radial entry depth and tangential grazing speed.
pub fn evaluate_pocket_rim_interaction(
    spec: &BoardSpec,
    pos: Vec2Fx,
    vel: Vec2Fx,
    body_radius_cm: f64,
) -> (PocketRimOutcome, Option<Vec2Fx>) {
    let p_rad = spec.pocket_radius_cm.to_f64();
    let r_cap = p_rad - 0.08 * body_radius_cm;
    let r_lip_outer = p_rad + 0.14 * body_radius_cm;
    let (px, py) = pos.to_f64_pair();
    let (vx, vy) = vel.to_f64_pair();
    let speed = vx.hypot(vy);

    for (idx, center) in pocket_centers(spec).into_iter().enumerate() {
        let (cx, cy) = center.to_f64_pair();
        let dx = px - cx;
        let dy = py - cy;
        let d = dx.hypot(dy);
        if d <= r_cap {
            return (
                PocketRimOutcome::CleanDrop {
                    pocket_index: idx as u8,
                },
                None,
            );
        }
        if d <= r_lip_outer && d > 1e-6 && speed > 1.0 {
            // Radial inward fraction: slow edge grazes tip inward; fast shallow grazes rattle slightly
            let nx = -dx / d;
            let ny = -dy / d;
            let v_in = vx * nx + vy * ny;
            if v_in > 0.25 * speed && speed < 260.0 {
                let pull = 0.06 * speed;
                let nv = Vec2Fx::from_f64(vx + nx * pull, vy + ny * pull);
                return (
                    PocketRimOutcome::JawDeflection {
                        pocket_index: idx as u8,
                    },
                    Some(nv),
                );
            }
        }
    }
    (PocketRimOutcome::ClearOfPocket, None)
}
