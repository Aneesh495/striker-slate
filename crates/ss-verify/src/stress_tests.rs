use serde::{Deserialize, Serialize};
use ss_net::{CreateRoomReq, RoomManager, SubmitShotReq, NET_PROTOCOL_VERSION};
use ss_rules::{GameMode, RulesProfileKind, Seat};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressSuiteReport {
    pub rooms_created: usize,
    pub shots_executed: usize,
    pub unauthorized_rejections: usize,
    pub version_rejections: usize,
    pub passed: bool,
}

/// Exercises rapid room creation, turn execution, duplicate-seq idempotency,
/// unauthorized seat rejection, and invalid schema version rejection.
pub fn run_net_stress_checks(rooms: usize) -> StressSuiteReport {
    let mgr = RoomManager::new(None).unwrap();
    let mut shots = 0_usize;
    let mut unauth = 0_usize;
    let mut bad_ver = 0_usize;

    for i in 0..rooms {
        let cr = mgr
            .create_room(CreateRoomReq {
                mode: GameMode::PrivateOnlinePvp,
                rules_profile: RulesProfileKind::IcfOfficial,
                seed: Some(1000 + i as u64),
                ..Default::default()
            })
            .unwrap();
        let south_tok = cr
            .seat_tokens
            .iter()
            .find(|(s, _)| *s == Seat::South)
            .unwrap()
            .1
            .clone();

        // Reject wrong token
        if mgr
            .submit_shot(
                &cr.room_id,
                SubmitShotReq {
                    schema_version: NET_PROTOCOL_VERSION,
                    player_token: "forged-token".to_string(),
                    seq: 1,
                    seat: Seat::South,
                    baseline_s_cm: 0.0,
                    aim_angle_rad: core::f64::consts::FRAC_PI_2,
                    power_speed_cm_s: 240.0,
                    claim_queen: false,
                },
            )
            .is_err()
        {
            unauth += 1;
        }

        // Reject unsupported schema version
        if mgr
            .submit_shot(
                &cr.room_id,
                SubmitShotReq {
                    schema_version: 99,
                    player_token: south_tok.clone(),
                    seq: 1,
                    seat: Seat::South,
                    baseline_s_cm: 0.0,
                    aim_angle_rad: core::f64::consts::FRAC_PI_2,
                    power_speed_cm_s: 240.0,
                    claim_queen: false,
                },
            )
            .is_err()
        {
            bad_ver += 1;
        }

        // Valid shot + idempotent retry
        let req = SubmitShotReq {
            schema_version: NET_PROTOCOL_VERSION,
            player_token: south_tok,
            seq: 1,
            seat: Seat::South,
            baseline_s_cm: 0.0,
            aim_angle_rad: core::f64::consts::FRAC_PI_2,
            power_speed_cm_s: 240.0,
            claim_queen: false,
        };
        if mgr.submit_shot(&cr.room_id, req.clone()).is_ok()
            && mgr
                .submit_shot(&cr.room_id, req)
                .map_or(false, |r| r.deduplicated)
        {
            shots += 1;
        }
    }

    StressSuiteReport {
        rooms_created: rooms,
        shots_executed: shots,
        unauthorized_rejections: unauth,
        version_rejections: bad_ver,
        passed: shots == rooms && unauth == rooms && bad_ver == rooms,
    }
}
