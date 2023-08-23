use serde::{Deserialize, Serialize};
use ss_physics::SurfaceProfile;
use ss_rules::MatchState;
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicySharpnessReport {
    pub layouts_checked: usize,
    pub mean_shannon_entropy: f64,
    pub mean_top1_probability: f64,
    pub top1_prior_agreement_rate: f64,
    pub collapsed_uniform_count: usize,
}

/// Evaluates whether a learned `PolicyValueNet` produces decisive non-collapsed
/// action distributions across a batch of test board layouts.
pub fn audit_policy_entropy_and_sharpness(
    net: &PolicyValueNet,
    states: &[MatchState],
    surface: &SurfaceProfile,
    noise: &ShotNoiseProfile,
) -> PolicySharpnessReport {
    let mut ent_sum = 0.0_f64;
    let mut top1_sum = 0.0_f64;
    let mut prior_agree = 0usize;
    let mut collapsed = 0usize;
    let mut counted = 0usize;

    for st in states {
        let cands = generate_candidates(st, 8);
        if cands.len() < 2 {
            continue;
        }
        let sf = extract_state_features(st, surface, noise);
        let cf: Vec<_> = cands
            .iter()
            .map(|c| extract_candidate_features(st, c))
            .collect();
        let cache = net.forward(&sf, &cf);
        let probs = softmax(&cache.logits);

        let ent: f64 = probs
            .iter()
            .map(|&p| {
                let pf = (p as f64).max(1e-12);
                -pf * pf.ln()
            })
            .sum();
        let max_ent = (probs.len() as f64).ln().max(1e-6);
        let top1_p = probs.iter().cloned().fold(0.0_f32, f32::max) as f64;
        let argmax_net = probs
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
        let argmax_prior = cands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.heuristic_prior.total_cmp(&b.1.heuristic_prior))
            .map(|(i, _)| i)
            .unwrap_or(0);

        if argmax_net == argmax_prior {
            prior_agree += 1;
        }
        if ent / max_ent > 0.995 {
            collapsed += 1;
        }
        ent_sum += ent;
        top1_sum += top1_p;
        counted += 1;
    }

    let d = counted.max(1) as f64;
    PolicySharpnessReport {
        layouts_checked: counted,
        mean_shannon_entropy: ent_sum / d,
        mean_top1_probability: top1_sum / d,
        top1_prior_agreement_rate: prior_agree as f64 / d,
        collapsed_uniform_count: collapsed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn policy_entropy_audit_evaluates_multiple_layouts() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 42, 6, 2, 2);
        let states: Vec<_> = splits.train.iter().map(|l| l.state.clone()).collect();
        let net = PolicyValueNet::random_init(19);
        let surf = SurfaceProfile::tournament_powdered();
        let noise = ShotNoiseProfile::zero();
        let rep = audit_policy_entropy_and_sharpness(&net, &states, &surf, &noise);
        assert!(rep.layouts_checked >= 2);
        assert!(rep.mean_shannon_entropy >= 0.0);
    }
}
