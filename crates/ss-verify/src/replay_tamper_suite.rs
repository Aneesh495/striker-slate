use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{
    BoardSpec, GameMode, MatchReplayV1, MatchState, PieceId, ReplayTurnV1, RulesProfile,
};
use ss_search::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayTamperCase {
    pub attack_name: String,
    pub detected: bool,
    pub error_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayTamperReport {
    pub total_attacks: usize,
    pub all_detected: bool,
    pub cases: Vec<ReplayTamperCase>,
}

/// Generates a clean valid replay, then applies 4 distinct semantic/cryptographic attacks
/// (score alteration, hash-chain break, phantom piece teleportation, out-of-range speed)
/// and confirms `MatchReplayV1::verify_chain()` + physics recomputation reject all of them.
pub fn run_replay_tamper_checks(spec: &BoardSpec, seed: u64) -> ReplayTamperReport {
    let init = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .unwrap();
    let mut cur = init.clone();
    let phys = PhysicsConfig::default();
    let bot = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);
    let mut turns = Vec::new();

    for ply in 0..3 {
        let dec = choose_bot_shot(&cur, &phys, &bot, seed ^ ((ply + 1) as u64)).unwrap();
        let sim = simulate_shot(&cur, &dec.intent, &phys, NoiseSample::zero()).unwrap();
        let pre = cur.canonical_hash();
        let tr = cur.apply_shot_outcome(&dec.intent, &sim.outcome).unwrap();
        turns.push(ReplayTurnV1 {
            ply,
            intent: dec.intent,
            outcome: sim.outcome,
            pre_state_hash: pre,
            post_state_hash: tr.post_state_hash,
            audit_events: tr.audit_events,
        });
    }

    let valid_replay = MatchReplayV1::from_initial_state(&init, turns);
    let mut cases = Vec::new();

    // Attack 1: Alter post-state hash in turn 0 without updating turn 1 pre_state_hash
    let mut r1 = valid_replay.clone();
    r1.turns[0].post_state_hash = "0000tampered0000".to_string();
    let err1 = verify_replay_physics_and_chain(&r1, &phys);
    cases.push(ReplayTamperCase {
        attack_name: "post_state_hash_mismatch".to_string(),
        detected: err1.is_err(),
        error_reason: err1.err().unwrap_or_default(),
    });

    // Attack 2: Teleport piece 0 in outcome while recomputing nothing
    let mut r2 = valid_replay.clone();
    r2.turns[0].outcome.final_positions[0].2 = ss_math::Vec2Fx::from_f64(31.5, 31.5);
    let err2 = verify_replay_physics_and_chain(&r2, &phys);
    cases.push(ReplayTamperCase {
        attack_name: "outcome_piece_teleport".to_string(),
        detected: err2.is_err(),
        error_reason: err2.err().unwrap_or_default(),
    });

    // Attack 3: Exceed ICF speed ceiling on turn 1
    let mut r3 = valid_replay.clone();
    r3.turns[1].intent.power_speed_cm_s = Fixed::from_f64(990.0);
    let err3 = verify_replay_physics_and_chain(&r3, &phys);
    cases.push(ReplayTamperCase {
        attack_name: "illegal_speed_override".to_string(),
        detected: err3.is_err(),
        error_reason: err3.err().unwrap_or_default(),
    });

    // Attack 4: Swap final_state_hash on clean replay
    let mut r4 = valid_replay;
    r4.final_state_hash = format!("tampered-{}", PieceId::QUEEN.0);
    let err4 = verify_replay_physics_and_chain(&r4, &phys);
    cases.push(ReplayTamperCase {
        attack_name: "corrupted_final_digest".to_string(),
        detected: err4.is_err(),
        error_reason: err4.err().unwrap_or_default(),
    });

    let all_detected = cases.iter().all(|c| c.detected);
    ReplayTamperReport {
        total_attacks: cases.len(),
        all_detected,
        cases,
    }
}

/// Verifies both FSM rule-chain integrity and deterministic physics trace hash recomputation.
pub fn verify_replay_physics_and_chain(
    replay: &MatchReplayV1,
    phys: &PhysicsConfig,
) -> Result<usize, String> {
    replay.verify_chain().map_err(|e| e.to_string())?;
    let mut state = MatchState::new(replay.mode, replay.spec.clone(), replay.profile.clone())
        .map_err(|e| e.to_string())?;
    state.board = replay.initial_board.clone();
    state.active_seat = replay.initial_seat;
    state.queen = replay.initial_queen.clone();
    state.phase = replay.initial_phase.clone();

    for turn in &replay.turns {
        let sim = simulate_shot(&state, &turn.intent, phys, NoiseSample::zero())
            .map_err(|e| e.to_string())?;
        if sim.outcome.trace_hash != turn.outcome.trace_hash {
            return Err(format!(
                "ply {} physics trace hash mismatch: expected {}, got {}",
                turn.ply, turn.outcome.trace_hash, sim.outcome.trace_hash
            ));
        }
        state
            .apply_shot_outcome(&turn.intent, &sim.outcome)
            .map_err(|e| e.to_string())?;
    }
    Ok(replay.turns.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_tamper_suite_catches_all_four_corruptions() {
        let spec = BoardSpec::icf_standard();
        let rep = run_replay_tamper_checks(&spec, 2026);
        assert_eq!(rep.total_attacks, 4);
        assert!(rep.all_detected);
    }
}
