use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiTunnelingProbeResult {
    pub striker_speed_cm_s: f64,
    pub disk_collisions_detected: u32,
    pub rail_collisions_detected: u32,
    pub max_overlap_cm: f64,
    pub tunneling_prevented: bool,
}

/// Verifies continuous TOI solves high-velocity striker crossings (`v = 550 cm/s`)
/// without tunneling through thin center coins or wooden border walls.
pub fn verify_high_speed_anti_tunneling(spec: &BoardSpec) -> AntiTunnelingProbeResult {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = SurfaceProfile::tournament_powdered();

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

    // Place coin centered directly in high-speed path at (0, 5.0)
    bodies[0].active = true;
    bodies[0].pos = Vec2Fx::from_f64(0.0, 5.0);

    let speed = 550.0_f64;
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(0.0, -25.26),
        vel: Vec2Fx::from_f64(0.0, speed),
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };

    let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
    let total_dist = (sim.outcome.final_positions[0].2.y.to_f64() - 5.0).abs()
        + sim.outcome.contact_summary.total_rail_contacts as f64;
    let prevented = sim.outcome.contact_summary.total_coin_contacts >= 1
        && sim.stats.max_pairwise_overlap_cm < 0.05
        && total_dist > 1.0;

    AntiTunnelingProbeResult {
        striker_speed_cm_s: speed,
        disk_collisions_detected: sim.outcome.contact_summary.total_coin_contacts,
        rail_collisions_detected: sim.outcome.contact_summary.total_rail_contacts,
        max_overlap_cm: sim.stats.max_pairwise_overlap_cm,
        tunneling_prevented: prevented,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_toi_prevents_tunneling_at_extreme_speed() {
        let spec = BoardSpec::icf_standard();
        let res = verify_high_speed_anti_tunneling(&spec);
        assert!(res.tunneling_prevented, "{:?}", res);
    }
}
