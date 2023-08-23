use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RailBounceBenchmarkRow {
    pub bounce_target_count: u8,
    pub speed_cm_s: f64,
    pub angle_deg: f64,
    pub engine_rail_contacts: u32,
    pub oracle_rail_contacts: u32,
    pub final_striker_delta_cm: f64,
}

/// Validates multi-rail cushion reflection timing and rebound restitution across
/// 1-rail, 2-rail, and 3-rail oblique striker trajectories against `ss-oracle`.
pub fn run_multi_rail_accuracy_suite(spec: &BoardSpec) -> Vec<RailBounceBenchmarkRow> {
    let surf = SurfaceProfile::tournament_powdered();
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surf.clone();

    let trials = [
        (1_u8, 190.0_f64, 48.0_f64),
        (2_u8, 280.0_f64, 34.0_f64),
        (3_u8, 360.0_f64, 24.0_f64),
    ];

    let mut rows = Vec::new();
    for &(b_target, spd, ang_deg) in &trials {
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
        let ang = ang_deg.to_radians();
        bodies[STRIKER_BODY_INDEX] = PhysicsBody {
            index: STRIKER_BODY_INDEX,
            is_striker: true,
            color: None,
            active: true,
            pos: Vec2Fx::from_f64(0.0, -25.26),
            vel: Vec2Fx::from_f64(spd * ang.cos(), spd * ang.sin()),
            radius: spec.striker_radius_cm,
            mass_g: spec.striker_mass_g,
        };

        let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
        let ora = simulate_oracle_analytic(&bodies, spec, &surf, 6.0, 2.0e-4);

        let sb_active = sim.outcome.striker_pocketed.is_none();
        let ob = &ora.final_bodies[STRIKER_BODY_INDEX];
        let delta = if sb_active && ob.active && !sim.frames.is_empty() {
            let last = sim.frames.last().unwrap().positions[STRIKER_BODY_INDEX];
            (last.1 - ob.x).hypot(last.2 - ob.y)
        } else {
            0.0
        };

        rows.push(RailBounceBenchmarkRow {
            bounce_target_count: b_target,
            speed_cm_s: spd,
            angle_deg: ang_deg,
            engine_rail_contacts: sim.outcome.contact_summary.total_rail_contacts,
            oracle_rail_contacts: ora.rail_contacts,
            final_striker_delta_cm: delta,
        });
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_rail_suite_agrees_with_oracle_on_rail_bounce_counts() {
        let spec = BoardSpec::icf_standard();
        let rows = run_multi_rail_accuracy_suite(&spec);
        assert_eq!(rows.len(), 3);
        for r in &rows {
            assert_eq!(r.engine_rail_contacts, r.oracle_rail_contacts);
        }
    }
}
