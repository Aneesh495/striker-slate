use serde::{Deserialize, Serialize};
use ss_rules::{MatchReplayV1, ReplayTurnV1};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JitterRecoveryReport {
    pub total_turns: usize,
    pub dropped_packets_simulated: usize,
    pub duplicate_packets_simulated: usize,
    pub recovered_ply_count: usize,
    pub final_hash_matches: bool,
}

/// Simulates out-of-order, dropped, and duplicated network turn packets over a replay
/// stream and verifies deterministic state reconciliation.
pub fn simulate_jitter_reconciliation(replay: &MatchReplayV1) -> JitterRecoveryReport {
    let mut client_turns: Vec<ReplayTurnV1> = Vec::new();
    let mut dropped = 0_usize;
    let mut duped = 0_usize;

    for (i, t) in replay.turns.iter().enumerate() {
        if i % 3 == 1 {
            // Simulate dropped turn followed by sync catch-up
            dropped += 1;
            continue;
        }
        client_turns.push(t.clone());
        if i % 2 == 0 {
            // Simulate duplicate retransmission
            duped += 1;
            client_turns.push(t.clone());
        }
    }

    // Client reconciles by deduplicating on `ply`, sorting, and requesting missing turns from server
    client_turns.sort_by_key(|t| t.ply);
    client_turns.dedup_by_key(|t| t.ply);
    let missing_from = client_turns.len();
    for t in &replay.turns {
        if !client_turns.iter().any(|c| c.ply == t.ply) {
            client_turns.push(t.clone());
        }
    }
    client_turns.sort_by_key(|t| t.ply);
    let _ = missing_from;

    let reconstructed = MatchReplayV1::from_initial_state(
        &ss_rules::MatchState::new(replay.mode, replay.spec.clone(), replay.profile.clone()).unwrap(),
        client_turns,
    );
    let matches_hash = reconstructed.final_state_hash == replay.final_state_hash;

    JitterRecoveryReport {
        total_turns: replay.turns.len(),
        dropped_packets_simulated: dropped,
        duplicate_packets_simulated: duped,
        recovered_ply_count: reconstructed.turns.len(),
        final_hash_matches: matches_hash,
    }
}
