use serde::{Deserialize, Serialize};
use ss_math::Fixed;
use ss_physics::{
    build_initial_bodies, simulate_bodies_raw, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
};
use ss_rules::{standard_icf_rack, BoardSpec, Seat, ShotIntent, RULES_SCHEMA_VERSION};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymmetryCheckResult {
    pub left_right_mirror_max_diff_cm: f64,
    pub rotational_90_max_diff_cm: f64,
    pub passed: bool,
}

/// Verifies rotational and mirror invariance of the Q28.35 deterministic physics engine.
pub fn run_symmetry_invariance_checks(spec: &BoardSpec) -> SymmetryCheckResult {
    let cfg = PhysicsConfig::default();
    let rack_s = standard_icf_rack(spec, Seat::South);

    // 1. Left-right mirror invariance across x=0
    let i_pos = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::from_f64(6.0),
        aim_angle_rad: Fixed::from_f64(1.35),
        power_speed_cm_s: Fixed::from_f64(250.0),
        claim_queen: false,
    };
    let i_neg = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::from_f64(-6.0),
        aim_angle_rad: Fixed::from_f64(core::f64::consts::PI - 1.35),
        power_speed_cm_s: Fixed::from_f64(250.0),
        claim_queen: false,
    };

    let b_pos = build_initial_bodies(&rack_s, spec, &i_pos, ss_math::NoiseSample::zero());
    let b_neg = build_initial_bodies(&rack_s, spec, &i_neg, ss_math::NoiseSample::zero());
    let t_pos = simulate_bodies_raw(b_pos, spec, &cfg).unwrap();
    let t_neg = simulate_bodies_raw(b_neg, spec, &cfg).unwrap();

    // Compare Queen (index 18) mirrored position
    let qp = t_pos.outcome.final_positions[18].2.to_f64_pair();
    let qn = t_neg.outcome.final_positions[18].2.to_f64_pair();
    let mirror_diff = (qp.0 + qn.0).hypot(qp.1 - qn.1);

    // 2. Single striker 90-degree rotational invariance
    let mut empty = ss_rules::BoardState::empty_off_board();
    empty.pieces[0].on_board = false;
    let mut b_south = build_initial_bodies(
        &empty,
        spec,
        &ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::from_f64(5.0),
            aim_angle_rad: Fixed::from_f64(1.2),
            power_speed_cm_s: Fixed::from_f64(180.0),
            claim_queen: false,
        },
        ss_math::NoiseSample::zero(),
    );
    let mut b_east = build_initial_bodies(
        &empty,
        spec,
        &ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::East,
            baseline_s_cm: Fixed::from_f64(5.0),
            aim_angle_rad: Fixed::from_f64(1.2 + core::f64::consts::FRAC_PI_2),
            power_speed_cm_s: Fixed::from_f64(180.0),
            claim_queen: false,
        },
        ss_math::NoiseSample::zero(),
    );
    let mut cfg_tr = cfg.clone();
    cfg_tr.record_trajectory_frames = true;
    b_south[STRIKER_BODY_INDEX].active = true;
    b_east[STRIKER_BODY_INDEX].active = true;
    let ts = simulate_bodies_raw(b_south, spec, &cfg_tr).unwrap();
    let te = simulate_bodies_raw(b_east, spec, &cfg_tr).unwrap();
    let fs = ts.frames.last().unwrap().positions[STRIKER_BODY_INDEX];
    let fe = te.frames.last().unwrap().positions[STRIKER_BODY_INDEX];
    // Rotating (x, y) by +90 deg maps (x, y) -> (-y, x)
    let rot_diff = ((-fs.2) - fe.1).hypot(fs.1 - fe.2);

    let _ = SurfaceProfile::tournament_powdered();
    SymmetryCheckResult {
        left_right_mirror_max_diff_cm: mirror_diff,
        rotational_90_max_diff_cm: rot_diff,
        passed: mirror_diff < 0.05 && rot_diff < 0.05,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exact_two_body::verify_closed_form_two_body;

    #[test]
    fn symmetry_and_closed_form_two_body_match() {
        let spec = BoardSpec::icf_standard();
        let sym = run_symmetry_invariance_checks(&spec);
        assert!(sym.passed, "sym={sym:?}");
        let tb = verify_closed_form_two_body(&spec, &SurfaceProfile::tournament_powdered(), 1.2, 65.0);
        assert!(tb.slide_error_cm < 0.25, "slide_err={}", tb.slide_error_cm);
        assert!(tb.deflection_angle_error_deg < 0.5, "ang_err={}", tb.deflection_angle_error_deg);
    }
}
