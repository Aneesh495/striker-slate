use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_rules::BoardSpec;

use crate::geometry::pocket_centers;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PocketLipContact {
    pub pocket_index: u8,
    pub captured: bool,
    pub deflected_vel: Option<Vec2Fx>,
    pub radial_margin_cm: f64,
    pub impact_angle_deg: f64,
}

/// Evaluates continuous bevel-edge pocket geometry:
/// - Inside `pocket_radius - 0.12 * disk_radius`: deterministic clean capture
/// - In bevel transition zone `[pocket_radius - 0.12*r, pocket_radius + 0.15*r]`:
///   models steep-entry lip drop vs shallow-grazing hardwood jaw bounce
pub fn evaluate_bevel_pocket_transition(
    spec: &BoardSpec,
    pos: Vec2Fx,
    vel: Vec2Fx,
    disk_radius_cm: f64,
    rim_restitution: f64,
) -> Option<PocketLipContact> {
    let r_p = spec.pocket_radius_cm.to_f64();
    let r_drop = r_p - 0.12 * disk_radius_cm;
    let r_rim = r_p + 0.15 * disk_radius_cm;
    let (px, py) = pos.to_f64_pair();
    let (vx, vy) = vel.to_f64_pair();
    let speed = vx.hypot(vy);

    for (idx, center) in pocket_centers(spec).into_iter().enumerate() {
        let (cx, cy) = center.to_f64_pair();
        let dx = px - cx;
        let dy = py - cy;
        let d = dx.hypot(dy);
        if d > r_rim {
            continue;
        }
        if d <= r_drop {
            return Some(PocketLipContact {
                pocket_index: idx as u8,
                captured: true,
                deflected_vel: None,
                radial_margin_cm: r_drop - d,
                impact_angle_deg: 0.0,
            });
        }

        if d < 1e-6 || speed < 1e-4 {
            return Some(PocketLipContact {
                pocket_index: idx as u8,
                captured: d <= r_p,
                deflected_vel: None,
                radial_margin_cm: r_p - d,
                impact_angle_deg: 90.0,
            });
        }

        // Inward unit normal from rim toward pocket center
        let nx = -dx / d;
        let ny = -dy / d;
        let vn = vx * nx + vy * ny;
        let vt_x = vx - vn * nx;
        let vt_y = vy - vn * ny;
        let cos_inc = (vn / speed).clamp(-1.0, 1.0);
        let angle_deg = cos_inc.acos().to_degrees();

        // Steep inward approach below fast bounce threshold falls down the pocket bevel
        if vn > 0.38 * speed && speed < 340.0 {
            let tipped = Vec2Fx::from_f64(vx + nx * (0.14 * speed), vy + ny * (0.14 * speed));
            return Some(PocketLipContact {
                pocket_index: idx as u8,
                captured: d <= r_p + 0.04 * disk_radius_cm,
                deflected_vel: Some(tipped),
                radial_margin_cm: r_p - d,
                impact_angle_deg: angle_deg,
            });
        }

        // Fast shallow clip off the corner jaw reflects outward along outward radial normal
        if vn > 0.0 {
            let rx = vt_x - vn * rim_restitution * nx;
            let ry = vt_y - vn * rim_restitution * ny;
            return Some(PocketLipContact {
                pocket_index: idx as u8,
                captured: false,
                deflected_vel: Some(Vec2Fx::from_f64(rx, ry)),
                radial_margin_cm: r_p - d,
                impact_angle_deg: angle_deg,
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bevel_pocket_distinguishes_clean_drop_and_fast_lip_bounce() {
        let spec = BoardSpec::icf_standard();
        let center = pocket_centers(&spec)[0];
        let (cx, cy) = center.to_f64_pair();

        // Dead-center entry
        let drop = evaluate_bevel_pocket_transition(
            &spec,
            Vec2Fx::from_f64(cx - 0.5, cy - 0.5),
            Vec2Fx::from_f64(60.0, 60.0),
            1.55,
            0.78,
        )
        .unwrap();
        assert!(drop.captured);

        // Shallow high-speed graze on outer pocket jaw
        let rim = evaluate_bevel_pocket_transition(
            &spec,
            Vec2Fx::from_f64(cx - 2.38, cy - 0.1),
            Vec2Fx::from_f64(90.0, 410.0),
            1.55,
            0.78,
        )
        .unwrap();
        assert!(!rim.captured);
        assert!(rim.deflected_vel.is_some());
    }
}
