use serde::{Deserialize, Serialize};
use ss_physics::PhysicsConfig;
use ss_search::ShotNoiseProfile;

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};
use crate::splits::FrozenLayout;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationBin {
    pub bin_index: usize,
    pub count: usize,
    pub mean_pred_win_prob: f64,
    pub mean_empirical_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDiagnosticsReport {
    pub evaluated_positions: usize,
    pub mean_policy_entropy: f64,
    pub expected_calibration_error: f64,
    pub bins: Vec<CalibrationBin>,
}

/// Computes policy Shannon entropy and value-head Expected Calibration Error (ECE)
/// across a held-out or validation layout set.
pub fn compute_model_diagnostics(
    net: &PolicyValueNet,
    layouts: &[FrozenLayout],
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
) -> ModelDiagnosticsReport {
    let n_bins = 5_usize;
    let mut bin_counts = vec![0_usize; n_bins];
    let mut bin_pred = vec![0.0_f64; n_bins];
    let mut bin_emp = vec![0.0_f64; n_bins];
    let mut entropy_sum = 0.0_f64;
    let mut valid_n = 0_usize;

    for lay in layouts {
        let cands = ss_search::generate_candidates(&lay.state, 12);
        if cands.is_empty() {
            continue;
        }
        let sf = extract_state_features(&lay.state, &physics_cfg.surface, noise);
        let cfs: Vec<_> = cands
            .iter()
            .map(|c| extract_candidate_features(&lay.state, c))
            .collect();
        let cache = net.forward(&sf, &cfs);
        let probs = softmax(&cache.logits);
        let ent: f64 = probs
            .iter()
            .map(|&p| {
                let pf = p as f64;
                if pf > 1e-8 { -pf * pf.ln() } else { 0.0 }
            })
            .sum();
        entropy_sum += ent;

        let pred_win = (0.5 * (cache.value as f64 + 1.0)).clamp(0.0, 1.0);
        let material_u = ss_search::evaluate_board_utility(&lay.state, lay.state.active_team());
        let emp_win = (0.5 * ((material_u / 25.0).tanh() + 1.0)).clamp(0.0, 1.0);
        let b = ((pred_win * (n_bins as f64)).floor() as usize).min(n_bins - 1);
        bin_counts[b] += 1;
        bin_pred[b] += pred_win;
        bin_emp[b] += emp_win;
        valid_n += 1;
    }

    let mut bins = Vec::with_capacity(n_bins);
    let mut ece = 0.0_f64;
    for b in 0..n_bins {
        let cnt = bin_counts[b];
        let mp = if cnt > 0 { bin_pred[b] / (cnt as f64) } else { 0.0 };
        let me = if cnt > 0 { bin_emp[b] / (cnt as f64) } else { 0.0 };
        if valid_n > 0 && cnt > 0 {
            ece += ((cnt as f64) / (valid_n as f64)) * (mp - me).abs();
        }
        bins.push(CalibrationBin {
            bin_index: b,
            count: cnt,
            mean_pred_win_prob: mp,
            mean_empirical_score: me,
        });
    }

    ModelDiagnosticsReport {
        evaluated_positions: valid_n,
        mean_policy_entropy: if valid_n > 0 {
            entropy_sum / (valid_n as f64)
        } else {
            0.0
        },
        expected_calibration_error: ece,
        bins,
    }
}
