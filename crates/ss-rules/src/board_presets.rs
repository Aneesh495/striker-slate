use serde::{Deserialize, Serialize};
use crate::{BoardSpec, BoardState, GameMode, MatchState, PieceColor, PieceId, PieceState, QueenState, RulesProfile, Seat, Team};
use ss_math::Vec2Fx;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedBoardPreset {
    pub id: String,
    pub title: String,
    pub description: String,
    pub state: MatchState,
}

fn build_preset_board(placed: &[(u8, f64, f64)], spec: &BoardSpec) -> BoardState {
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

/// Curated tournament and edge-case board presets used for UI quick-load,
/// regression testing, and human/bot strategy demonstrations.
pub fn tournament_board_presets(spec: &BoardSpec) -> Vec<NamedBoardPreset> {
    let prof = RulesProfile::icf_official(false);
    vec![
        NamedBoardPreset {
            id: "preset-queen-cover-trap".to_string(),
            title: "Queen Cover Trap (1 Own Coin Left)".to_string(),
            description: "White has 1 coin left while Queen is still on board; clearing the coin first forfeits.".to_string(),
            state: MatchState::from_custom_board(
                GameMode::TrainingPuzzle,
                spec.clone(),
                prof.clone(),
                build_preset_board(&[(0, 26.0, 26.0), (18, 12.0, 14.0), (9, -14.0, 8.0), (10, -20.0, -5.0)], spec),
                Seat::South,
                QueenState::OnBoard,
            ).unwrap(),
        },
        NamedBoardPreset {
            id: "preset-22pt-queen-cap".to_string(),
            title: "22-Point Queen Cap Endgame".to_string(),
            description: "White leads 23-18; Queen carries 0 bonus points for White under ICF Law 92.".to_string(),
            state: {
                let mut m = MatchState::from_custom_board(
                    GameMode::LocalHotSeat,
                    spec.clone(),
                    prof.clone(),
                    build_preset_board(&[(0, 18.0, 18.0), (1, -18.0, 18.0), (18, 0.0, 0.0), (9, 8.0, -8.0)], spec),
                    Seat::South,
                    QueenState::OnBoard,
                ).unwrap();
                m.scores = [23, 18];
                m
            },
        },
        NamedBoardPreset {
            id: "preset-baseline-fortress".to_string(),
            title: "Baseline Fortress & Bank Lanes".to_string(),
            description: "Black coins guard the South baseline, forcing tight base-circle placement or banks.".to_string(),
            state: MatchState::from_custom_board(
                GameMode::TrainingPuzzle,
                spec.clone(),
                prof,
                build_preset_board(
                    &[(9, -12.0, -25.26), (10, 0.0, -25.26), (11, 12.0, -25.26), (0, -24.0, 20.0), (1, 22.0, 18.0)],
                    spec,
                ),
                Seat::South,
                QueenState::Covered { holder_team: Team::White },
            ).unwrap(),
        },
    ]
}
