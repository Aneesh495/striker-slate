use ss_physics::{pocket_centers, SurfaceProfile};
use ss_rules::{MatchPhase, MatchState, PieceColor, QueenState};
use ss_search::{CandidateFamily, ShotCandidate, ShotNoiseProfile};

pub const COIN_FEAT_DIM: usize = 14;
pub const GLOBAL_FEAT_DIM: usize = 16;
pub const CAND_FEAT_DIM: usize = 14;

#[derive(Debug, Clone)]
pub struct StateFeatures {
    pub coins: Vec<[f32; COIN_FEAT_DIM]>,
    pub global: [f32; GLOBAL_FEAT_DIM],
}

/// Extracts strictly public pre-shot observations from `(MatchState, SurfaceProfile, ShotNoiseProfile)`.
/// Never inspects RNG seeds or future motor execution noise draws.
pub fn extract_state_features(
    state: &MatchState,
    surface: &SurfaceProfile,
    noise: &ShotNoiseProfile,
) -> StateFeatures {
    let half = state.spec.half_board_cm.to_f64().max(1.0);
    let pockets = pocket_centers(&state.spec);
    let actor_team = state.active_team();
    let own_color = actor_team.piece_color();
    let opp_color = actor_team.opponent().piece_color();

    let mut coins = Vec::with_capacity(19);
    for piece in &state.board.pieces {
        if !piece.on_board {
            continue;
        }
        let (x, y) = piece.pos.to_f64_pair();
        let mut p_dists = [0.0_f64; 4];
        let mut min_p = 100.0_f64;
        for (k, &pk) in pockets.iter().enumerate() {
            let d = piece.pos.dist(pk).to_f64();
            p_dists[k] = (d / (2.0 * half)).clamp(0.0, 1.5);
            min_p = min_p.min(d);
        }
        let neighbors = state
            .board
            .pieces
            .iter()
            .filter(|q| q.on_board && q.id != piece.id && q.pos.dist(piece.pos).to_f64() < 7.0)
            .count() as f64;
        let edge_prox = ((half - x.abs().max(y.abs())) / half).clamp(0.0, 1.0);
        let is_own = if piece.color == own_color { 1.0 } else { 0.0 };
        let is_opp = if piece.color == opp_color { 1.0 } else { 0.0 };
        let is_q = if piece.color == PieceColor::Queen { 1.0 } else { 0.0 };

        coins.push([
            (x / half) as f32,
            (y / half) as f32,
            is_own,
            is_opp,
            is_q,
            (min_p / (2.0 * half)) as f32,
            p_dists[0] as f32,
            p_dists[1] as f32,
            p_dists[2] as f32,
            p_dists[3] as f32,
            (neighbors / 6.0).min(1.0) as f32,
            edge_prox as f32,
            if is_q > 0.5 && state.board.count_pocketed(own_color) > 0 { 1.0 } else { 0.0 },
            1.0,
        ]);
    }
    if coins.is_empty() {
        coins.push([0.0; COIN_FEAT_DIM]);
    }

    let own_left = state.board.count_on_board(own_color) as f32 / 9.0;
    let opp_left = state.board.count_on_board(opp_color) as f32 / 9.0;
    let q_on = matches!(state.queen, QueenState::OnBoard | QueenState::ReturnedToCenter) as u8 as f32;
    let q_pend_self = matches!(state.queen, QueenState::PendingCover { holder_team, .. } if holder_team == actor_team) as u8 as f32;
    let q_pend_opp = matches!(state.queen, QueenState::PendingCover { holder_team, .. } if holder_team != actor_team) as u8 as f32;
    let q_cov_self = matches!(state.queen, QueenState::Covered { holder_team } if holder_team == actor_team) as u8 as f32;
    let q_cov_opp = matches!(state.queen, QueenState::Covered { holder_team } if holder_team != actor_team) as u8 as f32;
    let own_due = (state.dues.pending_dues[actor_team.index()] as f32 / 3.0).min(1.0);
    let opp_due = (state.dues.pending_dues[actor_team.opponent().index()] as f32 / 3.0).min(1.0);
    let s_diff = ((state.scores[actor_team.index()] as f32)
        - (state.scores[actor_team.opponent().index()] as f32))
        / 29.0;
    let is_break = matches!(state.phase, MatchPhase::Break { .. }) as u8 as f32;

    let global = [
        own_left,
        opp_left,
        q_on,
        q_pend_self,
        q_pend_opp,
        q_cov_self,
        q_cov_opp,
        own_due,
        opp_due,
        s_diff,
        is_break,
        (surface.mu_kinetic_coin.to_f64() * 4.0) as f32,
        (surface.mu_kinetic_striker.to_f64() * 4.0) as f32,
        surface.restitution_disk.to_f64() as f32,
        (noise.sigma_angle_rad * 20.0) as f32,
        (noise.sigma_power_frac * 10.0) as f32,
    ];

    StateFeatures { coins, global }
}

/// Extracts candidate shot features aligned with public state context.
pub fn extract_candidate_features(
    state: &MatchState,
    cand: &ShotCandidate,
) -> [f32; CAND_FEAT_DIM] {
    let half_base = state.spec.baseline_half_len_cm.to_f64().max(1.0);
    let max_spd = state.profile.max_striker_speed_cm_s.to_f64().max(1.0);
    let ang = cand.intent.aim_angle_rad.to_f64();
    let target_color = cand.target_piece.map(|p| p.color());
    let own_color = state.active_team().piece_color();

    [
        (cand.family == CandidateFamily::Direct) as u8 as f32,
        (cand.family == CandidateFamily::Bank) as u8 as f32,
        (cand.family == CandidateFamily::Combo) as u8 as f32,
        (cand.family == CandidateFamily::ClusterClear) as u8 as f32,
        (cand.family == CandidateFamily::Defense) as u8 as f32,
        (cand.intent.baseline_s_cm.to_f64() / half_base) as f32,
        ang.sin() as f32,
        ang.cos() as f32,
        (cand.intent.power_speed_cm_s.to_f64() / max_spd) as f32,
        (cand.cut_angle_deg / 90.0).clamp(0.0, 1.0) as f32,
        (cand.geometric_clearance / 8.0).clamp(0.0, 1.0) as f32,
        (target_color == Some(PieceColor::Queen)) as u8 as f32,
        (target_color == Some(own_color)) as u8 as f32,
        cand.heuristic_prior.clamp(-1.0, 2.0) as f32,
    ]
}
