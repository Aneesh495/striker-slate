use serde::{Deserialize, Serialize};
use ss_physics::pocket_centers;
use ss_rules::{BoardSpec, BoardState, PieceId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketEntryQuality {
    pub piece_id: PieceId,
    pub pocket_index: u8,
    pub distance_to_pocket_cm: f64,
    pub effective_funnel_width_cm: f64,
    pub angular_tolerance_deg: f64,
}

/// Computes the effective geometric capture funnel width and angular tolerance `[deg]`
/// for pocketing `piece_id` into its best corner pocket, penalizing grazing jaw obliquity
/// relative to the 45-degree corner diagonal.
pub fn score_pocket_funnel_accessibility(
    board: &BoardState,
    spec: &BoardSpec,
    piece_id: PieceId,
) -> Option<PocketEntryQuality> {
    let piece = board.pieces.get(piece_id.0 as usize)?;
    if !piece.on_board {
        return None;
    }
    let (px, py) = piece.pos.to_f64_pair();
    let p_rad = spec.pocket_radius_cm.to_f64();
    let coin_r = spec.coin_radius_cm.to_f64();

    let mut best: Option<PocketEntryQuality> = None;
    for (p_idx, center) in pocket_centers(spec).into_iter().enumerate() {
        let (cx, cy) = center.to_f64_pair();
        let dx = cx - px;
        let dy = cy - py;
        let dist = dx.hypot(dy).max(0.5);

        // Corner diagonal vector points toward (sign(cx), sign(cy)) at 45 deg
        let ux = dx / dist;
        let uy = dy / dist;
        let diag_x = cx.signum() * std::f64::consts::FRAC_1_SQRT_2;
        let diag_y = cy.signum() * std::f64::consts::FRAC_1_SQRT_2;
        let alignment = (ux * diag_x + uy * diag_y).clamp(0.15, 1.0);

        // Effective mouth clearance narrows smoothly for steep shallow rail-hugging entries
        let raw_mouth = (2.0 * p_rad - 1.15 * coin_r).max(0.6);
        let eff_width = raw_mouth * (0.45 + 0.55 * alignment);
        let tol_deg = (eff_width / (2.0 * dist)).atan().to_degrees();

        let cand = PocketEntryQuality {
            piece_id,
            pocket_index: p_idx as u8,
            distance_to_pocket_cm: dist,
            effective_funnel_width_cm: eff_width,
            angular_tolerance_deg: tol_deg,
        };
        if best
            .as_ref()
            .map_or(true, |b| cand.angular_tolerance_deg > b.angular_tolerance_deg)
        {
            best = Some(cand);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::PieceColor;

    #[test]
    fn diagonal_hanger_has_wider_angular_tolerance_than_far_rail_coin() {
        let spec = BoardSpec::icf_standard();
        let mut board = BoardState::empty_off_board();
        board.pieces[0].on_board = true;
        board.pieces[0].color = PieceColor::White;
        board.pieces[0].pos = Vec2Fx::from_f64(25.0, 25.0);

        board.pieces[1].on_board = true;
        board.pieces[1].color = PieceColor::White;
        board.pieces[1].pos = Vec2Fx::from_f64(-22.0, -5.0);

        let q0 = score_pocket_funnel_accessibility(&board, &spec, PieceId(0)).unwrap();
        let q1 = score_pocket_funnel_accessibility(&board, &spec, PieceId(1)).unwrap();
        assert!(q0.angular_tolerance_deg > q1.angular_tolerance_deg);
    }
}
