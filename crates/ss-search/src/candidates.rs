use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Segment2, Vec2Fx};
use ss_physics::pocket_centers;
use ss_rules::{
    baseline_world_pos, legal_baseline_intervals, BoardState, MatchPhase, MatchState,
    PieceColor, PieceId, QueenState, ShotIntent, RULES_SCHEMA_VERSION,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CandidateFamily {
    Direct,
    Bank,
    Combo,
    ClusterClear,
    Defense,
}

impl CandidateFamily {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Bank => "bank",
            Self::Combo => "combo",
            Self::ClusterClear => "cluster-clear",
            Self::Defense => "defense",
        }
    }
}

/// Geometric proof of rail bounce path for bank candidates (checked by G05 verifier).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BankPathInfo {
    pub rail_index: u8,
    pub bounce_point_cm: (f64, f64),
    pub incident_angle_deg: f64,
}

/// A geometrically grounded candidate Carrom stroke.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotCandidate {
    pub family: CandidateFamily,
    pub target_piece: Option<PieceId>,
    pub target_pocket: Option<u8>,
    pub intent: ShotIntent,
    pub cut_angle_deg: f64,
    pub geometric_clearance: f64,
    pub bank_info: Option<BankPathInfo>,
    pub heuristic_prior: f64,
}

/// Checks if line segment `[a, b]` clears all on-board pieces except `ignored` within corridor `min_dist`.
fn segment_is_clear(
    board: &BoardState,
    a: Vec2Fx,
    b: Vec2Fx,
    min_dist: f64,
    ignored: &[PieceId],
) -> (bool, f64) {
    let seg = Segment2::new(a, b);
    let mut min_seen = 100.0_f64;
    for p in &board.pieces {
        if !p.on_board || ignored.contains(&p.id) {
            continue;
        }
        let d = seg.distance_to_point(p.pos).to_f64();
        min_seen = min_seen.min(d);
        if d < min_dist {
            return (false, d);
        }
    }
    (true, min_seen)
}

fn sample_baseline_points(state: &MatchState, max_samples: usize) -> Vec<f64> {
    let intervals = legal_baseline_intervals(&state.board, &state.spec, &state.profile, state.active_seat);
    let mut pts = Vec::new();
    for iv in &intervals {
        let lo = iv.start_cm.to_f64();
        let hi = iv.end_cm.to_f64();
        if (hi - lo).abs() < 0.05 {
            pts.push(0.5 * (lo + hi));
            continue;
        }
        let span = hi - lo;
        let n = ((span / 2.2).ceil() as usize).clamp(2, max_samples);
        for k in 0..n {
            let t = (k as f64) / ((n - 1) as f64);
            pts.push(lo + t * span);
        }
    }
    pts
}

fn is_legal_target_piece(state: &MatchState, pid: PieceId) -> bool {
    let team = state.active_team();
    let color = pid.color();
    if color == team.piece_color() {
        return true;
    }
    if color == PieceColor::Queen {
        let prior_own = state.board.count_pocketed(team.piece_color());
        let own_left = state.board.count_on_board(team.piece_color());
        let eligible = !state.profile.queen_requires_prior_own_coin || prior_own > 0;
        // Avoid leaving last coin uncovered if Queen is still on board
        return eligible && own_left >= 1;
    }
    false
}

