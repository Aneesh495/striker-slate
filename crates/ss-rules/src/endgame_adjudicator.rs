use serde::{Deserialize, Serialize};

use crate::board::{BoardState, PieceColor, Team};
use crate::fsm::{BoardEndReason, MatchState, QueenState};
use crate::spec::RulesProfile;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndgameSettlement {
    pub winner: Team,
    pub base_coin_points: u32,
    pub queen_bonus_awarded: u32,
    pub total_points: u32,
    pub reason: BoardEndReason,
    pub explanatory_clause: String,
}

/// Evaluates official ICF end-of-board settlement including edge cases:
/// - Last own coin pocketed while opponent has `N` coins left
/// - Queen covered by winner and `score < queen_score_cap` (22 pts)
/// - Last own coin pocketed when Queen is still uncovered (`ForfeitedLastCoinWithUncoveredQueen`)
/// - Both teams reach 0 coins simultaneously (`OpponentClearedOnFoul` / active shooter loses board if fouled)
pub fn adjudicate_endgame_board(
    state: &MatchState,
    striker_fouled: bool,
) -> Option<EndgameSettlement> {
    let white_left = state.board.count_on_board(PieceColor::White);
    let black_left = state.board.count_on_board(PieceColor::Black);
    let queen_on_board = state.board.count_on_board(PieceColor::Queen) > 0;

    if white_left > 0 && black_left > 0 {
        return None;
    }

    let shooter_team = state.active_team();
    let other_team = shooter_team.opponent();

    // Check simultaneous clear case first
    if white_left == 0 && black_left == 0 {
        let winner = if striker_fouled {
            other_team
        } else {
            shooter_team
        };
        let mut q_bonus = 0;
        if let QueenState::Covered { holder_team } = state.queen {
            if holder_team == winner
                && state.scores[winner.index()] < state.profile.queen_score_cap
            {
                q_bonus = state.profile.queen_bonus_points;
            }
        }
        let pts = 1.max(q_bonus);
        return Some(EndgameSettlement {
            winner,
            base_coin_points: 1,
            queen_bonus_awarded: q_bonus,
            total_points: pts,
            reason: BoardEndReason::ClearedAllCoins,
            explanatory_clause: "ICF Law 37/40 simultaneous zero-coin settlement".to_string(),
        });
    }

    let cleared_team = if white_left == 0 { Team::White } else { Team::Black };
    let losing_team = cleared_team.opponent();
    let opp_coins_left = state.board.count_on_board(losing_team.piece_color()) as u32;

    if queen_on_board && state.profile.forfeit_board_if_last_coin_with_uncovered_queen {
        return Some(EndgameSettlement {
            winner: losing_team,
            base_coin_points: opp_coins_left.max(1),
            queen_bonus_awarded: 0,
            total_points: opp_coins_left.max(1),
            reason: BoardEndReason::ForfeitedLastCoinWithUncoveredQueen,
            explanatory_clause:
                "ICF Law: sinking final carromman while Queen remains uncovered forfeits the board"
                    .to_string(),
        });
    }

    let queen_bonus_awarded = match state.queen {
        QueenState::Covered { holder_team }
            if holder_team == cleared_team
                && state.scores[cleared_team.index()] < state.profile.queen_score_cap =>
        {
            state.profile.queen_bonus_points
        }
        _ => 0,
    };
    let reason = if queen_bonus_awarded > 0 {
        BoardEndReason::ClearedWithQueenCover
    } else if striker_fouled && cleared_team != shooter_team {
        BoardEndReason::OpponentClearedOnFoul
    } else {
        BoardEndReason::ClearedAllCoins
    };

    Some(EndgameSettlement {
        winner: cleared_team,
        base_coin_points: opp_coins_left,
        queen_bonus_awarded,
        total_points: opp_coins_left + queen_bonus_awarded,
        reason,
        explanatory_clause: format!(
            "ICF scoring: {opp_coins_left} opponent coins + {queen_bonus_awarded} queen bonus"
        ),
    })
}

/// Checks whether a team has crossed the 22-point queen eligibility ceiling under ICF rules.
pub fn is_queen_bonus_eligible(profile: &RulesProfile, team_score: u32) -> bool {
    team_score < profile.queen_score_cap
}

/// Counts maximum achievable points remaining on `board` for `team` if it sweeps from here.
pub fn max_remaining_board_sweep_points(
    board: &BoardState,
    profile: &RulesProfile,
    team: Team,
    current_team_score: u32,
) -> u32 {
    let opp_left = board.count_on_board(team.opponent().piece_color()) as u32;
    let q_left = board.count_on_board(PieceColor::Queen) as u32;
    let q_bonus = if q_left > 0 && is_queen_bonus_eligible(profile, current_team_score) {
        profile.queen_bonus_points
    } else {
        0
    };
    opp_left + q_bonus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Seat;
    use crate::fsm::MatchPhase;
    use crate::spec::{BoardSpec, GameMode};

    #[test]
    fn adjudicator_respects_queen_cap_and_uncovered_queen_forfeit() {
        let spec = BoardSpec::icf_standard();
        let prof = RulesProfile::icf_official(false);
        let mut st = MatchState::new(GameMode::LocalHotSeat, spec, prof).unwrap();
        st.board = BoardState::empty_off_board();
        st.active_seat = Seat::South;
        st.phase = MatchPhase::NormalPlay;
        // Leave 2 black coins + Queen still on board while White has 0 coins
        st.board.pieces[9].on_board = true;
        st.board.pieces[10].on_board = true;
        st.board.pieces[18].on_board = true; // Queen uncovered!

        let forfeit = adjudicate_endgame_board(&st, false).unwrap();
        assert_eq!(forfeit.winner, Team::Black);
        assert_eq!(forfeit.reason, BoardEndReason::ForfeitedLastCoinWithUncoveredQueen);

        // Now mark Queen covered by White, score 23 (>= 22 cap) -> no 3-pt bonus
        st.board.pieces[18].on_board = false;
        st.queen = QueenState::Covered {
            holder_team: Team::White,
        };
        st.scores = [23, 10];
        let capped = adjudicate_endgame_board(&st, false).unwrap();
        assert_eq!(capped.winner, Team::White);
        assert_eq!(capped.queen_bonus_awarded, 0);
        assert_eq!(capped.total_points, 2);
    }
}
