use serde::{Deserialize, Serialize};
use ss_physics::{PhysicsConfig, SurfaceProfile};
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};
use crate::splits::FrozenLayout;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointSurfaceMatrixEntry {
    pub seed: u64,
    pub surface_label: String,
    pub top1_prior_match_rate: f64,
    pub mean_value_abs: f64,
    pub eval_count: usize,
}

/// Evaluates multiple learned `PolicyValueNet` seed checkpoints across Tournament Powdered,
/// Club Standard, and Worn Dry surfaces on a frozen evaluation layout slice.
pub fn evaluate_checkpoints_cross_surface(
    checkpoints: &[(u64, PolicyValueNet)],
    layouts: &[FrozenLayout],
    noise: &ShotNoiseProfile,
) -> Vec<CheckpointSurfaceMatrixEntry> {
    let surfaces = [
        SurfaceProfile::tournament_powdered(),
        SurfaceProfile::club_standard(),
        SurfaceProfile::worn_dry(),
    ];
    let mut rows = Vec::new();
    let _phys = PhysicsConfig::default();

    for (seed, net) in checkpoints {
        for surf in &surfaces {
            let mut matches = 0usize;
            let mut val_abs_sum = 0.0_f64;
            let mut counted = 0usize;

            for lay in layouts {
                let cands = generate_candidates(&lay.state, 6);
                if cands.is_empty() {
                    continue;
                }
                let sf = extract_state_features(&lay.state, surf, noise);
                let cf: Vec<_> = cands
                    .iter()
                    .map(|c| extract_candidate_features(&lay.state, c))
                    .collect();
                let cache = net.forward(&sf, &cf);
                let probs = softmax(&cache.logits);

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
                    matches += 1;
                }
                val_abs_sum += cache.value.abs() as f64;
                counted += 1;
            }

            rows.push(CheckpointSurfaceMatrixEntry {
                seed: *seed,
                surface_label: surf.label.clone(),
                top1_prior_match_rate: matches as f64 / counted.max(1) as f64,
                mean_value_abs: val_abs_sum / counted.max(1) as f64,
                eval_count: counted,
            });
        }
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn cross_surface_evaluator_produces_grid_for_all_seeds_and_surfaces() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 42, 4, 2, 4);
        let nets = vec![
            (101, PolicyValueNet::random_init(101)),
            (202, PolicyValueNet::random_init(202)),
        ];
        let matrix = evaluate_checkpoints_cross_surface(
            &nets,
            &splits.held_out_test,
            &ShotNoiseProfile::zero(),
        );
        assert_eq!(matrix.len(), 6);
        assert!(matrix.iter().all(|r| r.eval_count >= 2));
    }
}
