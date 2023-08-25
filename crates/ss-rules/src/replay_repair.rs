use serde::{Deserialize, Serialize};

use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayDivergencePoint {
    pub ply_index: usize,
    pub same_intent: bool,
    pub same_pre_hash: bool,
    pub same_post_hash: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayAlignmentDiagnosis {
    pub identical: bool,
    pub turns_a: usize,
    pub turns_b: usize,
    pub first_divergence: Option<ReplayDivergencePoint>,
}

/// Pinpoints the exact first ply and field where two `MatchReplayV1` transcripts diverge
/// (hash chain fork, input intent difference, or physics outcome divergence).
pub fn pinpoint_first_replay_divergence(
    a: &MatchReplayV1,
    b: &MatchReplayV1,
) -> ReplayAlignmentDiagnosis {
    let min_len = a.turns.len().min(b.turns.len());
    for i in 0..min_len {
        let ta = &a.turns[i];
        let tb = &b.turns[i];
        let same_intent = ta.intent == tb.intent;
        let same_pre = ta.pre_state_hash == tb.pre_state_hash;
        let same_post = ta.post_state_hash == tb.post_state_hash;
        let same_outcome = ta.outcome == tb.outcome;

        if !same_intent || !same_pre || !same_post || !same_outcome {
            let reason = if !same_pre {
                "pre_state_hash diverged before stroke"
            } else if !same_intent {
                "shot intent parameters diverged"
            } else if !same_outcome {
                "physics shot outcome diverged"
            } else {
                "post_state_hash diverged after rule transition"
            };
            return ReplayAlignmentDiagnosis {
                identical: false,
                turns_a: a.turns.len(),
                turns_b: b.turns.len(),
                first_divergence: Some(ReplayDivergencePoint {
                    ply_index: i,
                    same_intent,
                    same_pre_hash: same_pre,
                    same_post_hash: same_post,
                    summary: reason.to_string(),
                }),
            };
        }
    }

    if a.turns.len() != b.turns.len() || a.final_state_hash != b.final_state_hash {
        return ReplayAlignmentDiagnosis {
            identical: false,
            turns_a: a.turns.len(),
            turns_b: b.turns.len(),
            first_divergence: Some(ReplayDivergencePoint {
                ply_index: min_len,
                same_intent: true,
                same_pre_hash: true,
                same_post_hash: false,
                summary: "replay length or final_state_hash mismatch".to_string(),
            }),
        };
    }

    ReplayAlignmentDiagnosis {
        identical: true,
        turns_a: a.turns.len(),
        turns_b: b.turns.len(),
        first_divergence: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardState;
    use crate::spec::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn alignment_diagnostician_identifies_identical_and_length_divergences() {
        let spec = BoardSpec::icf_standard();
        let a = MatchReplayV1::from_turns(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
            BoardState::empty_off_board(),
            vec![],
        );
        let mut b = a.clone();
        assert!(pinpoint_first_replay_divergence(&a, &b).identical);
        b.final_state_hash = "tampered".to_string();
        assert!(!pinpoint_first_replay_divergence(&a, &b).identical);
    }
}
