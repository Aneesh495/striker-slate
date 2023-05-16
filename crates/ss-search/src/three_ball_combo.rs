use ss_math::{Fixed, Segment2, Vec2Fx};
use ss_physics::pocket_centers;
use ss_rules::{
    baseline_world_pos, legal_baseline_intervals, BoardState, MatchState, PieceColor, PieceId,
    ShotIntent, RULES_SCHEMA_VERSION,
};

use crate::candidates::{CandidateFamily, ShotCandidate};

fn clear_segment(
    board: &BoardState,
    a: Vec2Fx,
    b: Vec2Fx,
    min_dist: f64,
    ignored: &[PieceId],
) -> bool {
    let seg = Segment2::new(a, b);
    for p in &board.pieces {
        if !p.on_board || ignored.contains(&p.id) {
            continue;
        }
        if seg.distance_to_point(p.pos).to_f64() < min_dist {
            return false;
        }
    }
    true
}

/// Generates 3-ball carom chains (`striker -> coin A -> coin B -> coin C -> pocket`)
/// for jammed center packs where direct and 2-ball shots are screened.
pub fn generate_three_ball_combo_candidates(
    state: &MatchState,
    max_results: usize,
) -> Vec<ShotCandidate> {
    let spec = &state.spec;
    let board = &state.board;
    let seat = state.active_seat;
    let team = state.active_team();
    let pockets = pocket_centers(spec);
    let coin_d = spec.coin_diameter_cm.to_f64();
    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();
    let coin_corr = coin_d * 0.94;
    let striker_corr = sum_r * 0.94;

    let intervals = legal_baseline_intervals(board, spec, &state.profile, seat);
    if intervals.is_empty() {
        return Vec::new();
    }
    let s_pts: Vec<f64> = intervals
        .iter()
        .map(|iv| 0.5 * (iv.start_cm.to_f64() + iv.end_cm.to_f64()))
        .collect();

    let mut out = Vec::new();
    let active_pieces: Vec<_> = board.pieces.iter().filter(|p| p.on_board).collect();

    for &pc in &active_pieces {
        if pc.color != team.piece_color() && pc.color != PieceColor::Queen {
            continue;
        }
        let (cx, cy) = pc.pos.to_f64_pair();
        for (p_idx, &pk) in pockets.iter().enumerate() {
            let (px, py) = pk.to_f64_pair();
            let d_cp = (px - cx).hypot(py - cy);
            if !(1.0..=18.0).contains(&d_cp) {
                continue;
            }
            if !clear_segment(board, pc.pos, pk, coin_corr, &[pc.id]) {
                continue;
            }
            let ucx = (px - cx) / d_cp;
            let ucy = (py - cy) / d_cp;
            let ghost_c = Vec2Fx::from_f64(cx - ucx * coin_d, cy - ucy * coin_d);

            for &pb in &active_pieces {
                if pb.id == pc.id {
                    continue;
                }
                let (bx, by) = pb.pos.to_f64_pair();
                let bcx = ghost_c.x.to_f64() - bx;
                let bcy = ghost_c.y.to_f64() - by;
                let d_bc = bcx.hypot(bcy);
                if !(0.5..=14.0).contains(&d_bc) {
                    continue;
                }
                let ubx = bcx / d_bc;
                let uby = bcy / d_bc;
                if ubx * ucx + uby * ucy < 0.55 {
                    continue;
                }
                if !clear_segment(board, pb.pos, ghost_c, coin_corr, &[pb.id, pc.id]) {
                    continue;
                }
                let ghost_b = Vec2Fx::from_f64(bx - ubx * coin_d, by - uby * coin_d);

                for &pa in &active_pieces {
                    if pa.id == pb.id || pa.id == pc.id {
                        continue;
                    }
                    if pa.color != team.piece_color() {
                        continue;
                    }
                    let (ax, ay) = pa.pos.to_f64_pair();
                    let abx = ghost_b.x.to_f64() - ax;
                    let aby = ghost_b.y.to_f64() - ay;
                    let d_ab = abx.hypot(aby);
                    if !(0.5..=14.0).contains(&d_ab) {
                        continue;
                    }
                    let uax = abx / d_ab;
                    let uay = aby / d_ab;
                    if uax * ubx + uay * uby < 0.55 {
                        continue;
                    }
                    let ghost_a = Vec2Fx::from_f64(ax - uax * sum_r, ay - uay * sum_r);

                    for &s_cm in &s_pts {
                        let s_fx = Fixed::from_f64(s_cm);
                        let s_pos = baseline_world_pos(spec, seat, s_fx);
                        let (sx, sy) = s_pos.to_f64_pair();
                        let sax = ghost_a.x.to_f64() - sx;
                        let say = ghost_a.y.to_f64() - sy;
                        let d_sa = sax.hypot(say);
                        if d_sa < 1.0 {
                            continue;
                        }
                        let vsx = sax / d_sa;
                        let vsy = say / d_sa;
                        if vsx * uax + vsy * uay < 0.55 {
                            continue;
                        }
                        if !clear_segment(
                            board,
                            s_pos,
                            ghost_a,
                            striker_corr,
                            &[pa.id, pb.id, pc.id],
                        ) {
                            continue;
                        }
                        let spd = (220.0 + 2.2 * (d_sa + d_ab + d_bc)).clamp(
                            state.profile.min_striker_speed_cm_s.to_f64(),
                            state.profile.max_striker_speed_cm_s.to_f64() * 0.96,
                        );
                        out.push(ShotCandidate {
                            family: CandidateFamily::Combo,
                            target_piece: Some(pc.id),
                            target_pocket: Some(p_idx as u8),
                            intent: ShotIntent {
                                schema_version: RULES_SCHEMA_VERSION,
                                seat,
                                baseline_s_cm: s_fx,
                                aim_angle_rad: Fixed::from_f64(vsy.atan2(vsx)),
                                power_speed_cm_s: Fixed::from_f64(spd),
                                claim_queen: false,
                            },
                            cut_angle_deg: 28.0,
                            geometric_clearance: 1.0,
                            bank_info: None,
                            heuristic_prior: 0.38 - 0.01 * (d_ab + d_bc),
                        });
                    }
                }
            }
        }
    }

    out.sort_by(|a, b| b.heuristic_prior.total_cmp(&a.heuristic_prior));
    out.truncate(max_results);
    out
}
