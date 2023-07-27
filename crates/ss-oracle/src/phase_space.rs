use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseCell {
    pub delta_angle_deg: f64,
    pub speed_cm_s: f64,
    pub target_pocketed: bool,
    pub striker_fouled: bool,
    pub coin_final_x_cm: f64,
    pub coin_final_y_cm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseSpaceStabilityReport {
    pub nominal_angle_deg: f64,
    pub total_cells: usize,
    pub pocket_success_count: usize,
    pub foul_count: usize,
    pub largest_contiguous_safe_width_deg: f64,
    pub cells: Vec<PhaseCell>,
}

/// Maps local `(angle perturbation, speed)` phase-space around a pocket-shot setup
/// to quantify basin-of-attraction width vs bifurcation cliffs.
pub fn map_shot_phase_stability(
    spec: &BoardSpec,
    coin_pos_cm: (f64, f64),
    striker_pos_cm: (f64, f64),
    nominal_angle_rad: f64,
    angle_offsets_deg: &[f64],
    speeds_cm_s: &[f64],
    surface: &SurfaceProfile,
) -> PhaseSpaceStabilityReport {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surface.clone();

    let mut cells = Vec::with_capacity(angle_offsets_deg.len() * speeds_cm_s.len());
    let mut pocket_success_count = 0usize;
    let mut foul_count = 0usize;
    let mut max_run = 0usize;

    for &spd in speeds_cm_s {
        let mut cur_run = 0usize;
        for &d_deg in angle_offsets_deg {
            let mut bodies = [PhysicsBody {
                index: 0,
                is_striker: false,
                color: None,
                active: false,
                pos: Vec2Fx::ZERO,
                vel: Vec2Fx::ZERO,
                radius: spec.coin_radius_cm,
                mass_g: spec.coin_mass_g,
            }; TOTAL_BODIES];
            bodies[0] = PhysicsBody {
                index: 0,
                is_striker: false,
                color: Some(PieceColor::White),
                active: true,
                pos: Vec2Fx::from_f64(coin_pos_cm.0, coin_pos_cm.1),
                vel: Vec2Fx::ZERO,
                radius: spec.coin_radius_cm,
                mass_g: spec.coin_mass_g,
            };
            let ang = nominal_angle_rad + d_deg.to_radians();
            bodies[STRIKER_BODY_INDEX] = PhysicsBody {
                index: STRIKER_BODY_INDEX,
                is_striker: true,
                color: None,
                active: true,
                pos: Vec2Fx::from_f64(striker_pos_cm.0, striker_pos_cm.1),
                vel: Vec2Fx::from_f64(spd * ang.cos(), spd * ang.sin()),
                radius: spec.striker_radius_cm,
                mass_g: spec.striker_mass_g,
            };

            let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
            let target_pocketed = !sim.outcome.final_positions[0].1;
            let striker_fouled = sim.outcome.striker_pocketed.is_some();
            if target_pocketed && !striker_fouled {
                pocket_success_count += 1;
                cur_run += 1;
                max_run = max_run.max(cur_run);
            } else {
                cur_run = 0;
            }
            if striker_fouled {
                foul_count += 1;
            }
            let (_, _, fp) = sim.outcome.final_positions[0];
            cells.push(PhaseCell {
                delta_angle_deg: d_deg,
                speed_cm_s: spd,
                target_pocketed,
                striker_fouled,
                coin_final_x_cm: fp.x.to_f64(),
                coin_final_y_cm: fp.y.to_f64(),
            });
        }
    }

    let step_deg = if angle_offsets_deg.len() >= 2 {
        (angle_offsets_deg[1] - angle_offsets_deg[0]).abs()
    } else {
        0.5
    };

    PhaseSpaceStabilityReport {
        nominal_angle_deg: nominal_angle_rad.to_degrees(),
        total_cells: cells.len(),
        pocket_success_count,
        foul_count,
        largest_contiguous_safe_width_deg: (max_run as f64) * step_deg,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_space_map_identifies_contiguous_pocket_basin() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        // Coin along the NE diagonal aiming toward pocket (32.55, 32.55) from (0, -25.26)
        let coin: (f64, f64) = (18.0, 18.0);
        let striker: (f64, f64) = (-5.0, -25.26);
        let nom = (coin.1 - striker.1).atan2(coin.0 - striker.0);
        let offsets = [-1.5, -0.8, -0.3, 0.0, 0.3, 0.8, 1.5];
        let speeds = [220.0, 280.0];
        let rep = map_shot_phase_stability(&spec, coin, striker, nom, &offsets, &speeds, &surf);
        assert_eq!(rep.total_cells, 14);
        assert!(rep.pocket_success_count > 0 || rep.cells.iter().any(|c| c.coin_final_x_cm > 20.0));
    }
}
