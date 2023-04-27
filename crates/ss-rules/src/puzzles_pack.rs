use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Vec2Fx};

use crate::board::{BoardState, PieceColor, PieceId, PieceState, Seat, Team};
use crate::fsm::QueenState;
use crate::puzzles::{PuzzleObjective, PuzzleSpec};
use crate::spec::BoardSpec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PuzzlePackStats {
    pub total_puzzles: usize,
    pub categories: Vec<(String, usize)>,
}

fn custom_board_checked(placed: &[(u8, f64, f64)], spec: &BoardSpec) -> BoardState {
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
    for p in &mut b.pieces {
        if !p.on_board && p.color != PieceColor::Queen {
            p.pocketed_by = Some(if p.color == PieceColor::White {
                Seat::South
            } else {
                Seat::North
            });
        }
    }
    debug_assert!(b.validate(spec).is_ok());
    b
}

/// Extended curated puzzle suite covering ICF competition traps, cuts, banks,
/// doubles turn transitions, due recovery, and multi-coin clears.
pub fn extended_puzzle_pack(spec: &BoardSpec) -> Vec<PuzzleSpec> {
    vec![
        PuzzleSpec {
            id: "ext-thin-cut-07".to_string(),
            title: "Thin Back-Cut to Top-Left".to_string(),
            category: "Direct".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "Slice White #2 thinly along the upper rail into the top-left pocket.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: custom_board_checked(&[(2, -16.0, 26.5), (10, -2.0, 12.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(2) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-queen-cover-split-08".to_string(),
            title: "Queen Pending Immediate Cover".to_string(),
            category: "Queen Cover".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "Queen is already pending cover; sink White #3 cleanly without scratching.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::PendingCover {
                holder_team: Team::White,
                pocketed_turn_index: 4,
            },
            board: custom_board_checked(&[(3, 21.5, 22.5), (11, 14.0, 10.0), (12, -15.0, -4.0)], spec),
            objective: PuzzleObjective::PocketAndCoverQueenInOneShot,
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-back-pocket-rebound-09".to_string(),
            title: "Return-Shot Rear Pocket Cut".to_string(),
            category: "Bank".to_string(),
            difficulty: "Advanced".to_string(),
            description: "Rebound off the North rail to pocket White #4 near the South-Right pocket.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::Black },
            board: custom_board_checked(&[(4, 24.0, -26.0), (9, 8.0, -14.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(4) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-kiss-carom-10".to_string(),
            title: "Two-White Kiss Carom".to_string(),
            category: "Combo".to_string(),
            difficulty: "Advanced".to_string(),
            description: "Drive White #0 into White #1 perched at the top-right pocket jaw.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: custom_board_checked(&[(0, 17.5, 16.0), (1, 27.5, 26.5), (9, -8.0, 6.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(1) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-doubles-east-11".to_string(),
            title: "East Baseline Angle Control".to_string(),
            category: "Direct".to_string(),
            difficulty: "Intermediate".to_string(),
            description: "From the East seat, sink Black #9 into the top-left pocket.".to_string(),
            active_seat: Seat::East,
            queen_state: QueenState::Covered { holder_team: Team::Black },
            board: custom_board_checked(&[(9, -22.0, 22.0), (0, 6.0, 4.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(9) },
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-due-escape-12".to_string(),
            title: "Hanger Danger Avoidance".to_string(),
            category: "Safety".to_string(),
            difficulty: "Advanced".to_string(),
            description: "Pocket White #5 while keeping the striker out of the corner pocket.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: custom_board_checked(&[(5, 29.0, 29.0), (9, -18.0, 5.0)], spec),
            objective: PuzzleObjective::EscapeDueWithoutFoul,
            max_shots: 1,
        },
        PuzzleSpec {
            id: "ext-triple-sweep-13".to_string(),
            title: "Three-Coin Sweep".to_string(),
            category: "Endgame".to_string(),
            difficulty: "Master".to_string(),
            description: "Clear three scattered White coins in at most 3 strokes.".to_string(),
            active_seat: Seat::South,
            queen_state: QueenState::Covered { holder_team: Team::White },
            board: custom_board_checked(
                &[(0, 21.0, 21.0), (1, -22.0, 20.0), (2, 19.0, -18.0), (9, 0.0, 3.0)],
                spec,
            ),
            objective: PuzzleObjective::ClearAllOwnCoins { max_shots: 3 },
            max_shots: 3,
        },
        PuzzleSpec {
            id: "ext-west-bank-14".to_string(),
            title: "West Seat Cross-Table Bank".to_string(),
            category: "Bank".to_string(),
            difficulty: "Master".to_string(),
            description: "From West seat, bank off the South rail to clear Black #10.".to_string(),
            active_seat: Seat::West,
            queen_state: QueenState::Covered { holder_team: Team::Black },
            board: custom_board_checked(&[(10, 23.0, -19.0), (0, 6.0, -10.0)], spec),
            objective: PuzzleObjective::PocketSpecificPiece { piece_id: PieceId(10) },
            max_shots: 1,
        },
    ]
}

/// Generates a deterministic non-overlapping procedural puzzle board with `n_own` and `n_opp`
/// coins plus optional Queen on the board.
pub fn generate_procedural_puzzle(
    spec: &BoardSpec,
    seed: u64,
    n_own: usize,
    n_opp: usize,
    with_queen: bool,
) -> PuzzleSpec {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let mut placed: Vec<(u8, f64, f64)> = Vec::new();
    let min_sep = spec.coin_diameter_cm.to_f64() + 0.5;

    let sample_free = |r: &mut ChaCha8Rng, existing: &[(u8, f64, f64)]| -> (f64, f64) {
        for _ in 0..80 {
            let x = (r.next_f64() - 0.5) * 58.0;
            let y = (r.next_f64() - 0.5) * 58.0;
            if (y + spec.baseline_center_offset_cm.to_f64()).abs() < 4.5 {
                continue;
            }
            if existing.iter().all(|&(_, px, py)| (px - x).hypot(py - y) >= min_sep) {
                return (x, y);
            }
        }
        (0.0, 0.0)
    };

    for i in 0..n_own.clamp(1, 9) {
        let (x, y) = sample_free(&mut rng, &placed);
        placed.push((i as u8, x, y));
    }
    for i in 0..n_opp.min(9) {
        let (x, y) = sample_free(&mut rng, &placed);
        placed.push(((9 + i) as u8, x, y));
    }
    if with_queen {
        let (x, y) = sample_free(&mut rng, &placed);
        placed.push((18, x, y));
    }

    let board = custom_board_checked(&placed, spec);
    PuzzleSpec {
        id: format!("proc-{seed}"),
        title: format!("Procedural Drill #{seed}"),
        category: "Procedural".to_string(),
        difficulty: if with_queen { "Intermediate" } else { "Club" }.to_string(),
        description: "Generated non-overlapping training position.".to_string(),
        active_seat: Seat::South,
        queen_state: if with_queen {
            QueenState::OnBoard
        } else {
            QueenState::Covered {
                holder_team: Team::Black,
            }
        },
        board,
        objective: PuzzleObjective::PocketAnyOwnCoin,
        max_shots: 2,
    }
}
