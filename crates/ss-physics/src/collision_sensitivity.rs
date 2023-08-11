use serde::{Deserialize, Serialize};
use ss_math::{NoiseSample, Vec2Fx};
use ss_rules::{BoardSpec, GameMode, MatchState, PieceColor, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

use crate::engine::simulate_shot;
use crate::engine::PhysicsConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CutSensitivityReport {
    pub baseline_s_cm: f64,
    pub nominal_angle_rad: f64,
    pub dpos_dangle_cm_per_mrad: f64,
    pub dpos_dspeed_cm_per_cms: f64,
    pub angle_safe_window_mrad: f64,
}

/// Evaluates local finite-difference Jacobian `d(target_final_pos)/d(aim_angle)` and
/// `d(target_final_pos)/d(speed)` around an open cut shot to quantify execution robustness.
pub fn measure_shot_local_jacobian(
    spec: &BoardSpec,
    coin_pos_cm: (f64, f64),
    s_cm: f64,
    nominal_angle_rad: f64,
    speed_cm_s: f64,
    cfg: &PhysicsConfig,
) -> Option<CutSensitivityReport> {
    let mut state = MatchState::new(
        GameMode::LocalHotSeat,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .ok()?;
    state.board = ss_rules::BoardState::empty_off_board();
    state.board.pieces[0].on_board = true;
    state.board.pieces[0].color = PieceColor::White;
    state.board.pieces[0].pos = Vec2Fx::from_f64(coin_pos_cm.0, coin_pos_cm.1);

    let run_pos = |ang: f64, spd: f64| -> Option<(f64, f64)> {
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: ss_math::Fixed::from_f64(s_cm),
            aim_angle_rad: ss_math::Fixed::wrap_angle(ss_math::Fixed::from_f64(ang)),
            power_speed_cm_s: ss_math::Fixed::from_f64(spd),
            claim_queen: false,
        };
        let sim = simulate_shot(&state, &intent, cfg, NoiseSample::zero()).ok()?;
        Some(sim.outcome.final_positions[0].2.to_f64_pair())
    };

    let d_ang = 0.002_f64; // 2 mrad
    let p_ap = run_pos(nominal_angle_rad + d_ang, speed_cm_s)?;
    let p_am = run_pos(nominal_angle_rad - d_ang, speed_cm_s)?;
    let dpos_dangle = (p_ap.0 - p_am.0).hypot(p_ap.1 - p_am.1) / (2.0 * d_ang * 1000.0);

    let d_spd = 4.0_f64;
    let p_sp = run_pos(nominal_angle_rad, speed_cm_s + d_spd)?;
    let p_sm = run_pos(nominal_angle_rad, (speed_cm_s - d_spd).max(30.0))?;
    let dpos_dspeed = (p_sp.0 - p_sm.0).hypot(p_sp.1 - p_sm.1) / (2.0 * d_spd);

    // Estimate angular window permitting < 1.5 cm final lateral deviation
    let safe_mrad = 1.5 / dpos_dangle.max(1e-3);

    Some(CutSensitivityReport {
        baseline_s_cm: s_cm,
        nominal_angle_rad,
        dpos_dangle_cm_per_mrad: dpos_dangle,
        dpos_dspeed_cm_per_cms: dpos_dspeed,
        angle_safe_window_mrad: safe_mrad.min(60.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacobian_sensitivity_quantifies_thin_cut_amplification() {
        let spec = BoardSpec::icf_standard();
        let cfg = PhysicsConfig::default();
        // Moderate speed (110 cm/s) moves coin cleanly in open board before hitting North wall
        let ang_straight = (0.0 - (-25.26_f64)).atan2(0.0);
        let sens = measure_shot_local_jacobian(&spec, (0.0, 0.0), 0.0, ang_straight, 110.0, &cfg)
            .unwrap();
        assert!(sens.dpos_dspeed_cm_per_cms > 0.02);
        assert!(sens.angle_safe_window_mrad > 0.5);
    }
}
