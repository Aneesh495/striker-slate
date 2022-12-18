use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

use crate::board::{BoardState, PieceColor, PieceId, PieceState, Seat, Team};
use crate::error::RulesError;
use crate::fsm::{MatchState, QueenState};
use crate::spec::{BoardSpec, GameMode, RulesProfile};

/// Objective criteria for training puzzles and setup drills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PuzzleObjective {
    PocketAnyOwnCoin,
    PocketAndCoverQueenInOneShot,
    PocketSpecificPiece { piece_id: PieceId },
    EscapeDueWithoutFoul,
    ClearAllOwnCoins { max_shots: u32 },
}

/// Self-contained Carrom board setup puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleSpec {
    pub id: String,
    pub title: String,
    pub category: String,
    pub difficulty: String,
    pub description: String,
    pub active_seat: Seat,
    pub queen_state: QueenState,
    pub board: BoardState,
    pub objective: PuzzleObjective,
    pub max_shots: u32,
}

impl PuzzleSpec {
    pub fn into_match_state(&self, spec: BoardSpec) -> Result<MatchState, RulesError> {
        MatchState::from_custom_board(
            GameMode::TrainingPuzzle,
            spec,
            RulesProfile::training_puzzle(),
            self.board.clone(),
            self.active_seat,
            self.queen_state,
        )
    }
}

/// Evaluates whether a puzzle objective has been satisfied by a match transition.
pub fn evaluate_puzzle_outcome(
    puzzle: &PuzzleSpec,
    before: &MatchState,
    after: &MatchState,
    shots_taken: u32,
) -> (bool, String) {
    if shots_taken > puzzle.max_shots {
        return (false, "shot budget exceeded".to_string());
    }
    let team = puzzle.active_seat.team();
    match &puzzle.objective {
        PuzzleObjective::PocketAnyOwnCoin => {
            let b = before.board.count_pocketed(team.piece_color());
            let a = after.board.count_pocketed(team.piece_color());
            if a > b && after.dues.pending_dues[team.index()] == before.dues.pending_dues[team.index()] {
                (true, "pocketed own coin cleanly".to_string())
            } else {
                (false, "did not pocket own coin cleanly".to_string())
            }
        }
        PuzzleObjective::PocketAndCoverQueenInOneShot => {
            if matches!(after.queen, QueenState::Covered { holder_team } if holder_team == team) {
                (true, "queen pocketed and covered".to_string())
            } else {
                (false, "queen not yet covered".to_string())
            }
        }
        PuzzleObjective::PocketSpecificPiece { piece_id } => {
            if !after.board.pieces[piece_id.0 as usize].on_board {
                (true, format!("piece #{} pocketed", piece_id.0))
            } else {
                (false, format!("piece #{} remains on board", piece_id.0))
            }
        }
        PuzzleObjective::EscapeDueWithoutFoul => {
            if after.dues.pending_dues[team.index()] == 0 && after.active_seat == puzzle.active_seat {
                (true, "retained turn without due".to_string())
            } else {
                (false, "failed to retain turn safely".to_string())
            }
        }
        PuzzleObjective::ClearAllOwnCoins { .. } => {
            if after.board.count_on_board(team.piece_color()) == 0 {
                (true, "cleared all own coins".to_string())
            } else {
                (false, "coins remain on board".to_string())
            }
        }
    }
}

fn make_custom_board(placed: &[(u8, f64, f64)], spec: &BoardSpec) -> BoardState {
    let mut b = BoardState::empty_off_board();
    for &(id, x, y) in placed {
        let pid = PieceId(id);
        b.pieces[id as usize] = PieceState {
            id: pid,
            color: pid.color(),
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    // Mark remaining white/black coins as already pocketed for rule consistency
    for p in &mut b.pieces {
        if !p.on_board && p.color != PieceColor::Queen {
            p.pocketed_by = Some(if p.color == PieceColor::White {
                Seat::South
            } else {
                Seat::East
            });
        }
    }
    debug_assert!(b.validate(spec).is_ok());
    b
}

/// Returns 8 curated deterministic training and rules puzzles covering direct cuts,
/// rebounds, queen-cover combos, baseline obstacles, and endgame clears.
pub fn builtin_puzzles(spec: &BoardSpec) -> Vec<PuzzleSpec> {
    vec![
        PuzzleSpec {
            id: "direct-corner-01".to_string(),
            title: "Straight Corner Cut".to_string(),
            category: "Direct".to_string(),
            difficulty: "Beginner".to_string(),
            description: "Pocket the White coin near the top-right corner pocket cleanly.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: make_custom_board(&[(0, 22.0, 22.0), (9, -15.0, 12.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(0) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "queen-combo-cover-02".to_string(),
            title: "Same-Stroke Queen & Cover".to_string(),
            category: "Queen Cover".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "Pocket the Queen and follow or split into your White coin in one shot.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::OnBoard,
            board: make_custom_board(&[(18, 20.0, 19.5), (0, 26.0, 26.0), (9, -12.0, -5.0)], spec),
            objective: PuzzleObjective::PocketAndCoverQueenInOneShot,
            max_shots: 1,
        },
        PuzzleSpec {
            id: "bank-rebound-03".to_string(),
            title: "Single-Rail Bank Escape".to_string(),
            category: "Bank".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "Direct path is blocked by a Black coin; bank off the top rail into the bottom-right pocket or left rail.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: make_custom_board(&[(0, -24.0, 18.0), (9, -12.0, 4.0), (10, -20.0, 0.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(0) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "baseline-jam-04".to_string(),
            title: "Baseline Blocker Navigation".to_string(),
            category: "Placement".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "Place the striker in a legal baseline gap and pocket White #1.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: make_custom_board(
                &[(9, 0.0, -25.26), (10, -8.0, -25.26), (1, 18.0, 16.0)],
                spec,
            ),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(1) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "double-clear-05".to_string(),
            title: "Two-Coin Endgame Finish".to_string(),
            category: "Endgame".to_string(),
            difficulty: "Advanced".to_string(),
            description: "Clear your final two White coins without fouling in at most 2 shots.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: make_custom_board(
                &[(0, 23.0, 20.0), (1, -21.0, 21.0), (9, 0.0, 8.0), (10, 4.0, -2.0)],
                spec,
            ),
            objective: PuzzleObjective::ClearAllOwnCoins { max_shots: 2 },
            max_shots: 2,
        },
        PuzzleSpec {
            id: "center-cluster-06".to_string(),
            title: "Center Cluster Split".to_string(),
            category: "Cluster".to_string(),
            difficulty: "Advanced".to_string(),
            description: "Break the central cluster and sink any White coin cleanly.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::OnBoard,
            board: make_custom_board(
                &[(18, 0.0, 0.0), (0, 3.2, 0.0), (1, -3.2, 0.0), (9, 0.0, 3.2), (10, 0.0, -3.2)],
                spec,
            ),
            objective: PuzzleObjective::PocketAnyOwnCoin,
            max_shots: 1,
        },
    ]
}
