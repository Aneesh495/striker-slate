use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Segment2, Vec2Fx};
use ss_physics::pocket_centers;
use ss_rules::{
    baseline_world_pos, legal_baseline_intervals, BoardState, MatchState, PieceColor, PieceId,
    ShotIntent, Team, RULES_SCHEMA_VERSION,
};

use crate::candidates::{CandidateFamily, ShotCandidate};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketHanger {
    pub piece_id: PieceId,
    pub color: PieceColor,
    pub pocket_index: u8,
    pub distance_cm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterZone {
    pub center_cm: (f64, f64),
    pub member_ids: Vec<PieceId>,
    pub own_count: usize,
    pub opp_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalPatternSummary {
    pub own_hangers: Vec<PocketHanger>,
    pub opp_hangers: Vec<PocketHanger>,
    pub clusters: Vec<ClusterZone>,
    pub blocked_own_pieces: Vec<PieceId>,
}

/// Scans `MatchState` to extract tactical Carrom features: pocket hangers,
/// dense multi-piece clusters, and pieces screened from direct pocket lanes.
pub fn analyze_tactical_patterns(state: &MatchState, perspective: Team) -> TacticalPatternSummary {
    let pockets = pocket_centers(&state.spec);
    let own_color = perspective.piece_color();
    let opp_color = perspective.opponent().piece_color();
    let coin_corr = state.spec.coin_diameter_cm.to_f64() * 0.96;

    let mut own_hangers = Vec::new();
    let mut opp_hangers = Vec::new();
    let mut blocked_own = Vec::new();

    for p in &state.board.pieces {
        if !p.on_board {
            continue;
        }
        let mut min_pk = (0_u8, 100.0_f64);
        let mut any_open_pocket = false;
        for (idx, &pk) in pockets.iter().enumerate() {
            let d = p.pos.dist(pk).to_f64();
            if d < min_pk.1 {
                min_pk = (idx as u8, d);
            }
            let seg = Segment2::new(p.pos, pk);
            let clear = state
                .board
                .pieces
                .iter()
                .filter(|q| q.on_board && q.id != p.id)
                .all(|q| seg.distance_to_point(q.pos).to_f64() >= coin_corr);
            if clear {
                any_open_pocket = true;
            }
        }
        if min_pk.1 < 10.5 {
            let hanger = PocketHanger {
                piece_id: p.id,
                color: p.color,
                pocket_index: min_pk.0,
                distance_cm: min_pk.1,
            };
            if p.color == own_color {
                own_hangers.push(hanger);
            } else if p.color == opp_color {
                opp_hangers.push(hanger);
            }
        }
        if p.color == own_color && !any_open_pocket {
            blocked_own.push(p.id);
        }
    }

    // Connected-component cluster detection within 5.5 cm radius
    let mut visited = [false; PieceId::TOTAL_PIECES];
    let mut clusters = Vec::new();
    for i in 0..PieceId::TOTAL_PIECES {
        if visited[i] || !state.board.pieces[i].on_board {
            continue;
        }
        let mut stack = vec![i];
        visited[i] = true;
        let mut comp = Vec::new();
        while let Some(u) = stack.pop() {
            comp.push(u);
            for v in 0..PieceId::TOTAL_PIECES {
                if !visited[v]
                    && state.board.pieces[v].on_board
                    && state.board.pieces[u].pos.dist(state.board.pieces[v].pos).to_f64() < 5.5
                {
                    visited[v] = true;
                    stack.push(v);
                }
            }
        }
        if comp.len() >= 3 {
            let mut sx = 0.0;
            let mut sy = 0.0;
            let mut own_c = 0;
            let mut opp_c = 0;
            let mut ids = Vec::with_capacity(comp.len());
            for &idx in &comp {
                let pc = &state.board.pieces[idx];
                let (x, y) = pc.pos.to_f64_pair();
                sx += x;
                sy += y;
                ids.push(pc.id);
                if pc.color == own_color {
                    own_c += 1;
                } else if pc.color == opp_color {
                    opp_c += 1;
                }
            }
            clusters.push(ClusterZone {
                center_cm: (sx / (comp.len() as f64), sy / (comp.len() as f64)),
                member_ids: ids,
                own_count: own_c,
                opp_count: opp_c,
            });
        }
    }

    own_hangers.sort_by(|a, b| a.distance_cm.total_cmp(&b.distance_cm));
    opp_hangers.sort_by(|a, b| a.distance_cm.total_cmp(&b.distance_cm));

    TacticalPatternSummary {
        own_hangers,
        opp_hangers,
        clusters,
        blocked_own_pieces: blocked_own,
    }
}

/// Generates defensive safety candidates that dislodge opponent pocket hangers away
/// from pockets or open jammed own pieces when no high-percentage pocketing shot exists.
pub fn generate_defensive_dislodge_candidates(state: &MatchState) -> Vec<ShotCandidate> {
    let patterns = analyze_tactical_patterns(state, state.active_team());
    let intervals = legal_baseline_intervals(
        &state.board,
        &state.spec,
        &state.profile,
        state.active_seat,
    );
    if intervals.is_empty() {
        return Vec::new();
    }
    let mid_s = Fixed::from_f64(0.5 * (intervals[0].start_cm.to_f64() + intervals[0].end_cm.to_f64()));
    let s_pos = baseline_world_pos(&state.spec, state.active_seat, mid_s).to_f64_pair();
    let pockets = pocket_centers(&state.spec);
    let mut out = Vec::new();

    for hanger in patterns.opp_hangers.iter().take(3) {
        let p = state.board.pieces[hanger.piece_id.0 as usize];
        let (ox, oy) = p.pos.to_f64_pair();
        let (px, py) = pockets[hanger.pocket_index as usize].to_f64_pair();
        // Aim on the pocket-facing side of the opponent coin to knock it back toward center
        let to_c_x = ox - px;
        let to_c_y = oy - py;
        let n = to_c_x.hypot(to_c_y).max(1e-6);
        let aim_x = ox - (to_c_x / n) * 1.4;
        let aim_y = oy - (to_c_y / n) * 1.4;
        let ang = (aim_y - s_pos.1).atan2(aim_x - s_pos.0);
        out.push(ShotCandidate {
            family: CandidateFamily::Defense,
            target_piece: Some(hanger.piece_id),
            target_pocket: None,
            intent: ShotIntent {
                schema_version: RULES_SCHEMA_VERSION,
                seat: state.active_seat,
                baseline_s_cm: mid_s,
                aim_angle_rad: Fixed::from_f64(ang),
                power_speed_cm_s: Fixed::from_f64(155.0),
                claim_queen: false,
            },
            cut_angle_deg: 20.0,
            geometric_clearance: 1.0,
            bank_info: None,
            heuristic_prior: 0.22 - 0.01 * hanger.distance_cm,
        });
    }

    for cl in patterns.clusters.iter().take(2) {
        let ang = (cl.center_cm.1 - s_pos.1).atan2(cl.center_cm.0 - s_pos.0);
        out.push(ShotCandidate {
            family: CandidateFamily::ClusterClear,
            target_piece: cl.member_ids.first().copied(),
            target_pocket: None,
            intent: ShotIntent {
                schema_version: RULES_SCHEMA_VERSION,
                seat: state.active_seat,
                baseline_s_cm: mid_s,
                aim_angle_rad: Fixed::from_f64(ang),
                power_speed_cm_s: Fixed::from_f64(295.0),
                claim_queen: false,
            },
            cut_angle_deg: 0.0,
            geometric_clearance: 1.5,
            bank_info: None,
            heuristic_prior: 0.18 + 0.05 * (cl.own_count as f64),
        });
    }
    let _ = BoardState::empty_off_board;
    let _ = Vec2Fx::ZERO;
    out
}
