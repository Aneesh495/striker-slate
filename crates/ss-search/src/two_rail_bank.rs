use ss_math::{Fixed, Segment2, Vec2Fx};
use ss_physics::pocket_centers;
use ss_rules::{
    baseline_world_pos, legal_baseline_intervals, BoardState, MatchState, PieceId,
    RULES_SCHEMA_VERSION,
};

use crate::candidates::{BankPathInfo, CandidateFamily, ShotCandidate};

fn corridor_clear(
    board: &BoardState,
    a: Vec2Fx,
    b: Vec2Fx,
    min_dist: f64,
    ignored: &[PieceId],
) -> (bool, f64) {
    let seg = Segment2::new(a, b);
    let mut min_d = 100.0_f64;
    for p in &board.pieces {
        if !p.on_board || ignored.contains(&p.id) {
            continue;
        }
        let d = seg.distance_to_point(p.pos).to_f64();
        min_d = min_d.min(d);
        if d < min_dist {
            return (false, d);
        }
    }
    (true, min_d)
}

/// Generates 2-rail corner-and-side rebound candidates for blocked coins by unfolding
/// the ghost ball image across two orthogonal or parallel rail planes.
pub fn generate_two_rail_bank_candidates(
    state: &MatchState,
    max_results: usize,
) -> Vec<ShotCandidate> {
    let spec = &state.spec;
    let board = &state.board;
    let seat = state.active_seat;
    let team = state.active_team();
    let pockets = pocket_centers(spec);
    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();
    let wall_lim = (spec.half_board_cm - spec.striker_radius_cm).to_f64();
    let corner_cut = spec.pocket_center_offset_cm.to_f64() - 0.8;
    let coin_corr = spec.coin_diameter_cm.to_f64() * 0.96;
    let striker_corr = sum_r * 0.96;

    let intervals = legal_baseline_intervals(board, spec, &state.profile, seat);
    let mut s_pts = Vec::new();
    for iv in &intervals {
        let lo = iv.start_cm.to_f64();
        let hi = iv.end_cm.to_f64();
        s_pts.push(0.5 * (lo + hi));
        if hi - lo > 4.0 {
            s_pts.push(lo + 0.25 * (hi - lo));
            s_pts.push(lo + 0.75 * (hi - lo));
        }
    }
    if s_pts.is_empty() {
        return Vec::new();
    }

    // Orthogonal 2-rail pairs: (x_wall, y_wall)
    let wall_pairs: [(u8, f64, f64); 4] = [
        (0, wall_lim, wall_lim),
        (1, -wall_lim, wall_lim),
        (2, -wall_lim, -wall_lim),
        (3, wall_lim, -wall_lim),
    ];

    let mut out = Vec::new();
    for piece in &board.pieces {
        if !piece.on_board || piece.color != team.piece_color() {
            continue;
        }
        let (cx, cy) = piece.pos.to_f64_pair();
        for (p_idx, &pk) in pockets.iter().enumerate() {
            let (px, py) = pk.to_f64_pair();
            let d_cp = (px - cx).hypot(py - cy);
            if d_cp < 1.0 {
                continue;
            }
            let ux = (px - cx) / d_cp;
            let uy = (py - cy) / d_cp;
            let (cp_ok, m_cp) = corridor_clear(board, piece.pos, pk, coin_corr, &[piece.id]);
            if !cp_ok {
                continue;
            }
            let gx = cx - ux * sum_r;
            let gy = cy - uy * sum_r;
            if gx.abs() > wall_lim || gy.abs() > wall_lim {
                continue;
            }
            let ghost = Vec2Fx::from_f64(gx, gy);

            for &(rail_idx, wx, wy) in &wall_pairs {
                // Double mirror across x=wx then y=wy
                let mx = 2.0 * wx - gx;
                let my = 2.0 * wy - gy;

                for &s_cm in &s_pts {
                    let s_fx = Fixed::from_f64(s_cm);
                    let s_pos = baseline_world_pos(spec, seat, s_fx);
                    let (sx, sy) = s_pos.to_f64_pair();
                    let dx = mx - sx;
                    let dy = my - sy;
                    let total_d = dx.hypot(dy);
                    if total_d < 10.0 || dx.abs() < 1e-4 || dy.abs() < 1e-4 {
                        continue;
                    }
                    let tx = (wx - sx) / dx;
                    let ty = (wy - sy) / dy;
                    if !(0.05..=0.92).contains(&tx) || !(0.05..=0.92).contains(&ty) || (tx - ty).abs() < 0.05 {
                        continue;
                    }
                    let (t1, t2, first_x) = if tx < ty { (tx, ty, true) } else { (ty, tx, false) };
                    let b1 = if first_x {
                        (wx, sy + t1 * dy)
                    } else {
                        (sx + t1 * dx, wy)
                    };
                    let b2 = if first_x {
                        (2.0 * wx - (sx + t2 * dx), wy)
                    } else {
                        (wx, 2.0 * wy - (sy + t2 * dy))
                    };

                    if b1.0.abs() > corner_cut && b1.1.abs() > corner_cut {
                        continue;
                    }
                    if b2.0.abs() > corner_cut && b2.1.abs() > corner_cut {
                        continue;
                    }

                    let p_b1 = Vec2Fx::from_f64(b1.0, b1.1);
                    let p_b2 = Vec2Fx::from_f64(b2.0, b2.1);
                    let (ok1, m1) = corridor_clear(board, s_pos, p_b1, striker_corr, &[piece.id]);
                    let (ok2, m2) = corridor_clear(board, p_b1, p_b2, striker_corr, &[piece.id]);
                    let (ok3, m3) = corridor_clear(board, p_b2, ghost, striker_corr, &[piece.id]);
                    if !ok1 || !ok2 || !ok3 {
                        continue;
                    }

                    let vx_f = gx - b2.0;
                    let vy_f = gy - b2.1;
                    let df = vx_f.hypot(vy_f).max(1e-6);
                    let cos_cut = ((vx_f / df) * ux + (vy_f / df) * uy).clamp(-1.0, 1.0);
                    if cos_cut < 0.45 {
                        continue;
                    }

                    let spd = (210.0 + 2.4 * total_d + 2.2 * d_cp).clamp(
                        state.profile.min_striker_speed_cm_s.to_f64(),
                        state.profile.max_striker_speed_cm_s.to_f64() * 0.96,
                    );
                    out.push(ShotCandidate {
                        family: CandidateFamily::Bank,
                        target_piece: Some(piece.id),
                        target_pocket: Some(p_idx as u8),
                        intent: ss_rules::ShotIntent {
                            schema_version: RULES_SCHEMA_VERSION,
                            seat,
                            baseline_s_cm: s_fx,
                            aim_angle_rad: Fixed::from_f64(dy.atan2(dx)),
                            power_speed_cm_s: Fixed::from_f64(spd),
                            claim_queen: false,
                        },
                        cut_angle_deg: cos_cut.acos().to_degrees(),
                        geometric_clearance: m_cp.min(m1).min(m2).min(m3),
                        bank_info: Some(BankPathInfo {
                            rail_index: rail_idx,
                            bounce_point_cm: b1,
                            incident_angle_deg: (dy.atan2(dx).abs()).to_degrees(),
                        }),
                        heuristic_prior: 0.48 * cos_cut - 0.005 * total_d,
                    });
                }
            }
        }
    }

    out.sort_by(|a, b| b.heuristic_prior.total_cmp(&a.heuristic_prior));
    out.truncate(max_results);
    out
}
