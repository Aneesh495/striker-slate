use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

use crate::board::{BoardState, PieceColor, PieceId};
use crate::spec::BoardSpec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoredPiecePlacement {
    pub piece_id: PieceId,
    pub color: PieceColor,
    pub placed_pos_cm: (f64, f64),
    pub radial_offset_from_center_cm: f64,
}

/// Deterministically restores multiple owed coins (and optionally an uncovered Queen)
/// inside the `17.0 cm` center circle without overlapping any existing on-board coin,
/// packing Queen at center `(0, 0)` first when requested before due carrommen.
pub fn restore_multiple_pieces_to_center(
    board: &mut BoardState,
    spec: &BoardSpec,
    piece_ids_to_restore: &[PieceId],
) -> Vec<RestoredPiecePlacement> {
    let min_sep = spec.coin_diameter_cm.to_f64() + 0.04;
    let max_center_r = spec.outer_circle_radius_cm.to_f64() - spec.coin_radius_cm.to_f64();
    let mut placed = Vec::new();

    // Prioritize Queen first when included in batch restoration
    let mut ordered = piece_ids_to_restore.to_vec();
    ordered.sort_by_key(|id| if id.0 == PieceId::QUEEN.0 { 0 } else { 1 });

    for pid in ordered {
        let idx = pid.0 as usize;
        if idx >= board.pieces.len() || board.pieces[idx].on_board {
            continue;
        }
        if let Some(pos) = find_clear_center_spot(board, min_sep, max_center_r) {
            board.pieces[idx].on_board = true;
            board.pieces[idx].pos = pos;
            board.pieces[idx].pocketed_by = None;
            let (x, y) = pos.to_f64_pair();
            placed.push(RestoredPiecePlacement {
                piece_id: pid,
                color: board.pieces[idx].color,
                placed_pos_cm: (x, y),
                radial_offset_from_center_cm: x.hypot(y),
            });
        }
    }

    placed
}

fn find_clear_center_spot(board: &BoardState, min_sep: f64, max_r: f64) -> Option<Vec2Fx> {
    // Golden-angle Vogel spiral outward from `(0, 0)`
    let golden_angle = 2.399963229728653_f64;
    for k in 0..360 {
        let r = if k == 0 {
            0.0
        } else {
            (k as f64 / 360.0).sqrt() * max_r
        };
        let th = (k as f64) * golden_angle;
        let cx = r * th.cos();
        let cy = r * th.sin();
        let cand = Vec2Fx::from_f64(cx, cy);
        let clear = board.pieces.iter().all(|p| {
            !p.on_board || {
                let (px, py) = p.pos.to_f64_pair();
                (px - cx).hypot(py - cy) >= min_sep
            }
        });
        if clear {
            return Some(cand);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_restoration_places_queen_at_center_and_avoids_overlaps() {
        let spec = BoardSpec::icf_standard();
        let mut board = BoardState::empty_off_board();
        let placed = restore_multiple_pieces_to_center(
            &mut board,
            &spec,
            &[PieceId(0), PieceId(18), PieceId(9)],
        );
        assert_eq!(placed.len(), 3);
        // Queen should be placed first at radial offset ~ 0
        assert_eq!(placed[0].piece_id, PieceId::QUEEN);
        assert!(placed[0].radial_offset_from_center_cm < 0.05);
        assert!(board.validate(&spec).is_ok());
    }
}
