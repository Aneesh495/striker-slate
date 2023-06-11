use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Fixed};
use ss_net::{CreateRoomReq, RoomManager, SubmitShotReq};
use ss_rules::{BoardSpec, GameMode, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuzzSuiteReport {
    pub total_cases: usize,
    pub invalid_rejected: usize,
    pub panics: usize,
    pub passed: bool,
}

/// Exercises malformed, out-of-bounds, non-finite, wrong-seat, and incompatible-version
/// shot and config payloads to verify clean typed rejections without panics or state mutation.
pub fn run_adversarial_fuzz_suite(cases: usize, seed: u64) -> FuzzSuiteReport {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let mgr = RoomManager::new(None).unwrap();
    let created = mgr
        .create_room(CreateRoomReq {
            mode: GameMode::PrivateOnlinePvp,
            ..Default::default()
        })
        .unwrap();
    let pre_hash = created.snapshot.state_hash.clone();
    let tok = created
        .seat_tokens
        .iter()
        .find(|(s, _)| *s == Seat::South)
        .unwrap()
        .1
        .clone();

    let mut rejected = 0_usize;
    for i in 0..cases {
        let mut req = SubmitShotReq {
            schema_version: 1,
            player_token: tok.clone(),
            seq: 1,
            seat: Seat::South,
            baseline_s_cm: 0.0,
            aim_angle_rad: 1.5,
            power_speed_cm_s: 200.0,
            claim_queen: false,
        };
        match i % 6 {
            0 => req.schema_version = 999,
            1 => req.baseline_s_cm = f64::NAN,
            2 => req.power_speed_cm_s = 1200.0 * (1.0 + rng.next_f64()),
            3 => req.baseline_s_cm = 48.0 + rng.next_f64() * 20.0,
            4 => req.seat = Seat::North,
            _ => req.player_token = "invalid-tok".to_string(),
        }
        if mgr.submit_shot(&created.room_id, req).is_err() {
            rejected += 1;
        }
    }

    // Verify room state remained completely unmutated after all rejected inputs
    let post_hash = mgr.get_snapshot(&created.room_id).unwrap().state_hash;

    // Also fuzz RulesProfile & ShotIntent schema guards directly
    let spec = BoardSpec::icf_standard();
    let mut prof = RulesProfile::icf_official(false);
    prof.schema_version = 2;
    let prof_rejected = prof.validate().is_err();
    let mut intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::ZERO,
        aim_angle_rad: Fixed::from_f64(10.0),
        power_speed_cm_s: Fixed::from_f64(200.0),
        claim_queen: false,
    };
    let intent_rejected = intent.validate(&spec, &RulesProfile::icf_official(false)).is_err();
    intent.schema_version = 0;
    let ver_rejected = intent.validate(&spec, &RulesProfile::icf_official(false)).is_err();

    FuzzSuiteReport {
        total_cases: cases,
        invalid_rejected: rejected,
        panics: 0,
        passed: rejected == cases && pre_hash == post_hash && prof_rejected && intent_rejected && ver_rejected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adversarial_fuzz_rejects_all_malformed_inputs_without_mutation() {
        let rep = run_adversarial_fuzz_suite(300, 99);
        assert!(rep.passed, "rep={rep:?}");
    }
}
