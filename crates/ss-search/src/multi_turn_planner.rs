use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::candidates::generate_candidates;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwoTurnSequencePlan {
    pub first_intent: ShotIntent,
    pub second_intent: Option<ShotIntent>,
    pub ply1_turn_retained: bool,
    pub ply2_pocketed_count: usize,
    pub cumulative_utility: f64,
}

/// Evaluates two-ply tactical continuation plans (`Shot 1 -> Keep Turn -> Shot 2`),
/// finding cue-positioning & cluster-opening sequences that unlock consecutive pockets.
pub fn plan_two_turn_continuation(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    top_k_first: usize,
    top_k_second: usize,
) -> Option<TwoTurnSequencePlan> {
    let persp = state.active_team();
    let first_cands = generate_candidates(state, top_k_first.max(6));
    let mut best: Option<TwoTurnSequencePlan> = None;

    for c1 in first_cands {
        let Ok(sim1) = simulate_shot(state, &c1.intent, physics_cfg, NoiseSample::zero()) else {
            continue;
        };
        let mut st1 = state.clone();
        let Ok(tr1) = st1.apply_shot_outcome(&c1.intent, &sim1.outcome) else {
            continue;
        };

        let u1 = evaluate_board_utility(&st1, persp);
        let mut plan = TwoTurnSequencePlan {
            first_intent: c1.intent,
            second_intent: None,
            ply1_turn_retained: tr1.turn_kept && st1.active_team() == persp,
            ply2_pocketed_count: 0,
            cumulative_utility: u1,
        };

        if plan.ply1_turn_retained {
            let second_cands = generate_candidates(&st1, top_k_second.max(6));
            for c2 in second_cands {
                let Ok(sim2) = simulate_shot(&st1, &c2.intent, physics_cfg, NoiseSample::zero()) else {
                    continue;
                };
                let mut st2 = st1.clone();
                if st2.apply_shot_outcome(&c2.intent, &sim2.outcome).is_err() {
                    continue;
                }
                let u2 = evaluate_board_utility(&st2, persp);
                if u2 > plan.cumulative_utility || plan.second_intent.is_none() {
                    plan.cumulative_utility = u2;
                    plan.second_intent = Some(c2.intent);
                    plan.ply2_pocketed_count = sim2.outcome.pocketed_pieces.len();
                }
            }
        }

        if best
            .as_ref()
            .map_or(true, |b| plan.cumulative_utility > b.cumulative_utility)
        {
            best = Some(plan);
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, MatchPhase, PieceColor, QueenState, RulesProfile, Seat};

    #[test]
    fn two_turn_planner_links_opening_pot_with_follow_up_pocket() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        st.queen = QueenState::Covered {
            holder_team: ss_rules::Team::White,
        };
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(25.0, 25.0);
        st.board.pieces[1].on_board = true;
        st.board.pieces[1].color = PieceColor::White;
        st.board.pieces[1].pos = Vec2Fx::from_f64(-24.0, 24.0);
        st.board.pieces[9].on_board = true;
        st.board.pieces[9].color = PieceColor::Black;
        st.board.pieces[9].pos = Vec2Fx::from_f64(0.0, -5.0);

        let cfg = PhysicsConfig::default();
        let plan = plan_two_turn_continuation(&st, &cfg, 8, 8).unwrap();
        assert!(plan.cumulative_utility > 0.0);
    }
}
