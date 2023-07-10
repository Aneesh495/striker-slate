use serde::{Deserialize, Serialize};
use ss_rules::{MatchState, Team};

use crate::candidates::{CandidateFamily, ShotCandidate};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpponentThreatReport {
    pub opponent_direct_shots: usize,
    pub opponent_bank_shots: usize,
    pub max_opponent_prior: f64,
    pub threat_index: f64,
}

/// Evaluates how dangerous the board position is for the opponent on their upcoming turn.
/// Used by safety planners to avoid opening easy opponent direct cuts on failed clearances.
pub fn compute_opponent_threat_map(state: &MatchState, defender_team: Team) -> OpponentThreatReport {
    let mut opp_view = state.clone();
    if opp_view.active_team() == defender_team {
        opp_view.active_seat = opp_view.next_seat(opp_view.active_seat);
    }
    let cands = crate::candidates::generate_candidates(&opp_view, 32);
    let mut direct = 0_usize;
    let mut bank = 0_usize;
    let mut max_p = 0.0_f64;

    for c in &cands {
        match c.family {
            CandidateFamily::Direct => {
                direct += 1;
                max_p = max_p.max(c.heuristic_prior);
            }
            CandidateFamily::Bank => {
                bank += 1;
                max_p = max_p.max(c.heuristic_prior);
            }
            _ => {}
        }
    }

    let threat_index = (0.35 * (direct as f64) + 0.15 * (bank as f64) + max_p).clamp(0.0, 10.0);
    OpponentThreatReport {
        opponent_direct_shots: direct,
        opponent_bank_shots: bank,
        max_opponent_prior: max_p,
        threat_index,
    }
}

/// Classifies a chosen `ShotCandidate` into a human-readable tactical archetype & difficulty score.
pub fn classify_shot_difficulty(cand: &ShotCandidate) -> (&'static str, u32) {
    match cand.family {
        CandidateFamily::Direct => {
            if cand.cut_angle_deg < 15.0 {
                ("Straight Direct", 20)
            } else if cand.cut_angle_deg < 45.0 {
                ("Medium Cut", 45)
            } else {
                ("Thin Cut", 75)
            }
        }
        CandidateFamily::Bank => ("Rail Bank", 78),
        CandidateFamily::Combo => ("Multi-Ball Carom", 82),
        CandidateFamily::ClusterClear => ("Cluster Break", 55),
        CandidateFamily::Defense => ("Safety Tuck", 40),
    }
}
