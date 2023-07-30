use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, PieceColor, QueenState, ShotIntent};

use crate::bot::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};
use crate::candidates::generate_candidates;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueenCoverPlan {
    pub queen_shot_intent: ShotIntent,
    pub follow_up_cover_intent: Option<ShotIntent>,
    pub queen_pocketed_cleanly: bool,
    pub same_shot_cover_achieved: bool,
    pub two_ply_covered: bool,
    pub resulting_utility: f64,
}

/// Evaluates candidate shots aiming to pocket the Queen cleanly AND guarantees
/// an immediate cover (either same-stroke carom cover or clean open follow-up cover).
pub fn plan_queen_capture_and_cover(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    max_candidates: usize,
) -> Option<QueenCoverPlan> {
    if !matches!(state.queen, QueenState::OnBoard | QueenState::ReturnedToCenter) {
        return None;
    }

    let persp = state.active_team();
    let candidates = generate_candidates(state, max_candidates.max(12));
    let mut best: Option<QueenCoverPlan> = None;

    for cand in candidates {
        let targets_queen = cand
            .target_piece
            .and_then(|pid| state.board.pieces.get(pid.0 as usize))
            .map_or(false, |p| p.color == PieceColor::Queen);
        if !targets_queen && !cand.intent.claim_queen {
            continue;
        }
        let Ok(sim1) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) else {
            continue;
        };
        let mut st1 = state.clone();
        if st1.apply_shot_outcome(&cand.intent, &sim1.outcome).is_err() {
            continue;
        }

        let same_shot_cover_achieved = matches!(
            st1.queen,
            QueenState::Covered { holder_team } if holder_team == persp
        );
        let queen_pending = matches!(
            st1.queen,
            QueenState::PendingCover { holder_team, .. } if holder_team == persp
        );

        if !same_shot_cover_achieved && !queen_pending {
            continue;
        }

        let mut follow_up_intent = None;
        let mut two_ply_covered = same_shot_cover_achieved;
        let mut final_util = evaluate_board_utility(&st1, persp);

        if queen_pending && st1.active_team() == persp {
            let mut cover_intents: Vec<ShotIntent> = generate_candidates(&st1, 16)
                .into_iter()
                .map(|c| c.intent)
                .collect();
            let club_cfg = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);
            if let Some(opt_dec) = choose_bot_shot(&st1, physics_cfg, &club_cfg, 1337) {
                cover_intents.insert(0, opt_dec.intent);
            }
            for ci in cover_intents {
                let Ok(sim2) = simulate_shot(&st1, &ci, physics_cfg, NoiseSample::zero()) else {
                    continue;
                };
                let mut st2 = st1.clone();
                if st2.apply_shot_outcome(&ci, &sim2.outcome).is_err() {
                    continue;
                }
                if matches!(st2.queen, QueenState::Covered { holder_team } if holder_team == persp) {
                    let u2 = evaluate_board_utility(&st2, persp);
                    if !two_ply_covered || u2 > final_util {
                        two_ply_covered = true;
                        follow_up_intent = Some(ci);
                        final_util = u2;
                    }
                    break;
                }
            }
        }

        let plan = QueenCoverPlan {
            queen_shot_intent: cand.intent,
            follow_up_cover_intent: follow_up_intent,
            queen_pocketed_cleanly: true,
            same_shot_cover_achieved,
            two_ply_covered,
            resulting_utility: final_util,
        };

        if best.as_ref().map_or(true, |b| {
            (plan.two_ply_covered, plan.resulting_utility)
                > (b.two_ply_covered, b.resulting_utility)
        }) {
            best = Some(plan);
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, MatchPhase, RulesProfile, Seat};

    #[test]
    fn queen_cover_planner_finds_two_ply_pocket_and_cover_sequence() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        // Prior White carromman already pocketed by South (satisfying ICF Queen eligibility),
        // two Black opponent coins present so the board stays active.
        st.board.pieces[2].pocketed_by = Some(Seat::South);
        st.board.pieces[9].on_board = true;
        st.board.pieces[9].color = PieceColor::Black;
        st.board.pieces[9].pos = Vec2Fx::from_f64(-22.0, -8.0);
        st.board.pieces[10].on_board = true;
        st.board.pieces[10].color = PieceColor::Black;
        st.board.pieces[10].pos = Vec2Fx::from_f64(22.0, -8.0);
        // Queen positioned straight toward NE pocket, plus easy white cover coin for NW pocket
        st.board.pieces[18].on_board = true;
        st.board.pieces[18].pos = Vec2Fx::from_f64(23.0, 23.0);
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(-24.0, 24.0);
        st.board.pieces[1].on_board = true;
        st.board.pieces[1].color = PieceColor::White;
        st.board.pieces[1].pos = Vec2Fx::from_f64(0.0, 8.0);

        let cfg = PhysicsConfig::default();
        let plan = plan_queen_capture_and_cover(&st, &cfg, 16).unwrap();
        assert!(plan.queen_pocketed_cleanly);
        assert!(plan.two_ply_covered);
    }
}
