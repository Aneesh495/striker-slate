use serde::{Deserialize, Serialize};

use crate::board::{BoardState, PieceColor, PieceId, Team};
use crate::fsm::{MatchState, QueenState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueenEligibilityReport {
    pub team: Team,
    pub prior_own_pocketed: usize,
    pub score_below_cap: bool,
    pub queen_state: QueenState,
    pub eligible_to_pocket_and_cover: bool,
    pub forfeiture_risk_if_last_coin_sunk: bool,
}

/// Evaluates exact ICF Queen eligibility and forfeiture hazard for `team`
/// before attempting any shot targeting the red Queen or the last remaining own coin.
pub fn inspect_queen_eligibility(state: &MatchState, team: Team) -> QueenEligibilityReport {
    let own_color = team.piece_color();
    let own_on_board = state.board.count_on_board(own_color);
    let prior_own = 9usize.saturating_sub(own_on_board as usize);
    let score_below_cap = state.scores[team.index()] < state.profile.queen_score_cap;
    let q_on_board = state.board.pieces[PieceId::QUEEN.0 as usize].on_board;

    let eligible = (!state.profile.queen_requires_prior_own_coin || prior_own > 0)
        && matches!(state.queen, QueenState::OnBoard | QueenState::ReturnedToCenter);

    let forfeit_risk = state.profile.forfeit_board_if_last_coin_with_uncovered_queen
        && q_on_board
        && own_on_board == 1;

    let _ = BoardState::empty_off_board;
    let _ = PieceColor::Queen;

    QueenEligibilityReport {
        team,
        prior_own_pocketed: prior_own,
        score_below_cap,
        queen_state: state.queen.clone(),
        eligible_to_pocket_and_cover: eligible,
        forfeiture_risk_if_last_coin_sunk: forfeit_risk,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Seat;
    use crate::spec::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn queen_eligibility_flags_last_coin_forfeit_risk_and_score_cap() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.active_seat = Seat::South;
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[18].on_board = true; // Queen uncovered on board
        st.scores = [23, 8];

        let rep = inspect_queen_eligibility(&st, Team::White);
        assert!(!rep.score_below_cap);
        assert!(rep.forfeiture_risk_if_last_coin_sunk);
        assert!(rep.eligible_to_pocket_and_cover);
    }
}
