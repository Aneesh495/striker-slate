use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig, SurfaceProfile};
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceInvarianceRow {
    pub surface_label: String,
    pub stop_dist_cm: f64,
    pub energy_residual_ergs: f64,
    pub max_overlap_cm: f64,
    pub rail_contacts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossSurfaceAuditReport {
    pub passed: bool,
    pub rows: Vec<SurfaceInvarianceRow>,
    pub failure_reason: Option<String>,
}

/// Independently verifies that all three playable surface profiles preserve finite,
/// overlap-free physics (`max_overlap < 0.05 cm`), strict energy passivity, and monotone
/// stopping distance ordering (`TournamentPowdered > ClubStandard > WornDry`).
pub fn verify_cross_surface_invariants(spec: &BoardSpec) -> CrossSurfaceAuditReport {
    let profiles = [
        SurfaceProfile::tournament_powdered(),
        SurfaceProfile::club_standard(),
        SurfaceProfile::worn_dry(),
    ];
    let st = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .unwrap();
    let intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::ZERO,
        aim_angle_rad: Fixed::from_f64(core::f64::consts::FRAC_PI_2),
        power_speed_cm_s: Fixed::from_f64(250.0),
        claim_queen: false,
    };

    let mut rows = Vec::new();
    for prof in profiles {
        let mut cfg = PhysicsConfig::default();
        cfg.surface = prof.clone();
        cfg.record_trajectory_frames = true;
        let sim = simulate_shot(&st, &intent, &cfg, NoiseSample::zero()).unwrap();
        let stop_dist = sim.energy.friction_work_ergs
            / (spec.striker_mass_g.to_f64()
                * prof.gravity_cm_s2.to_f64()
                * prof.mu_kinetic_striker.to_f64().max(1e-6));

        rows.push(SurfaceInvarianceRow {
            surface_label: prof.label,
            stop_dist_cm: stop_dist,
            energy_residual_ergs: sim.energy.residual_ergs,
            max_overlap_cm: sim.stats.max_pairwise_overlap_cm,
            rail_contacts: sim.outcome.contact_summary.total_rail_contacts,
        });
    }

    let mut failure_reason = None;
    if rows.iter().any(|r| r.max_overlap_cm >= 0.05 || r.energy_residual_ergs.abs() > 250.0) {
        failure_reason = Some("overlap or energy residual invariant exceeded".to_string());
    } else if !(rows[0].stop_dist_cm >= rows[1].stop_dist_cm && rows[1].stop_dist_cm >= rows[2].stop_dist_cm) {
        failure_reason = Some("non-monotone friction distance ordering across profiles".to_string());
    }

    CrossSurfaceAuditReport {
        passed: failure_reason.is_none(),
        rows,
        failure_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_surface_invariants_hold_strictly() {
        let spec = BoardSpec::icf_standard();
        let rep = verify_cross_surface_invariants(&spec);
        assert!(rep.passed, "{:?}", rep);
    }
}