/// Generates a rich, deduplicated set of tactical candidate shots across Direct, Bank,
/// Combo, ClusterClear, and Defense families.
pub fn generate_candidates(state: &MatchState, max_candidates: usize) -> Vec<ShotCandidate> {
    let spec = &state.spec;
    let board = &state.board;
    let seat = state.active_seat;
    let pockets = pocket_centers(spec);
    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();
    let coin_corridor = spec.coin_diameter_cm.to_f64() * 0.96;
    let striker_corridor = sum_r * 0.96;
    let baseline_pts = sample_baseline_points(state, 16);
    if baseline_pts.is_empty() {
        return Vec::new();
    }

    let mut candidates: Vec<ShotCandidate> = Vec::new();
    let team = state.active_team();
    let pending_cover = matches!(
        state.queen,
        QueenState::PendingCover { holder_team, .. } if holder_team == team
    );

    // Special break candidates when pack is still clustered at center
    if matches!(state.phase, MatchPhase::Break { .. }) {
        for &sx in &[-10.0, -4.0, 0.0, 4.0, 10.0] {
            let s_clamped = ss_rules::nearest_legal_baseline_param(
                board,
                spec,
                &state.profile,
                seat,
                Fixed::from_f64(sx),
            );
            if let Some(s_fx) = s_clamped {
                let s_pos = baseline_world_pos(spec, seat, s_fx).to_f64_pair();
                for &tx in &[-2.2, -0.8, 0.0, 0.8, 2.2] {
                    let dx = tx - s_pos.0;
                    let dy = 0.0 - s_pos.1;
                    let angle = dy.atan2(dx);
                    for &spd in &[250.0, 310.0, 360.0] {
                        candidates.push(ShotCandidate {
                            family: CandidateFamily::ClusterClear,
                            target_piece: Some(PieceId(0)),
                            target_pocket: None,
                            intent: ShotIntent {
                                schema_version: RULES_SCHEMA_VERSION,
                                seat,
                                baseline_s_cm: s_fx,
                                aim_angle_rad: Fixed::from_f64(angle),
                                power_speed_cm_s: Fixed::from_f64(spd),
                                claim_queen: false,
                            },
                            cut_angle_deg: 0.0,
                            geometric_clearance: 5.0,
                            bank_info: None,
                            heuristic_prior: 0.85,
                        });
                    }
                }
            }
        }
        candidates.truncate(max_candidates);
        return candidates;
    }

    // 1. Direct cut candidates
    for piece in &board.pieces {
        if !piece.on_board || !is_legal_target_piece(state, piece.id) {
            continue;
        }
        if pending_cover && piece.color == PieceColor::Queen {
            continue;
        }
        let c_pos = piece.pos;
        let (cx, cy) = c_pos.to_f64_pair();

        for (p_idx, &p_center) in pockets.iter().enumerate() {
            let (px, py) = p_center.to_f64_pair();
            let to_pocket_x = px - cx;
            let to_pocket_y = py - cy;
            let d_cp = to_pocket_x.hypot(to_pocket_y);
            if d_cp < 1e-3 {
                continue;
            }
            let ux = to_pocket_x / d_cp;
            let uy = to_pocket_y / d_cp;
            let (cp_clear, cp_margin) =
                segment_is_clear(board, c_pos, p_center, coin_corridor, &[piece.id]);
            if !cp_clear {
                continue;
            }

            // Ghost striker center behind coin along pocket ray
            let gx = cx - ux * sum_r;
            let gy = cy - uy * sum_r;
            if gx.abs() > spec.half_board_cm.to_f64() - spec.striker_radius_cm.to_f64()
                || gy.abs() > spec.half_board_cm.to_f64() - spec.striker_radius_cm.to_f64()
            {
                continue;
            }
            let ghost_pos = Vec2Fx::from_f64(gx, gy);

            for &s_cm in &baseline_pts {
                let s_fx = Fixed::from_f64(s_cm);
                let s_pos = baseline_world_pos(spec, seat, s_fx);
                let (sx, sy) = s_pos.to_f64_pair();
                let to_gx = gx - sx;
                let to_gy = gy - sy;
                let d_sg = to_gx.hypot(to_gy);
                if d_sg < 1.0 {
                    continue;
                }
                let vx = to_gx / d_sg;
                let vy = to_gy / d_sg;
                let cos_cut = (vx * ux + vy * uy).clamp(-1.0, 1.0);
                if cos_cut < 0.18 {
                    // Cut angle > ~80 deg is physically impractical directly
                    continue;
                }
                let (sg_clear, sg_margin) =
                    segment_is_clear(board, s_pos, ghost_pos, striker_corridor, &[piece.id]);
                if !sg_clear {
                    continue;
                }
                let cut_deg = cos_cut.acos().to_degrees();
                let req_speed = (95.0 + 2.4 * d_sg + 2.8 * d_cp) / cos_cut.max(0.35);
                let clamped_speed = req_speed.clamp(
                    state.profile.min_striker_speed_cm_s.to_f64(),
                    state.profile.max_striker_speed_cm_s.to_f64() * 0.92,
                );
                let queen_bonus = if piece.color == PieceColor::Queen { 0.45 } else { 0.0 };
                let prior = (1.35 * cos_cut) - 0.012 * (d_sg + d_cp) + queen_bonus
                    + 0.04 * cp_margin.min(sg_margin).min(4.0);

                candidates.push(ShotCandidate {
                    family: CandidateFamily::Direct,
                    target_piece: Some(piece.id),
                    target_pocket: Some(p_idx as u8),
                    intent: ShotIntent {
                        schema_version: RULES_SCHEMA_VERSION,
                        seat,
                        baseline_s_cm: s_fx,
                        aim_angle_rad: Fixed::from_f64(vy.atan2(vx)),
                        power_speed_cm_s: Fixed::from_f64(clamped_speed),
                        claim_queen: false,
                    },
                    cut_angle_deg: cut_deg,
                    geometric_clearance: cp_margin.min(sg_margin),
                    bank_info: None,
                    heuristic_prior: prior,
                });
            }
        }
    }

    // 2. Single-rail Bank candidates (reflecting ghost ball across each straight rail)
    let wall_lim = (spec.half_board_cm - spec.striker_radius_cm).to_f64();
    let rail_mirrors: [(u8, Option<f64>, Option<f64>); 4] = [
        (0, Some(wall_lim), None),   // East x = +wall_lim
        (1, Some(-wall_lim), None),  // West x = -wall_lim
        (2, None, Some(wall_lim)),   // North y = +wall_lim
        (3, None, Some(-wall_lim)),  // South y = -wall_lim
    ];
    for piece in &board.pieces {
        if !piece.on_board || !is_legal_target_piece(state, piece.id) {
            continue;
        }
        let (cx, cy) = piece.pos.to_f64_pair();
        for (p_idx, &p_center) in pockets.iter().enumerate() {
            let (px, py) = p_center.to_f64_pair();
            let d_cp = (px - cx).hypot(py - cy);
            if d_cp < 1e-3 {
                continue;
            }
            let ux = (px - cx) / d_cp;
            let uy = (py - cy) / d_cp;
            let (cp_clear, cp_margin) =
                segment_is_clear(board, piece.pos, p_center, coin_corridor, &[piece.id]);
            if !cp_clear {
                continue;
            }
            let gx = cx - ux * sum_r;
            let gy = cy - uy * sum_r;
            if gx.abs() > wall_lim || gy.abs() > wall_lim {
                continue;
            }
            let ghost_pos = Vec2Fx::from_f64(gx, gy);

            for &(rail_idx, mx, my) in &rail_mirrors {
                let (mgx, mgy) = (
                    mx.map_or(gx, |w| 2.0 * w - gx),
                    my.map_or(gy, |w| 2.0 * w - gy),
                );
                for &s_cm in baseline_pts.iter().step_by(2) {
                    let s_fx = Fixed::from_f64(s_cm);
                    let s_pos = baseline_world_pos(spec, seat, s_fx);
                    let (sx, sy) = s_pos.to_f64_pair();
                    let dx = mgx - sx;
                    let dy = mgy - sy;
                    let d_tot = dx.hypot(dy);
                    if d_tot < 2.0 {
                        continue;
                    }
                    // Compute exact rail bounce point
                    let t_wall = if let Some(w) = mx {
                        if (mgx - sx).abs() < 1e-6 { continue; }
                        (w - sx) / (mgx - sx)
                    } else if let Some(w) = my {
                        if (mgy - sy).abs() < 1e-6 { continue; }
                        (w - sy) / (mgy - sy)
                    } else {
                        continue;
                    };
                    if !(0.05..=0.95).contains(&t_wall) {
                        continue;
                    }
                    let bx = sx + t_wall * dx;
                    let by = sy + t_wall * dy;
                    if bx.abs() > spec.pocket_center_offset_cm.to_f64() - 0.5
                        && by.abs() > spec.pocket_center_offset_cm.to_f64() - 0.5
                    {
                        continue;
                    }
                    let bounce_pt = Vec2Fx::from_f64(bx, by);
                    let (leg1_ok, m1) =
                        segment_is_clear(board, s_pos, bounce_pt, striker_corridor, &[piece.id]);
                    let (leg2_ok, m2) =
                        segment_is_clear(board, bounce_pt, ghost_pos, striker_corridor, &[piece.id]);
                    if !leg1_ok || !leg2_ok {
                        continue;
                    }
                    let vx2 = gx - bx;
                    let vy2 = gy - by;
                    let d2 = vx2.hypot(vy2).max(1e-6);
                    let cos_cut = ((vx2 / d2) * ux + (vy2 / d2) * uy).clamp(-1.0, 1.0);
                    if cos_cut < 0.35 {
                        continue;
                    }
                    let speed = (130.0 + 2.6 * d_tot + 2.5 * d_cp).clamp(
                        state.profile.min_striker_speed_cm_s.to_f64(),
                        state.profile.max_striker_speed_cm_s.to_f64() * 0.95,
                    );
                    let inc_deg = if mx.is_some() {
                        (dy.atan2(dx.abs())).to_degrees().abs()
                    } else {
                        (dx.atan2(dy.abs())).to_degrees().abs()
                    };
                    candidates.push(ShotCandidate {
                        family: CandidateFamily::Bank,
                        target_piece: Some(piece.id),
                        target_pocket: Some(p_idx as u8),
                        intent: ShotIntent {
                            schema_version: RULES_SCHEMA_VERSION,
                            seat,
                            baseline_s_cm: s_fx,
                            aim_angle_rad: Fixed::from_f64(dy.atan2(dx)),
                            power_speed_cm_s: Fixed::from_f64(speed),
                            claim_queen: false,
                        },
                        cut_angle_deg: cos_cut.acos().to_degrees(),
                        geometric_clearance: cp_margin.min(m1).min(m2),
                        bank_info: Some(BankPathInfo {
                            rail_index: rail_idx,
                            bounce_point_cm: (bx, by),
                            incident_angle_deg: inc_deg,
                        }),
                        heuristic_prior: 0.72 * cos_cut - 0.008 * d_tot,
                    });
                }
            }
        }
    }

    // 3. Two-ball Combo candidates (own coin A -> own/queen coin B -> pocket)
    let coin_sum_r = spec.coin_diameter_cm.to_f64();
    for piece_b in &board.pieces {
        if !piece_b.on_board || !is_legal_target_piece(state, piece_b.id) {
            continue;
        }
        let (bx, by) = piece_b.pos.to_f64_pair();
        for (p_idx, &p_center) in pockets.iter().enumerate() {
            let (px, py) = p_center.to_f64_pair();
            let d_bp = (px - bx).hypot(py - by);
            if d_bp > 24.0 || d_bp < 1e-3 {
                continue;
            }
            let ubx = (px - bx) / d_bp;
            let uby = (py - by) / d_bp;
            let (bp_ok, _) =
                segment_is_clear(board, piece_b.pos, p_center, coin_corridor, &[piece_b.id]);
            if !bp_ok {
                continue;
            }
            let ghost_b = Vec2Fx::from_f64(bx - ubx * coin_sum_r, by - uby * coin_sum_r);

            for piece_a in &board.pieces {
                if !piece_a.on_board || piece_a.id == piece_b.id {
                    continue;
                }
                if piece_a.color != team.piece_color() && piece_a.color != PieceColor::Queen {
                    continue;
                }
                let (ax, ay) = piece_a.pos.to_f64_pair();
                let abx = ghost_b.x.to_f64() - ax;
                let aby = ghost_b.y.to_f64() - ay;
                let d_ab = abx.hypot(aby);
                if !(0.5..=20.0).contains(&d_ab) {
                    continue;
                }
                let uax = abx / d_ab;
                let uay = aby / d_ab;
                if uax * ubx + uay * uby < 0.45 {
                    continue;
                }
                let ghost_a = Vec2Fx::from_f64(ax - uax * sum_r, ay - uay * sum_r);
                for &s_cm in baseline_pts.iter().step_by(3) {
                    let s_fx = Fixed::from_f64(s_cm);
                    let s_pos = baseline_world_pos(spec, seat, s_fx);
                    let (sx, sy) = s_pos.to_f64_pair();
                    let sgx = ghost_a.x.to_f64() - sx;
                    let sgy = ghost_a.y.to_f64() - sy;
                    let d_sa = sgx.hypot(sgy);
                    if d_sa < 1.0 {
                        continue;
                    }
                    let vsx = sgx / d_sa;
                    let vsy = sgy / d_sa;
                    if vsx * uax + vsy * uay < 0.45 {
                        continue;
                    }
                    let (sa_ok, margin) = segment_is_clear(
                        board,
                        s_pos,
                        ghost_a,
                        striker_corridor,
                        &[piece_a.id, piece_b.id],
                    );
                    if !sa_ok {
                        continue;
                    }
                    let spd = (175.0 + 2.5 * d_sa + 3.0 * d_ab).clamp(
                        state.profile.min_striker_speed_cm_s.to_f64(),
                        state.profile.max_striker_speed_cm_s.to_f64() * 0.94,
                    );
                    candidates.push(ShotCandidate {
                        family: CandidateFamily::Combo,
                        target_piece: Some(piece_b.id),
                        target_pocket: Some(p_idx as u8),
                        intent: ShotIntent {
                            schema_version: RULES_SCHEMA_VERSION,
                            seat,
                            baseline_s_cm: s_fx,
                            aim_angle_rad: Fixed::from_f64(vsy.atan2(vsx)),
                            power_speed_cm_s: Fixed::from_f64(spd),
                            claim_queen: false,
                        },
                        cut_angle_deg: 25.0,
                        geometric_clearance: margin,
                        bank_info: None,
                        heuristic_prior: 0.55 - 0.01 * d_ab,
                    });
                }
            }
        }
    }

    // 4. ClusterClear candidates (aim into densest own-coin neighborhood)
    for piece in &board.pieces {
        if !piece.on_board || piece.color != team.piece_color() {
            continue;
        }
        let neighbors = board
            .pieces
            .iter()
            .filter(|q| q.on_board && q.id != piece.id && q.pos.dist(piece.pos).to_f64() < 7.5)
            .count();
        if neighbors >= 2 {
            let s_fx = Fixed::from_f64(baseline_pts[baseline_pts.len() / 2]);
            let s_pos = baseline_world_pos(spec, seat, s_fx).to_f64_pair();
            let (px, py) = piece.pos.to_f64_pair();
            let angle = (py - s_pos.1).atan2(px - s_pos.0);
            candidates.push(ShotCandidate {
                family: CandidateFamily::ClusterClear,
                target_piece: Some(piece.id),
                target_pocket: None,
                intent: ShotIntent {
                    schema_version: RULES_SCHEMA_VERSION,
                    seat,
                    baseline_s_cm: s_fx,
                    aim_angle_rad: Fixed::from_f64(angle),
                    power_speed_cm_s: Fixed::from_f64(280.0),
                    claim_queen: false,
                },
                cut_angle_deg: 0.0,
                geometric_clearance: 1.0,
                bank_info: None,
                heuristic_prior: 0.25 + 0.06 * (neighbors as f64),
            });
        }
    }

    // 5. Defense / safety fallback candidates (always available so bot never stalls)
    let opp_color = team.opponent().piece_color();
    let mut opp_near_pocket: Option<(PieceId, Vec2Fx, f64)> = None;
    for p in &board.pieces {
        if !p.on_board || p.color != opp_color {
            continue;
        }
        let min_p = pockets
            .iter()
            .map(|&pk| p.pos.dist(pk).to_f64())
            .fold(f64::INFINITY, f64::min);
        if opp_near_pocket.map_or(true, |(_, _, d)| min_p < d) {
            opp_near_pocket = Some((p.id, p.pos, min_p));
        }
    }
    if let Some((pid, o_pos, _)) = opp_near_pocket {
        let s_fx = Fixed::from_f64(baseline_pts[baseline_pts.len() / 2]);
        let s_pos = baseline_world_pos(spec, seat, s_fx).to_f64_pair();
        let (ox, oy) = o_pos.to_f64_pair();
        let angle = (oy - s_pos.1).atan2(ox - s_pos.0);
        candidates.push(ShotCandidate {
            family: CandidateFamily::Defense,
            target_piece: Some(pid),
            target_pocket: None,
            intent: ShotIntent {
                schema_version: RULES_SCHEMA_VERSION,
                seat,
                baseline_s_cm: s_fx,
                aim_angle_rad: Fixed::from_f64(angle),
                power_speed_cm_s: Fixed::from_f64(130.0),
                claim_queen: false,
            },
            cut_angle_deg: 15.0,
            geometric_clearance: 1.0,
            bank_info: None,
            heuristic_prior: 0.10,
        });
    }
    // Gentle inward defensive tap
    let mid_s = Fixed::from_f64(baseline_pts[baseline_pts.len() / 2]);
    candidates.push(ShotCandidate {
        family: CandidateFamily::Defense,
        target_piece: None,
        target_pocket: None,
        intent: ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat,
            baseline_s_cm: mid_s,
            aim_angle_rad: seat.inward_angle_rad(),
            power_speed_cm_s: Fixed::from_f64(90.0),
            claim_queen: false,
        },
        cut_angle_deg: 0.0,
        geometric_clearance: 5.0,
        bank_info: None,
        heuristic_prior: -0.10,
    });

    candidates.sort_by(|a, b| b.heuristic_prior.total_cmp(&a.heuristic_prior));
    candidates.truncate(max_candidates);
    candidates
}
