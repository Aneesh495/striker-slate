use serde::{Deserialize, Serialize};

use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayDiffReport {
    pub total_turns_a: usize,
    pub total_turns_b: usize,
    pub first_divergence_ply: Option<usize>,
    pub intent_diff_count: usize,
    pub outcome_diff_count: usize,
    pub final_hashes_equal: bool,
}

/// Compares two `MatchReplayV1` records ply-by-ply to isolate exact first divergence
/// in shot intent, physical trace hash, or rule state hash.
pub fn diff_replays(a: &MatchReplayV1, b: &MatchReplayV1) -> ReplayDiffReport {
    let min_len = a.turns.len().min(b.turns.len());
    let mut first_div = None;
    let mut intent_diffs = 0_usize;
    let mut outcome_diffs = 0_usize;

    for i in 0..min_len {
        let ta = &a.turns[i];
        let tb = &b.turns[i];
        let i_same = ta.intent == tb.intent;
        let o_same = ta.outcome.trace_hash == tb.outcome.trace_hash
            && ta.post_state_hash == tb.post_state_hash;
        if !i_same {
            intent_diffs += 1;
        }
        if !o_same {
            outcome_diffs += 1;
        }
        if (!i_same || !o_same) && first_div.is_none() {
            first_div = Some(i);
        }
    }
    if first_div.is_none() && a.turns.len() != b.turns.len() {
        first_div = Some(min_len);
    }

    ReplayDiffReport {
        total_turns_a: a.turns.len(),
        total_turns_b: b.turns.len(),
        first_divergence_ply: first_div,
        intent_diff_count: intent_diffs,
        outcome_diff_count: outcome_diffs,
        final_hashes_equal: a.final_state_hash == b.final_state_hash,
    }
}
