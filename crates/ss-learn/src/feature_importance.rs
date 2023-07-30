use serde::{Deserialize, Serialize};
use ss_physics::SurfaceProfile;
use ss_rules::MatchState;
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features, GLOBAL_FEAT_DIM};
use crate::network::PolicyValueNet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureImportanceRow {
    pub feature_index: usize,
    pub feature_name: String,
    pub mean_abs_value_sensitivity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaliencyAttributionReport {
    pub num_layouts_sampled: usize,
    pub top_global_features: Vec<FeatureImportanceRow>,
}

const GLOBAL_FEATURE_NAMES: [&str; GLOBAL_FEAT_DIM] = [
    "own_coins_frac",
    "opp_coins_frac",
    "queen_on_board",
    "queen_pending_own",
    "queen_covered_own",
    "own_score_norm",
    "opp_score_norm",
    "own_due_frac",
    "opp_due_frac",
    "queen_cap_margin",
    "is_break_phase",
    "surface_mu_striker",
    "surface_mu_coin",
    "surface_e_rail",
    "noise_sigma_angle",
    "noise_sigma_power",
];

/// Computes finite-difference input sensitivity of the learned Value head across global state features
/// over a validation/evaluation slice of `MatchState` snapshots.
pub fn compute_global_feature_saliency(
    net: &PolicyValueNet,
    states: &[MatchState],
    surface: &SurfaceProfile,
    noise: &ShotNoiseProfile,
) -> SaliencyAttributionReport {
    let mut accum = vec![0.0_f32; GLOBAL_FEAT_DIM];
    let eps = 0.02_f32;
    let mut counted = 0usize;

    for st in states {
        let mut feats = extract_state_features(st, surface, noise);
        let cands = generate_candidates(st, 6);
        let cand_feats: Vec<_> = cands
            .iter()
            .map(|c| extract_candidate_features(st, c))
            .collect();
        if cand_feats.is_empty() {
            continue;
        }
        counted += 1;
        for d in 0..GLOBAL_FEAT_DIM {
            let orig = feats.global[d];
            feats.global[d] = orig + eps;
            let vp = net.forward(&feats, &cand_feats).value;
            feats.global[d] = orig - eps;
            let vm = net.forward(&feats, &cand_feats).value;
            feats.global[d] = orig;
            accum[d] += ((vp - vm) / (2.0 * eps)).abs();
        }
    }

    let denom = counted.max(1) as f32;
    let mut rows: Vec<FeatureImportanceRow> = (0..GLOBAL_FEAT_DIM)
        .map(|d| FeatureImportanceRow {
            feature_index: d,
            feature_name: GLOBAL_FEATURE_NAMES[d].to_string(),
            mean_abs_value_sensitivity: accum[d] / denom,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.mean_abs_value_sensitivity
            .total_cmp(&a.mean_abs_value_sensitivity)
    });

    SaliencyAttributionReport {
        num_layouts_sampled: counted,
        top_global_features: rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn feature_saliency_produces_sorted_nonnegative_attributions() {
        let spec = BoardSpec::icf_standard();
        let st = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let net = PolicyValueNet::random_init(7);
        let surf = SurfaceProfile::tournament_powdered();
        let noise = ShotNoiseProfile::for_difficulty(ss_search::BotDifficulty::Master);
        let rep = compute_global_feature_saliency(&net, &[st], &surf, &noise);
        assert_eq!(rep.num_layouts_sampled, 1);
        assert_eq!(rep.top_global_features.len(), GLOBAL_FEAT_DIM);
        assert!(
            rep.top_global_features[0].mean_abs_value_sensitivity
                >= rep.top_global_features[GLOBAL_FEAT_DIM - 1].mean_abs_value_sensitivity
        );
    }
}
