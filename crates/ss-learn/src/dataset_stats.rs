use serde::{Deserialize, Serialize};
use ss_physics::SurfaceProfile;
use ss_search::ShotNoiseProfile;

use crate::features::{extract_state_features, GLOBAL_FEAT_DIM};
use crate::splits::FrozenLayout;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureDistributionSummary {
    pub feature_index: usize,
    pub train_mean: f64,
    pub train_std: f64,
    pub eval_mean: f64,
    pub standardized_mean_shift: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitCovariateAudit {
    pub train_count: usize,
    pub eval_count: usize,
    pub max_standardized_shift: f64,
    pub global_summaries: Vec<FeatureDistributionSummary>,
}

/// Computes feature-wise means, standard deviations, and standardized covariate shift
/// `(mean_eval - mean_train) / std_train` across frozen train vs held-out splits.
pub fn audit_split_feature_shift(
    train: &[FrozenLayout],
    eval: &[FrozenLayout],
    surface: &SurfaceProfile,
    noise: &ShotNoiseProfile,
) -> SplitCovariateAudit {
    let collect_mat = |lays: &[FrozenLayout]| -> Vec<[f32; GLOBAL_FEAT_DIM]> {
        lays.iter()
            .map(|l| extract_state_features(&l.state, surface, noise).global)
            .collect()
    };

    let t_mat = collect_mat(train);
    let e_mat = collect_mat(eval);
    let mut summaries = Vec::with_capacity(GLOBAL_FEAT_DIM);
    let mut max_shift = 0.0_f64;

    for d in 0..GLOBAL_FEAT_DIM {
        let tn = t_mat.len().max(1) as f64;
        let en = e_mat.len().max(1) as f64;

        let t_mean = t_mat.iter().map(|r| r[d] as f64).sum::<f64>() / tn;
        let t_var = t_mat
            .iter()
            .map(|r| (r[d] as f64 - t_mean).powi(2))
            .sum::<f64>()
            / (tn - 1.0).max(1.0);
        let t_std = t_var.sqrt();

        let e_mean = e_mat.iter().map(|r| r[d] as f64).sum::<f64>() / en;
        let shift = if t_std > 1e-6 {
            (e_mean - t_mean).abs() / t_std
        } else {
            (e_mean - t_mean).abs()
        };
        max_shift = max_shift.max(shift);

        summaries.push(FeatureDistributionSummary {
            feature_index: d,
            train_mean: t_mean,
            train_std: t_std,
            eval_mean: e_mean,
            standardized_mean_shift: shift,
        });
    }

    SplitCovariateAudit {
        train_count: train.len(),
        eval_count: eval.len(),
        max_standardized_shift: max_shift,
        global_summaries: summaries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn split_covariate_audit_reports_finite_shifts() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 42, 12, 4, 8);
        let rep = audit_split_feature_shift(
            &splits.train,
            &splits.held_out_test,
            &SurfaceProfile::tournament_powdered(),
            &ShotNoiseProfile::zero(),
        );
        assert_eq!(rep.global_summaries.len(), GLOBAL_FEAT_DIM);
        assert!(rep.max_standardized_shift.is_finite());
    }
}
