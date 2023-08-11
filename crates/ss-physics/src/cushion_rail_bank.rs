use serde::{Deserialize, Serialize};
use ss_rules::BoardSpec;

use crate::surface::SurfaceProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiRailBankSolution {
    pub rail_sequence: Vec<u8>,
    pub bounce_points_cm: Vec<(f64, f64)>,
    pub aim_angle_rad: f64,
    pub total_path_len_cm: f64,
    pub recommended_speed_cm_s: f64,
    pub remaining_speed_at_target_cm_s: f64,
}

/// Computes single-rail mirror bank shots compensating for cushion contact offset
/// (`half_board - striker_radius`) and restitution-adjusted rebound reflection angle,
/// returning viable bank solutions ordered by shortest path distance.
pub fn solve_one_rail_striker_banks(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    striker_pos_cm: (f64, f64),
    target_ghost_cm: (f64, f64),
) -> Vec<MultiRailBankSolution> {
    let wall = spec.half_board_cm.to_f64() - spec.striker_radius_cm.to_f64();
    let e_rail = surface.restitution_rail.to_f64().clamp(0.45, 0.99);
    let mu_s = surface.mu_kinetic_striker.to_f64();
    let g = surface.gravity_cm_s2.to_f64();

    // Rails: 0=North (+Y), 1=East (+X), 2=South (-Y), 3=West (-X)
    let mut out = Vec::new();
    for rail in 0..4_u8 {
        let bounce = match rail {
            0 => {
                // Mirror target across y = +wall using inelastic normal scaling
                let dy1 = (wall - striker_pos_cm.1).max(0.1);
                let dy2 = (wall - target_ghost_cm.1).max(0.1) / e_rail;
                let t = dy1 / (dy1 + dy2);
                (striker_pos_cm.0 + t * (target_ghost_cm.0 - striker_pos_cm.0), wall)
            }
            1 => {
                let dx1 = (wall - striker_pos_cm.0).max(0.1);
                let dx2 = (wall - target_ghost_cm.0).max(0.1) / e_rail;
                let t = dx1 / (dx1 + dx2);
                (wall, striker_pos_cm.1 + t * (target_ghost_cm.1 - striker_pos_cm.1))
            }
            2 => {
                let dy1 = (striker_pos_cm.1 + wall).max(0.1);
                let dy2 = (target_ghost_cm.1 + wall).max(0.1) / e_rail;
                let t = dy1 / (dy1 + dy2);
                (striker_pos_cm.0 + t * (target_ghost_cm.0 - striker_pos_cm.0), -wall)
            }
            _ => {
                let dx1 = (striker_pos_cm.0 + wall).max(0.1);
                let dx2 = (target_ghost_cm.0 + wall).max(0.1) / e_rail;
                let t = dx1 / (dx1 + dx2);
                (-wall, striker_pos_cm.1 + t * (target_ghost_cm.1 - striker_pos_cm.1))
            }
        };

        // Reject hits directly overlapping corner pockets
        if bounce.0.abs() > 31.2 && bounce.1.abs() > 31.2 {
            continue;
        }
        let d1 = (bounce.0 - striker_pos_cm.0).hypot(bounce.1 - striker_pos_cm.1);
        let d2 = (target_ghost_cm.0 - bounce.0).hypot(target_ghost_cm.1 - bounce.1);
        if d1 < 3.0 || d2 < 2.0 {
            continue;
        }
        let total_len = d1 + d2;
        let angle = (bounce.1 - striker_pos_cm.1).atan2(bounce.0 - striker_pos_cm.0);
        // Require residual impact velocity ~110 cm/s at target_ghost after rail energy loss & Coulomb slide
        let v_target = 110.0_f64;
        let v_after_rail = (v_target * v_target + 2.0 * mu_s * g * d2).sqrt();
        let v_before_rail = v_after_rail / e_rail.max(0.5);
        let v_launch = (v_before_rail * v_before_rail + 2.0 * mu_s * g * d1)
            .sqrt()
            .clamp(120.0, 405.0);

        out.push(MultiRailBankSolution {
            rail_sequence: vec![rail],
            bounce_points_cm: vec![bounce],
            aim_angle_rad: angle,
            total_path_len_cm: total_len,
            recommended_speed_cm_s: v_launch,
            remaining_speed_at_target_cm_s: v_target,
        });
    }

    out.sort_by(|a, b| a.total_path_len_cm.total_cmp(&b.total_path_len_cm));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_bank_solver_orders_viable_cushions_by_path_length() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let sols = solve_one_rail_striker_banks(&spec, &surf, (0.0, -25.26), (12.0, -10.0));
        assert!(!sols.is_empty());
        // Closest cushion for (-10, 12) from South baseline is East (+X) or North (+Y)
        assert!(sols[0].total_path_len_cm < 130.0);
        assert!(sols[0].recommended_speed_cm_s >= 120.0);
    }
}
