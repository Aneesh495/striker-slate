use serde::{Deserialize, Serialize};

use crate::engine::{ShotTrace, STRIKER_BODY_INDEX};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceKinematicsSummary {
    pub total_duration_s: f64,
    pub frame_count: usize,
    pub striker_path_length_cm: f64,
    pub total_coin_path_length_cm: f64,
    pub peak_striker_speed_cm_s: f64,
    pub active_frames_with_motion: usize,
    pub energy_dissipation_ratio: f64,
}

/// Integrates disk arc lengths, peak speeds, and energy decay metrics from a sampled `ShotTrace`.
pub fn summarize_trace_kinematics(trace: &ShotTrace) -> TraceKinematicsSummary {
    let frames = &trace.frames;
    let mut striker_len = 0.0_f64;
    let mut coin_len = 0.0_f64;
    let mut peak_v = 0.0_f64;
    let mut active_frames = 0_usize;

    for w in frames.windows(2) {
        let f0 = &w[0];
        let f1 = &w[1];
        let dt = (f1.time_s - f0.time_s).max(1e-5);
        let mut frame_moved = false;

        for idx in 0..STRIKER_BODY_INDEX {
            let (a0, x0, y0) = f0.positions[idx];
            let (a1, x1, y1) = f1.positions[idx];
            if a0 && a1 {
                let d = (x1 - x0).hypot(y1 - y0);
                coin_len += d;
                if d > 1e-4 {
                    frame_moved = true;
                }
            }
        }

        let (sa0, sx0, sy0) = f0.positions[STRIKER_BODY_INDEX];
        let (sa1, sx1, sy1) = f1.positions[STRIKER_BODY_INDEX];
        if sa0 && sa1 {
            let sd = (sx1 - sx0).hypot(sy1 - sy0);
            striker_len += sd;
            peak_v = peak_v.max(sd / dt);
            if sd > 1e-4 {
                frame_moved = true;
            }
        }

        if frame_moved {
            active_frames += 1;
        }
    }

    let diss_ratio = if trace.energy.initial_ke_ergs > 1e-9 {
        (trace.energy.friction_work_ergs + trace.energy.collision_dissipation_ergs)
            / trace.energy.initial_ke_ergs
    } else {
        1.0
    };

    TraceKinematicsSummary {
        total_duration_s: trace.stats.duration_s,
        frame_count: frames.len(),
        striker_path_length_cm: striker_len,
        total_coin_path_length_cm: coin_len,
        peak_striker_speed_cm_s: peak_v,
        active_frames_with_motion: active_frames,
        energy_dissipation_ratio: diss_ratio.clamp(0.0, 1.5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{simulate_shot, PhysicsConfig};
    use ss_math::{Fixed, NoiseSample};
    use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

    #[test]
    fn trace_kinematics_measures_path_lengths_on_recorded_break() {
        let spec = BoardSpec::icf_standard();
        let st = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let mut cfg = PhysicsConfig::default();
        cfg.record_trajectory_frames = true;
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::from_f64(core::f64::consts::FRAC_PI_2),
            power_speed_cm_s: Fixed::from_f64(280.0),
            claim_queen: false,
        };
        let trace = simulate_shot(&st, &intent, &cfg, NoiseSample::zero()).unwrap();
        let kin = summarize_trace_kinematics(&trace);
        assert!(kin.frame_count > 5);
        assert!(kin.striker_path_length_cm > 20.0);
        assert!(kin.total_coin_path_length_cm > 10.0);
    }
}
