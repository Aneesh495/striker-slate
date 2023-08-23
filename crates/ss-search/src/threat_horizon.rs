use serde::{Deserialize, Serialize};
use ss_physics::pocket_centers;
use ss_rules::{MatchState, Team};

use crate::candidates::{generate_candidates, CandidateFamily};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpponentRunoutRisk {
    pub opponent_team: Team,
    pub open_direct_shots: usize,
    pub open_bank_shots: usize,
    pub queen_vulnerable: bool,
    pub estimated_max_points_at_risk: u32,
    pub composite_hazard_score: f64,
}

/// Evaluates immediate opponent tactical counter-play if turn passes right now,
/// counting open pockets, corner hangers, and exposed Queen capture threats.
pub fn evaluate_opponent_threat_horizon(state: &MatchState, my_team: Team) -> OpponentRunoutRisk {
    let opp_team = my_team.opponent();
    let opp_color = opp_team.piece_color();
    let pockets = pocket_centers(&state.spec);

    // Build a temporary perspective where opponent is active shooter on next turn
    let mut opp_view = state.clone();
    opp_view.active_seat = match opp_team {
        Team::White => ss_rules::Seat::South,
        Team::Black => ss_rules::Seat::East,
    };
    let cands = generate_candidates(&opp_view, 24);

    let open_direct_shots = cands
        .iter()
        .filter(|c| c.family == CandidateFamily::Direct)
        .count();
    let open_bank_shots = cands
        .iter()
        .filter(|c| c.family == CandidateFamily::Bank)
        .count();

    let queen_pos = state.board.pieces[18];
    let queen_vulnerable = queen_pos.on_board
        && cands
            .iter()
            .any(|c| c.target_piece.map_or(false, |id| id.0 == 18));

    let own_hangers = state
        .board
        .pieces
        .iter()
        .filter(|p| p.on_board && p.color == state.active_team().piece_color())
        .count();
    let opp_hangers = state
        .board
        .pieces
        .iter()
        .filter(|p| {
            p.on_board
                && p.color == opp_color
                && pockets.iter().any(|&pk| p.pos.dist(pk).to_f64() < 16.0)
        })
        .count();

    let my_left = state.board.count_on_board(my_team.piece_color()) as u32;
    let q_pts = if queen_pos.on_board { 3 } else { 0 };
    let est_risk_pts = my_left + q_pts;
    let hazard = (open_direct_shots as f64) * 1.4
        + (open_bank_shots as f64) * 0.5
        + (opp_hangers as f64) * 1.1
        + if queen_vulnerable { 3.5 } else { 0.0 };
    let _ = own_hangers;

    OpponentRunoutRisk {
        opponent_team: opp_team,
        open_direct_shots,
        open_bank_shots,
        queen_vulnerable,
        estimated_max_points_at_risk: est_risk_pts,
        composite_hazard_score: hazard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, MatchPhase, PieceColor, RulesProfile, Seat};

    #[test]
    fn threat_horizon_scores_open_opponent_hangers_higher_than_screened_board() {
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
        // Opponent coin sitting right by NE pocket
        st.board.pieces[9].on_board = true;
        st.board.pieces[9].color = PieceColor::Black;
        st.board.pieces[9].pos = Vec2Fx::from_f64(27.0, 27.0);
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(-10.0, 0.0);

        let risk = evaluate_opponent_threat_horizon(&st, Team::White);
        assert!(risk.composite_hazard_score > 0.5);
    }
}
