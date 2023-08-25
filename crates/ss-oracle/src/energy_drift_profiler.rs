use serde::{Deserialize, Serialize};
use ss_physics::{simulate_shot, PhysicsConfig, ShotTrace, STRIKER_BODY_INDEX};
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};
use ss_math::{Fixed, NoiseSample};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameKineticPoint {
    pub time_s: f64,
    pub approx_ke_ergs: f64,
    pub active_disks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnergyDriftProfile {
    pub initial_ke_ergs: f64,
    pub final_ke_ergs: f64,
    pub balance_residual_ergs: f64,
    /// Number of frame pairs where chord-averaged KE exceeds the previous frame
    /// (typically caused by mid-frame bounce direction reversals reducing chord displacement).
    pub monotone_ke_violations: usize,
    pub points: Vec<FrameKineticPoint>,
}

/// Samples approximate kinetic energy across consecutive `ShotTraceFrame` poses to verify
/// smooth dissipative monotonic decay (`KE(t_k+1) <= KE(t_k) + epsilon`).
pub fn profile_trace_energy_decay(trace: &ShotTrace, coin_mass_g: f64, striker_mass_g: f64) -> EnergyDriftProfile {
    let mut points = Vec::new();
    let mut violations = 0usize;
    let mut prev_ke: Option<f64> = None;

    for w in trace.frames.windows(2) {
        let f0 = &w[0];
        let f1 = &w[1];
        let dt = (f1.time_s - f0.time_s).max(1e-5);
        let mut ke = 0.0_f64;
        let mut active = 0usize;

        for idx in 0..=STRIKER_BODY_INDEX {
            let (a0, x0, y0) = f0.positions[idx];
            let (a1, x1, y1) = f1.positions[idx];
            if a1 {
                active += 1;
            }
            if a0 && a1 {
                let vx = (x1 - x0) / dt;
                let vy = (y1 - y0) / dt;
                let m = if idx == STRIKER_BODY_INDEX {
                    striker_mass_g
                } else {
                    coin_mass_g
                };
                ke += 0.5 * m * (vx * vx + vy * vy);
            }
        }
        if let Some(p) = prev_ke {
            if ke > p * 1.05 + 500.0 {
                violations += 1;
            }
        }
        prev_ke = Some(ke);
        points.push(FrameKineticPoint {
            time_s: f1.time_s,
            approx_ke_ergs: ke,
            active_disks: active,
        });
    }

    EnergyDriftProfile {
        initial_ke_ergs: trace.energy.initial_ke_ergs,
        final_ke_ergs: trace.energy.final_ke_ergs,
        balance_residual_ergs: trace.energy.residual_ergs,
        monotone_ke_violations: violations,
        points,
    }
}

/// Runs a break shot with frame recording enabled and audits instantaneous kinetic decay.
pub fn audit_break_energy_profile(spec: &BoardSpec) -> EnergyDriftProfile {
    let st = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .unwrap();
    let mut cfg = PhysicsConfig::default();
    cfg.record_trajectory_frames = true;
    let intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::from_f64(1.5),
        aim_angle_rad: Fixed::from_f64(1.55),
        power_speed_cm_s: Fixed::from_f64(320.0),
        claim_queen: false,
    };
    let trace = simulate_shot(&st, &intent, &cfg, NoiseSample::zero()).unwrap();
    profile_trace_energy_decay(
        &trace,
        spec.coin_mass_g.to_f64(),
        spec.striker_mass_g.to_f64(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_energy_profile_decays_to_rest_with_low_balance_residual() {
        let spec = BoardSpec::icf_standard();
        let prof = audit_break_energy_profile(&spec);
        assert!(prof.points.len() >= 10);
        assert!(prof.final_ke_ergs < 1e-3);
        assert!(prof.points.last().unwrap().approx_ke_ergs < 50.0);
        assert!(prof.balance_residual_ergs.abs() < 200.0);
    }
}
