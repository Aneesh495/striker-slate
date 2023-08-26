use serde::{Deserialize, Serialize};

use crate::board::{BoardState, PieceColor, PieceId};
use crate::spec::BoardSpec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RackSymmetryAudit {
    pub piece_count_valid: bool,
    pub queen_centered: bool,
    pub min_pairwise_gap_cm: f64,
    pub max_center_of_mass_offset_cm: f64,
    pub valid: bool,
}

/// Validates geometric symmetry, center-pin Queen placement, and overlap clearance
/// of the 19-coin hexagonal Carrom rack against ICF `BoardSpec`.
pub fn audit_rack_symmetry(board: &BoardState, spec: &BoardSpec) -> RackSymmetryAudit {
    let w = board.count_on_board(PieceColor::White);
    let b = board.count_on_board(PieceColor::Black);
    let q = board.count_on_board(PieceColor::Queen);
    let piece_count_valid = w == 9 && b == 9 && q == 1;

    let q_piece = &board.pieces[PieceId::QUEEN.0 as usize];
    let q_dist = q_piece.pos.x.to_f64().hypot(q_piece.pos.y.to_f64());
    let queen_centered = q_piece.on_board && q_dist < 0.05;

    let coin_d = spec.coin_diameter_cm.to_f64();
    let mut min_gap = f64::INFINITY;
    let mut com_x = 0.0_f64;
    let mut com_y = 0.0_f64;
    let mut active_n = 0usize;

    for (i, pi) in board.pieces.iter().enumerate() {
        if !pi.on_board {
            continue;
        }
        let (xi, yi) = pi.pos.to_f64_pair();
        com_x += xi;
        com_y += yi;
        active_n += 1;
        for pj in &board.pieces[(i + 1)..] {
            if !pj.on_board {
                continue;
            }
            let (xj, yj) = pj.pos.to_f64_pair();
            let gap = (xi - xj).hypot(yi - yj) - coin_d;
            min_gap = min_gap.min(gap);
        }
    }

    let com_offset = if active_n > 0 {
        (com_x / active_n as f64).hypot(com_y / active_n as f64)
    } else {
        99.0
    };

    let valid = piece_count_valid && queen_centered && min_gap > -0.01 && com_offset < 0.15;

    RackSymmetryAudit {
        piece_count_valid,
        queen_centered,
        min_pairwise_gap_cm: min_gap,
        max_center_of_mass_offset_cm: com_offset,
        valid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{standard_icf_rack, Seat};

    #[test]
    fn standard_icf_rack_passes_full_symmetry_and_clearance_audit() {
        let spec = BoardSpec::icf_standard();
        let rack = standard_icf_rack(&spec, Seat::South);
        let audit = audit_rack_symmetry(&rack, &spec);
        assert!(audit.valid, "{:?}", audit);
        assert!(audit.queen_centered);
    }
}
