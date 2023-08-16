use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_rules::BoardSpec;

/// Wooden corner pocket jaw fillet geometry guarding the transition from straight
/// inner rails (`+-half_board_cm`) into each circular corner pocket well.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CornerJawContact {
    pub pocket_index: u8,
    pub jaw_corner: u8,
    pub contact_point_cm: (f64, f64),
    pub inward_normal: (f64, f64),
    pub penetration_cm: f64,
}

/// Evaluates whether disk center `(x, y)` with `disk_radius_cm` contacts any of the
/// 8 rounded wooden jaw fillets flanking the 4 corner pockets of an ICF frame.
pub fn detect_pocket_jaw_fillet_contact(
    spec: &BoardSpec,
    pos: Vec2Fx,
    disk_radius_cm: f64,
) -> Option<CornerJawContact> {
    let half = spec.half_board_cm.to_f64();
    let p_off = spec.pocket_center_offset_cm.to_f64();
    let p_rad = spec.pocket_radius_cm.to_f64();
    let fillet_r = 0.35_f64; // 3.5 mm hardwood bevel radius
    let (px, py) = pos.to_f64_pair();

    let signs = [(1.0_f64, 1.0_f64), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    // Two jaw arcs sit along the x=+-half wall mouth and y=+-half wall mouth of each corner well
    for (p_idx, &(sx, sy)) in signs.iter().enumerate() {
        let cx = sx * p_off;
        let cy = sy * p_off;
        let jaw_pts = [
            // Horizontal jaw lip sitting near wall y = sy * half
            (cx - sx * (p_rad + fillet_r), sy * (half + fillet_r)),
            // Vertical jaw lip sitting near wall x = sx * half
            (sx * (half + fillet_r), cy - sy * (p_rad + fillet_r)),
        ];

        for (j_idx, &(jx, jy)) in jaw_pts.iter().enumerate() {
            let dx = px - jx;
            let dy = py - jy;
            let dist = dx.hypot(dy);
            let sum_r = disk_radius_cm + fillet_r;
            if dist < sum_r && dist > 1e-9 {
                return Some(CornerJawContact {
                    pocket_index: p_idx as u8,
                    jaw_corner: j_idx as u8,
                    contact_point_cm: (jx, jy),
                    inward_normal: (dx / dist, dy / dist),
                    penetration_cm: sum_r - dist,
                });
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_jaw_fillet_detects_grazing_lip_contact_with_valid_normal() {
        let spec = BoardSpec::icf_standard();
        let half = spec.half_board_cm.to_f64();
        let p_off = spec.pocket_center_offset_cm.to_f64();
        let p_rad = spec.pocket_radius_cm.to_f64();
        let fillet_r = 0.35;
        let jx = p_off - (p_rad + fillet_r);
        let jy = half + fillet_r;
        // Place striker touching below the horizontal jaw lip
        let hit = detect_pocket_jaw_fillet_contact(
            &spec,
            Vec2Fx::from_f64(jx, jy - 2.30),
            spec.striker_radius_cm.to_f64(),
        )
        .unwrap();
        assert_eq!(hit.pocket_index, 0);
        assert!(hit.penetration_cm > 0.0);
        assert!(hit.inward_normal.1 < 0.0);
    }
}
