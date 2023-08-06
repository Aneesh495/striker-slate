use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{
    BoardSpec, GameMode, MatchPhase, MatchReplayV1, MatchState, ReplayTurnV1, RulesProfile,
};
use ss_search::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterminismRunCheck {
    pub profile_label: String,
    pub doubles: bool,
    pub plies: usize,
    pub digest_run_a: String,
    pub digest_run_b: String,
    pub bit_identical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterminismCrossCheckReport {
    pub runs: Vec<DeterminismRunCheck>,
    pub all_identical: bool,
}

/// Executes full multi-ply matches twice independently from seed across singles,
/// doubles, and casual profiles, asserting bit-identical canonical state and replay hashes.
pub fn run_bit_identical_determinism_suite(
    spec: &BoardSpec,
    plies: usize,
    seed: u64,
) -> DeterminismCrossCheckReport {
    let profiles = vec![
        RulesProfile::icf_official(false),
        RulesProfile::icf_official(true),
        RulesProfile::casual_freestyle(false),
    ];

    let mut runs = Vec::new();
    for (idx, prof) in profiles.into_iter().enumerate() {
        let doubles = prof.doubles_enabled;
        let label = prof.label.clone();
        let r1 = run_seeded_sequence(spec, prof.clone(), plies, seed ^ ((idx as u64) * 97));
        let r2 = run_seeded_sequence(spec, prof, plies, seed ^ ((idx as u64) * 97));
        let identical = r1.final_state_hash == r2.final_state_hash && r1.turns == r2.turns;
        runs.push(DeterminismRunCheck {
            profile_label: label,
            doubles,
            plies: r1.turns.len(),
            digest_run_a: r1.final_state_hash,
            digest_run_b: r2.final_state_hash,
            bit_identical: identical,
        });
    }

    let all_identical = runs.iter().all(|r| r.bit_identical);
    DeterminismCrossCheckReport {
        runs,
        all_identical,
    }
}

fn run_seeded_sequence(
    spec: &BoardSpec,
    profile: RulesProfile,
    plies: usize,
    seed: u64,
) -> MatchReplayV1 {
    let init = MatchState::new(GameMode::BotVsBot, spec.clone(), profile).unwrap();
    let mut cur = init.clone();
    let phys = PhysicsConfig::default();
    let bot = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::NoiseAwareSearch);
    let mut turns = Vec::new();

    for ply in 0..plies {
        if matches!(
            cur.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        ) {
            break;
        }
        let Some(dec) = choose_bot_shot(&cur, &phys, &bot, seed.wrapping_add(ply as u64)) else {
            break;
        };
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

    MatchReplayV1::from_initial_state(&init, turns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn determinism_cross_check_is_bit_identical_across_modes() {
        let spec = BoardSpec::icf_standard();
        let rep = run_bit_identical_determinism_suite(&spec, 4, 8888);
        assert_eq!(rep.runs.len(), 3);
        assert!(rep.all_identical);
    }
}
