use serde::{Deserialize, Serialize};
use ss_physics::PhysicsConfig;
use ss_rules::MatchState;
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnsemblePrediction {
    pub mean_value: f32,
    pub epistemic_std: f32,
    pub mean_policy_probs: Vec<f32>,
    pub lcb_value: f32,
}

/// Bootstrap ensemble of independent `PolicyValueNet` heads providing calibrated
/// epistemic uncertainty estimates (`epistemic_std`) and Lower Confidence Bound (LCB) scoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValuePolicyEnsemble {
    pub members: Vec<PolicyValueNet>,
    pub lcb_beta: f32,
}

impl ValuePolicyEnsemble {
    pub fn from_members(members: Vec<PolicyValueNet>, lcb_beta: f32) -> Self {
        Self { members, lcb_beta }
    }

    pub fn predict_state(
        &self,
        state: &MatchState,
        physics_cfg: &PhysicsConfig,
        noise: &ShotNoiseProfile,
        candidate_budget: usize,
    ) -> EnsemblePrediction {
        let cands = generate_candidates(state, candidate_budget);
        if self.members.is_empty() {
            return EnsemblePrediction {
                mean_value: 0.0,
                epistemic_std: 0.0,
                mean_policy_probs: vec![],
                lcb_value: 0.0,
            };
        }
        let sf = extract_state_features(state, &physics_cfg.surface, noise);
        let cfs: Vec<_> = cands
            .iter()
            .map(|c| extract_candidate_features(state, c))
            .collect();

        let mut values = Vec::with_capacity(self.members.len());
        let mut probs_sum = vec![0.0_f32; cands.len()];

        for m in &self.members {
            let cache = m.forward(&sf, &cfs);
            values.push(cache.value);
            let p = softmax(&cache.logits);
            for (i, &pi) in p.iter().enumerate() {
                probs_sum[i] += pi;
            }
        }

        let k = self.members.len() as f32;
        let mean_v = values.iter().sum::<f32>() / k;
        let var_v = values
            .iter()
            .map(|&v| (v - mean_v) * (v - mean_v))
            .sum::<f32>()
            / k.max(1.0);
        let std_v = var_v.sqrt();
        for ps in &mut probs_sum {
            *ps /= k;
        }

        EnsemblePrediction {
            mean_value: mean_v,
            epistemic_std: std_v,
            mean_policy_probs: probs_sum,
            lcb_value: mean_v - self.lcb_beta * std_v,
        }
    }
}
