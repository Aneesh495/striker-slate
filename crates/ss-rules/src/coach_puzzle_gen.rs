use ss_math::{SplitMix64, Vec2Fx};

use crate::board::{BoardState, PieceColor, PieceId, Seat};
use crate::fsm::QueenState;
use crate::placement::legal_baseline_intervals;
use crate::puzzles::{PuzzleObjective, PuzzleSpec};
use crate::spec::{BoardSpec, RulesProfile};

/// Procedurally generates non-overlapping Carrom coaching drills parameterized by
/// difficulty tier (`cut-drill`, `queen-cover-drill`, `due-escape-drill`), verifying
/// baseline legality and board constraints before returning.
pub fn generate_verified_coach_drills(
    spec: &BoardSpec,
    count: usize,
    seed: u64,
) -> Vec<PuzzleSpec> {
    let mut rng = SplitMix64::new(seed);
    let mut drills = Vec::with_capacity(count);
    let profile = RulesProfile::training_puzzle();

    for i in 0..count {
        let kind = i % 3;
        let mut board = BoardState::empty_off_board();

        // Keep one opponent coin on board so every generated scenario is valid active play
        board.pieces[9].on_board = true;
        board.pieces[9].color = PieceColor::Black;
        board.pieces[9].pos = Vec2Fx::from_f64(
            -16.0 + (rng.next_f64() - 0.5) * 6.0,
            -14.0 + (rng.next_f64() - 0.5) * 4.0,
        );

        let (title, category, difficulty, description, queen_state, objective) = match kind {
            0 => {
                // Pocket angle drill near NE or NW quadrant
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                board.pieces[0].on_board = true;
                board.pieces[0].color = PieceColor::White;
                board.pieces[0].pos = Vec2Fx::from_f64(
                    sign * (15.0 + rng.next_f64() * 8.0),
                    14.0 + rng.next_f64() * 9.0,
                );
                (
                    format!("Procedural Cut Drill #{}", i + 1),
                    "Cut Angles".to_string(),
                    "club".to_string(),
                    "Sink the isolated target carromman into the top corner pocket without clipping adjacent defenders.".to_string(),
                    QueenState::OnBoard,
                    PuzzleObjective::PocketSpecificPiece {
                        piece_id: PieceId(0),
                    },
                )
            }
            1 => {
                // Queen + near-pocket White cover drill
                board.pieces[2].pocketed_by = Some(Seat::South);
                board.pieces[18].on_board = true;
                board.pieces[18].color = PieceColor::Queen;
                board.pieces[18].pos = Vec2Fx::from_f64(
                    18.0 + rng.next_f64() * 5.0,
                    18.0 + rng.next_f64() * 5.0,
                );
                board.pieces[0].on_board = true;
                board.pieces[0].color = PieceColor::White;
                board.pieces[0].pos = Vec2Fx::from_f64(
                    -18.0 - rng.next_f64() * 5.0,
                    18.0 + rng.next_f64() * 5.0,
                );
                (
                    format!("Queen Sequence Drill #{}", i + 1),
                    "Queen Strategy".to_string(),
                    "master".to_string(),
                    "Sink the Queen and retain turn initiative to cover immediately.".to_string(),
                    QueenState::OnBoard,
                    PuzzleObjective::PocketAndCoverQueenInOneShot,
                )
            }
            _ => {
                // Due-escape clean clearance
                board.pieces[0].on_board = true;
                board.pieces[0].color = PieceColor::White;
                board.pieces[0].pos = Vec2Fx::from_f64(
                    (rng.next_f64() - 0.5) * 18.0,
                    18.0 + rng.next_f64() * 6.0,
                );
                (
                    format!("Safe Pocket & Escape #{}", i + 1),
                    "Safety".to_string(),
                    "club".to_string(),
                    "Score cleanly while avoiding high-speed scratch vectors into bottom pockets.".to_string(),
                    QueenState::OnBoard,
                    PuzzleObjective::EscapeDueWithoutFoul,
                )
            }
        };

        if board.validate(spec).is_err()
            || legal_baseline_intervals(&board, spec, &profile, Seat::South).is_empty()
        {
            continue;
        }

        drills.push(PuzzleSpec {
            id: format!("proc-drill-{:03}", i + 1),
            title,
            category,
            difficulty,
            description,
            active_seat: Seat::South,
            queen_state,
            board,
            objective,
            max_shots: 3,
        });
    }

    drills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_drill_generator_produces_valid_solvable_setups() {
        let spec = BoardSpec::icf_standard();
        let drills = generate_verified_coach_drills(&spec, 9, 2026);
        assert_eq!(drills.len(), 9);
        for d in &drills {
            assert!(d.into_match_state(spec.clone()).is_ok());
        }
    }
}
