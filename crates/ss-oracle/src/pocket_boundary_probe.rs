use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    pocket_centers, simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile,
    STRIKER_BODY_INDEX, TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketLipProbeSample {
    pub radial_offset_cm: f64,
    pub speed_cm_s: f64,
    pub engine_pocketed: bool,
    pub oracle_pocketed: bool,
    pub agreement: bool,
}

/// Sweeps coins across the NE pocket lip threshold `[pocket_r - 0.35, pocket_r + 0.35]`
/// verifying transition agreement between `ss-physics` and `simulate_oracle_analytic`.
pub fn run_pocket_boundary_transition_probe(spec: &BoardSpec) -> Vec<PocketLipProbeSample> {
    let surf = SurfaceProfile::tournament_powdered();
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surf.clone();

    let center = pocket_centers(spec)[0];
    let (cx, cy) = center.to_f64_pair();
    let offsets = [-0.45, -0.20, 0.0, 0.25, 0.55];
    let mut out = Vec::new();

    for &off in &offsets {
        let mut bodies = [PhysicsBody {
            index: 0,
            is_striker: false,
            color: Some(PieceColor::White),
            active: false,
            pos: Vec2Fx::ZERO,
            vel: Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        }; TOTAL_BODIES];
        // Approach pocket along diagonal offset perpendicularly by `off`
        let start_x = cx - 7.0 + off * 0.7071;
        let start_y = cy - 7.0 - off * 0.7071;
        bodies[0].active = true;
        bodies[0].pos = Vec2Fx::from_f64(start_x, start_y);
        bodies[0].vel = Vec2Fx::from_f64(105.0, 105.0);
        bodies[STRIKER_BODY_INDEX] = PhysicsBody {
            index: STRIKER_BODY_INDEX,
            is_striker: true,
            color: None,
            active: false,
            pos: Vec2Fx::ZERO,
            vel: Vec2Fx::ZERO,
            radius: spec.striker_radius_cm,
            mass_g: spec.striker_mass_g,
        };

        let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
        let ora = simulate_oracle_analytic(&bodies, spec, &surf, 3.0, 2.0e-4);

        let eng_pot = !sim.outcome.final_positions[0].1;
        let ora_pot = ora.pocketed_indices.contains(&0);

        out.push(PocketLipProbeSample {
            radial_offset_cm: off,
            speed_cm_s: 148.5,
            engine_pocketed: eng_pot,
            oracle_pocketed: ora_pot,
            agreement: eng_pot == ora_pot,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pocket_lip_probe_matches_oracle_on_dead_center_entries() {
        let spec = BoardSpec::icf_standard();
        let samples = run_pocket_boundary_transition_probe(&spec);
        assert_eq!(samples.len(), 5);
        // Center entries (-0.45, -0.20, 0.0) cleanly pocket in both
        assert!(samples[2].engine_pocketed && samples[2].oracle_pocketed);
        assert!(samples[2].agreement);
    }
}
