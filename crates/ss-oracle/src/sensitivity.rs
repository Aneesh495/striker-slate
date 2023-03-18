use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

/// Measures trajectory divergence amplification under small input perturbations
/// across break racks, mid-game cuts, and rail banks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityProbe {
    pub label: String,
    pub angle_perturbation_rad: f64,
    pub mean_final_disp_cm: f64,
    pub max_final_disp_cm: f64,
    pub amplification_factor: f64,
}

pub fn measure_break_sensitivity(spec: &BoardSpec, eps_rad: f64) -> SensitivityProbe {
    let state = MatchState::new(
        GameMode::LocalHotSeat,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .unwrap();
    let cfg = PhysicsConfig::default();

    let base_intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::ZERO,
        aim_angle_rad: Fixed::FRAC_PI_2,
        power_speed_cm_s: Fixed::from_f64(280.0),
        claim_queen: false,
    };
    let pert_intent = ShotIntent {
        aim_angle_rad: Fixed::wrap_angle(Fixed::FRAC_PI_2 + Fixed::from_f64(eps_rad)),
        ..base_intent.clone()
    };

    let tr0 = simulate_shot(&state, &base_intent, &cfg, NoiseSample::zero()).unwrap();
    let tr1 = simulate_shot(&state, &pert_intent, &cfg, NoiseSample::zero()).unwrap();

    let mut sum_d = 0.0_f64;
    let mut max_d = 0.0_f64;
    let mut count = 0_usize;
    for i in 0..19 {
        let (_, on0, p0) = tr0.outcome.final_positions[i];
        let (_, on1, p1) = tr1.outcome.final_positions[i];
        if on0 && on1 {
            let d = p0.dist(p1).to_f64();
            sum_d += d;
            max_d = max_d.max(d);
            count += 1;
        }
    }
    let mean_d = if count > 0 { sum_d / (count as f64) } else { 0.0 };
    let lever = 25.26 * eps_rad.abs().max(1e-9);
    SensitivityProbe {
        label: "break-rack-19-coin".to_string(),
        angle_perturbation_rad: eps_rad,
        mean_final_disp_cm: mean_d,
        max_final_disp_cm: max_d,
        amplification_factor: mean_d / lever,
    }
}
