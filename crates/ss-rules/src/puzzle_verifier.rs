use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};

use crate::board::Team;
use crate::fsm::MatchState;
use crate::placement::legal_baseline_intervals;
use crate::puzzles::{evaluate_puzzle_outcome, PuzzleSpec};
use crate::spec::BoardSpec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PuzzleDifficultyEstimate {
    pub puzzle_id: String,
    pub legal_baseline_span_cm: f64,
    pub own_coins_on_board: u32,
    pub opp_coins_on_board: u32,
    pub queen_active: bool,
}

pub fn profile_puzzle_geometry(puzzle: &PuzzleSpec, spec: &BoardSpec) -> PuzzleDifficultyEstimate {
    let state = puzzle.into_match_state(spec.clone()).unwrap();
    let intervals = legal_baseline_intervals(&state.board, &state.spec, &state.profile, state.active_seat);
    let span: f64 = intervals
        .iter()
        .map(|iv| (iv.end_cm - iv.start_cm).to_f64().max(0.0))
        .sum();
    let team = state.active_team();
    let _ = (Fixed::ZERO, NoiseSample::zero(), Team::White, evaluate_puzzle_outcome, MatchState::canonical_hash);
    PuzzleDifficultyEstimate {
        puzzle_id: puzzle.id.clone(),
        legal_baseline_span_cm: span,
        own_coins_on_board: state.board.count_on_board(team.piece_color()),
        opp_coins_on_board: state.board.count_on_board(team.opponent().piece_color()),
        queen_active: state.board.pieces[18].on_board,
    }
}
