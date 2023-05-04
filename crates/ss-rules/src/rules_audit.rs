use crate::board::PieceColor;
use crate::error::RulesError;
use crate::fsm::{MatchPhase, MatchState, QueenState};

/// Audits global structural invariants of a `MatchState`, verifying conservation
/// of the 19 pieces, Queen state consistency with board presence, and score bounds.
pub fn audit_match_invariants(state: &MatchState) -> Result<(), RulesError> {
    state.spec.validate()?;
    state.profile.validate()?;
    state.board.validate(&state.spec)?;

    let w = state.board.count_on_board(PieceColor::White)
        + state.board.count_pocketed(PieceColor::White);
    let b = state.board.count_on_board(PieceColor::Black)
        + state.board.count_pocketed(PieceColor::Black);
    let q = state.board.count_on_board(PieceColor::Queen)
        + state.board.count_pocketed(PieceColor::Queen);

    if w != 9 || b != 9 || q != 1 {
        return Err(RulesError::InvalidBoardState {
            reason: format!("piece conservation violated: W={w}, B={b}, Q={q}"),
        });
    }

    let queen_on_board = state.board.pieces[18].on_board;
    match state.queen {
        QueenState::OnBoard | QueenState::ReturnedToCenter => {
            if !queen_on_board {
                return Err(RulesError::InvalidBoardState {
                    reason: "queen state indicates OnBoard/Returned, but Queen piece is off-board"
                        .to_string(),
                });
            }
        }
        QueenState::PendingCover { .. } | QueenState::Covered { .. } => {
            if queen_on_board && !matches!(state.phase, MatchPhase::BoardComplete { .. }) {
                return Err(RulesError::InvalidBoardState {
                    reason: "queen state indicates pocketed/covered, but Queen piece is on-board"
                        .to_string(),
                });
            }
        }
    }

    if state.scores[0] > state.profile.target_match_points
        || state.scores[1] > state.profile.target_match_points
    {
        return Err(RulesError::InvalidBoardState {
            reason: "team score exceeds match target cap".to_string(),
        });
    }
    Ok(())
}
