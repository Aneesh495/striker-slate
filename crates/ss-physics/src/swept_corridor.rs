use serde::{Deserialize, Serialize};
use ss_math::{capsule_overlaps_disk, point_to_segment_distance};
use ss_rules::{BoardSpec, BoardState, PieceId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorridorQueryResult {
    pub origin_cm: (f64, f64),
    pub target_cm: (f64, f64),
    pub swept_radius_cm: f64,
    pub path_clear: bool,
    pub first_blocker: Option<PieceId>,
    pub blockers: Vec<PieceId>,
    pub min_lateral_margin_cm: f64,
}

/// Performs continuous capsule-vs-disk corridor clearance tests against all active pieces
/// on `board`, returning the nearest blocker along segment `[origin_cm, target_cm]`.
pub fn trace_swept_corridor(
    board: &BoardState,
    spec: &BoardSpec,
    origin_cm: (f64, f64),
    target_cm: (f64, f64),
    swept_radius_cm: f64,
    ignore_pieces: &[PieceId],
) -> CorridorQueryResult {
    let r_coin = spec.coin_radius_cm.to_f64();
    let mut min_margin = f64::INFINITY;
    let mut first_t = f64::INFINITY;
    let mut first_blocker = None;
    let mut blockers = Vec::new();

    for p in &board.pieces {
        if !p.on_board || ignore_pieces.contains(&p.id) {
            continue;
        }
        let pos = p.pos.to_f64_pair();
        let (dist, _, t) = point_to_segment_distance(pos, origin_cm, target_cm);
        if t <= 1e-3 || t >= 0.999 {
            continue;
        }
        let margin = dist - (swept_radius_cm + r_coin);
        min_margin = min_margin.min(margin);
        if capsule_overlaps_disk(origin_cm, target_cm, swept_radius_cm, pos, r_coin) {
            blockers.push(p.id);
            if t < first_t {
                first_t = t;
                first_blocker = Some(p.id);
            }
        }
    }

    CorridorQueryResult {
        origin_cm,
        target_cm,
        swept_radius_cm,
        path_clear: blockers.is_empty(),
        first_blocker,
        blockers,
        min_lateral_margin_cm: if min_margin.is_finite() { min_margin } else { 50.0 },
    }
}

/// Predicts ghost-ball striker impact position `p_ghost` to pocket coin at `coin_cm`
/// toward `pocket_cm`, validating whether both the striker-to-ghost and coin-to-pocket
/// corridors are unobstructed.
pub fn analyze_direct_pocket_corridor(
    board: &BoardState,
    spec: &BoardSpec,
    striker_cm: (f64, f64),
    coin_id: PieceId,
    pocket_cm: (f64, f64),
) -> Option<( (f64, f64), f64, bool )> {
    let coin = board.pieces.get(coin_id.0 as usize)?;
    if !coin.on_board {
        return None;
    }
    let cp = coin.pos.to_f64_pair();
    let dx = pocket_cm.0 - cp.0;
    let dy = pocket_cm.1 - cp.1;
    let dist_cp = dx.hypot(dy);
    if dist_cp < 1e-6 {
        return None;
    }
    let ux = dx / dist_cp;
    let uy = dy / dist_cp;
    let sum_r = spec.striker_radius_cm.to_f64() + spec.coin_radius_cm.to_f64();
    let ghost = (cp.0 - ux * sum_r, cp.1 - uy * sum_r);

    // Striker must strike behind coin relative to pocket normal
    let s_to_g_x = ghost.0 - striker_cm.0;
    let s_to_g_y = ghost.1 - striker_cm.1;
    let dist_sg = s_to_g_x.hypot(s_to_g_y);
    if dist_sg < 1e-6 {
        return None;
    }
    let cos_cut = (s_to_g_x * ux + s_to_g_y * uy) / dist_sg;
    if cos_cut <= 0.08 {
        return None;
    }

    let c1 = trace_swept_corridor(
        board,
        spec,
        striker_cm,
        ghost,
        spec.striker_radius_cm.to_f64(),
        &[coin_id],
    );
    let c2 = trace_swept_corridor(
        board,
        spec,
        cp,
        pocket_cm,
        spec.coin_radius_cm.to_f64(),
        &[coin_id],
    );

    Some((ghost, cos_cut.acos().to_degrees(), c1.path_clear && c2.path_clear))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::PieceColor;

    #[test]
    fn swept_corridor_detects_obstructing_coin_along_pocket_line() {
        let spec = BoardSpec::icf_standard();
        let mut board = BoardState::empty_off_board();
        board.pieces[0].on_board = true;
        board.pieces[0].color = PieceColor::White;
        board.pieces[0].pos = Vec2Fx::from_f64(15.0, 15.0);

        // Place blocker halfway between coin (15,15) and top-right pocket (~32.5, 32.5)
        board.pieces[1].on_board = true;
        board.pieces[1].color = PieceColor::Black;
        board.pieces[1].pos = Vec2Fx::from_f64(24.0, 24.0);

        let res = analyze_direct_pocket_corridor(
            &board,
            &spec,
            (0.0, -25.26),
            PieceId(0),
            (32.55, 32.55),
        )
        .unwrap();
        assert!(!res.2);
    }
}
