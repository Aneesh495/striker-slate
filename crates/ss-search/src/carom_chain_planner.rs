use ss_math::{Fixed, Segment2, Vec2Fx};
use ss_physics::pocket_centers;
use ss_rules::{
    baseline_world_pos, legal_baseline_intervals, BoardState, MatchState, PieceColor, PieceId,
    ShotIntent, RULES_SCHEMA_VERSION,
};

use crate::candidates::{CandidateFamily, ShotCandidate};

fn corridor_open(
    board: &BoardState,
    a: Vec2Fx,
    b: Vec2Fx,
    radius_sum_cm: f64,
    ignore: &[PieceId],
) -> bool {
    let seg = Segment2::new(a, b);
    for p in &board.pieces {
        if !p.on_board || ignore.contains(&p.id) {
            continue;
        }
        if seg.distance_to_point(p.pos).to_f64() < radius_sum_cm {
            return false;
        }
    }
    true
}

/// Plans two-coin kiss / push-carom combinations (`Striker -> Feeder Coin A -> Target Coin B -> Pocket`),
/// evaluating impact geometry, cut obliquity, and unobstructed corridors.
pub fn generate_two_coin_kiss_caroms(
    state: &MatchState,
    max_results: usize,
) -> Vec<ShotCandidate> {
    let spec = &state.spec;
    let board = &state.board;
    let seat = state.active_seat;
    let own_color = state.active_team().piece_color();
    let pockets = pocket_centers(spec);
    let coin_d = spec.coin_diameter_cm.to_f64();
    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();

    let intervals = legal_baseline_intervals(board, spec, &state.profile, seat);
    if intervals.is_empty() {
        return Vec::new();
    }
    let s_samples: Vec<f64> = intervals
        .iter()
        .map(|iv| 0.5 * (iv.start_cm.to_f64() + iv.end_cm.to_f64()))
        .collect();

    let on_board: Vec<_> = board.pieces.iter().filter(|p| p.on_board).collect();
    let mut out = Vec::new();

    for &target in &on_board {
        if target.color != own_color && target.color != PieceColor::Queen {
            continue;
        }
        for (p_idx, &pk) in pockets.iter().enumerate() {
            let dir_tp = (pk - target.pos).to_f64_pair();
            let d_tp = dir_tp.0.hypot(dir_tp.1);
            if d_tp < 1e-4 || d_tp > 68.0 {
                continue;
            }
            let u_tp = (dir_tp.0 / d_tp, dir_tp.1 / d_tp);
            let ghost_b = Vec2Fx::from_f64(
                target.pos.x.to_f64() - u_tp.0 * coin_d,
                target.pos.y.to_f64() - u_tp.1 * coin_d,
            );
            if !corridor_open(board, target.pos, pk, coin_d * 0.94, &[target.id]) {
                continue;
            }

            for &feeder in &on_board {
                if feeder.id == target.id {
                    continue;
                }
                let dir_fg = (ghost_b - feeder.pos).to_f64_pair();
                let d_fg = dir_fg.0.hypot(dir_fg.1);
                if d_fg < 0.1 || d_fg > 36.0 {
                    continue;
                }
                let u_fg = (dir_fg.0 / d_fg, dir_fg.1 / d_fg);
                let align_ab = u_fg.0 * u_tp.0 + u_fg.1 * u_tp.1;
                if align_ab < 0.45 {
                    continue;
                }
                if !corridor_open(board, feeder.pos, ghost_b, coin_d * 0.94, &[feeder.id, target.id]) {
                    continue;
                }

                let ghost_s = Vec2Fx::from_f64(
                    feeder.pos.x.to_f64() - u_fg.0 * sum_r,
                    feeder.pos.y.to_f64() - u_fg.1 * sum_r,
                );
                if ghost_s.x.to_f64().abs() > spec.half_board_cm.to_f64() - 2.2
                    || ghost_s.y.to_f64().abs() > spec.half_board_cm.to_f64() - 2.2
                {
                    continue;
                }

                for &s in &s_samples {
                    let s_pos = baseline_world_pos(spec, seat, Fixed::from_f64(s));
                    let dv = (ghost_s - s_pos).to_f64_pair();
                    let d_sg = dv.0.hypot(dv.1);
                    if d_sg < 2.5 {
                        continue;
                    }
                    let u_sg = (dv.0 / d_sg, dv.1 / d_sg);
                    let align_sf = u_sg.0 * u_fg.0 + u_sg.1 * u_fg.1;
                    if align_sf < 0.48 {
                        continue;
                    }
                    if !corridor_open(board, s_pos, ghost_s, sum_r * 0.93, &[feeder.id, target.id]) {
                        continue;
                    }
                    let cut_deg = (align_sf.min(align_ab)).clamp(-1.0, 1.0).acos().to_degrees();
                    let speed = (155.0 + d_sg * 2.2 + d_fg * 2.5 + d_tp * 1.4).clamp(130.0, 395.0);
                    let intent = ShotIntent {
                        schema_version: RULES_SCHEMA_VERSION,
                        seat,
                        baseline_s_cm: Fixed::from_f64(s),
                        aim_angle_rad: Fixed::wrap_angle(Fixed::from_f64(dv.1.atan2(dv.0))),
                        power_speed_cm_s: Fixed::from_f64(speed),
                        claim_queen: target.color == PieceColor::Queen,
                    };
                    if intent.validate(spec, &state.profile).is_err() {
                        continue;
                    }
                    let prior = align_sf * align_ab * 4.5 - (d_tp + d_fg) * 0.04;
                    out.push(ShotCandidate {
                        family: CandidateFamily::Combo,
                        target_piece: Some(target.id),
                        target_pocket: Some(p_idx as u8),
                        intent,
                        cut_angle_deg: cut_deg,
                        geometric_clearance: align_sf.min(align_ab),
                        bank_info: None,
                        heuristic_prior: prior,
                    });
                }
            }
        }
    }

    out.sort_by(|a, b| b.heuristic_prior.total_cmp(&a.heuristic_prior));
    out.truncate(max_results);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, MatchPhase, RulesProfile, Seat};

    #[test]
    fn two_coin_carom_planner_discovers_kiss_combination_to_pocket() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        // Feeder coin inline toward corner pocket via target coin
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(10.0, 10.0);
        st.board.pieces[1].on_board = true;
        st.board.pieces[1].color = PieceColor::White;
        st.board.pieces[1].pos = Vec2Fx::from_f64(21.0, 21.0);

        let cands = generate_two_coin_kiss_caroms(&st, 4);
        assert!(!cands.is_empty());
        assert_eq!(cands[0].family, CandidateFamily::Combo);
    }
}
