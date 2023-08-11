use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample, Vec2Fx};
use ss_physics::{simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX, TOTAL_BODIES};
use ss_rules::{BoardSpec, PieceColor};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceBenchmarkRow {
    pub profile_label: String,
    pub mu_striker: f64,
    pub mu_coin: f64,
    pub e_rail: f64,
    pub striker_slide_220_cm: f64,
    pub rail_bounces_320: u32,
    pub coin_transfer_dist_cm: f64,
}

/// Contrasts canonical Carrom shot behavior across Tournament Powdered, Club Standard,
/// and Worn Dry surfaces using exact engine runs.
pub fn compare_standard_surface_profiles(spec: &BoardSpec) -> Vec<SurfaceBenchmarkRow> {
    let profiles = [
        SurfaceProfile::tournament_powdered(),
        SurfaceProfile::club_standard(),
        SurfaceProfile::worn_dry(),
    ];
    let mut rows = Vec::new();

    for prof in profiles {
        let mut cfg = PhysicsConfig::default();
        cfg.surface = prof.clone();

        // 1. Straight striker slide at 220 cm/s (distance from friction work / (m*g*mu))
        let mut b1 = empty_test_bodies(spec);
        b1[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(0.0, -30.0);
        b1[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(0.0, 220.0);
        let sim1 = simulate_bodies_raw(b1, spec, &cfg).unwrap();
        let d220 = sim1.energy.friction_work_ergs
            / (spec.striker_mass_g.to_f64()
                * prof.gravity_cm_s2.to_f64()
                * prof.mu_kinetic_striker.to_f64().max(1e-6));

        // 2. 3.5-run stroke speed at 320 cm/s rail rebound count
        let mut b2 = empty_test_bodies(spec);
        b2[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(0.0, -25.26);
        b2[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(0.0, 320.0);
        let sim2 = simulate_bodies_raw(b2, spec, &cfg).unwrap();

        // 3. Direct coin transfer distance when struck at 200 cm/s
        let mut b3 = empty_test_bodies(spec);
        b3[0].active = true;
        b3[0].pos = Vec2Fx::from_f64(0.0, 0.0);
        b3[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(0.0, -25.26);
        b3[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(0.0, 200.0);
        let sim3 = simulate_bodies_raw(b3, spec, &cfg).unwrap();
        let (_, on_b, cpos) = sim3.outcome.final_positions[0];
        let c_dist = if on_b {
            cpos.y.to_f64().max(0.0)
        } else {
            37.0
        };

        let _ = (NoiseSample::zero(), Fixed::ZERO);
        rows.push(SurfaceBenchmarkRow {
            profile_label: prof.label.clone(),
            mu_striker: prof.mu_kinetic_striker.to_f64(),
            mu_coin: prof.mu_kinetic_coin.to_f64(),
            e_rail: prof.restitution_rail.to_f64(),
            striker_slide_220_cm: d220,
            rail_bounces_320: sim2.outcome.contact_summary.total_rail_contacts,
            coin_transfer_dist_cm: c_dist,
        });
    }

    rows
}

fn empty_test_bodies(spec: &BoardSpec) -> [PhysicsBody; TOTAL_BODIES] {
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
    for (i, b) in bodies.iter_mut().enumerate().take(19) {
        b.index = i;
    }
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::ZERO,
        vel: Vec2Fx::ZERO,
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };
    bodies
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_comparison_shows_monotone_slowdown_across_powder_to_worn() {
        let spec = BoardSpec::icf_standard();
        let rows = compare_standard_surface_profiles(&spec);
        assert_eq!(rows.len(), 3);
        assert!(rows[0].striker_slide_220_cm > rows[1].striker_slide_220_cm);
        assert!(rows[1].striker_slide_220_cm > rows[2].striker_slide_220_cm);
    }
}
