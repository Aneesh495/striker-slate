use serde::{Deserialize, Serialize};
use ss_physics::PhysicsConfig;
use ss_search::ShotNoiseProfile;

use crate::curriculum::{train_single_seed, CurriculumConfig};
use crate::diagnostics::compute_model_diagnostics;
use crate::network::PolicyValueNet;
use crate::splits::SplitRegistryV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AblationEntry {
    pub variant: String,
    pub val_policy_top1_acc: f32,
    pub mean_policy_entropy: f64,
    pub expected_calibration_error: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AblationSuiteReport {
    pub seed: u64,
    pub entries: Vec<AblationEntry>,
}

/// Runs a controlled ablation comparing random initialization, short Stage-1 training,
/// and full 3-stage curriculum training on the frozen validation split.
pub fn run_curriculum_ablation(
    seed: u64,
    splits: &SplitRegistryV1,
    physics_cfg: &PhysicsConfig,
) -> AblationSuiteReport {
    let noise = ShotNoiseProfile::for_difficulty(ss_search::BotDifficulty::Club);
    let mut entries = Vec::new();

    // 1. Untrained random init baseline
    let rand_net = PolicyValueNet::random_init(seed);
    let diag0 = compute_model_diagnostics(&rand_net, &splits.val, physics_cfg, &noise);
    entries.push(AblationEntry {
        variant: "random-init-untrained".to_string(),
        val_policy_top1_acc: 0.0,
        mean_policy_entropy: diag0.mean_policy_entropy,
        expected_calibration_error: diag0.expected_calibration_error,
    });

    // 2. Stage-1 only (2 epochs)
    let mut cfg1 = CurriculumConfig::default();
    cfg1.epochs = 2;
    cfg1.samples_per_epoch = 24;
    let r1 = train_single_seed(seed, splits, physics_cfg, &cfg1);
    let diag1 = compute_model_diagnostics(&r1.weights.net, &splits.val, physics_cfg, &noise);
    entries.push(AblationEntry {
        variant: "stage1-only".to_string(),
        val_policy_top1_acc: r1.epoch_metrics.last().map_or(0.0, |m| m.val_policy_top1_acc),
        mean_policy_entropy: diag1.mean_policy_entropy,
        expected_calibration_error: diag1.expected_calibration_error,
    });

    // 3. Full 3-stage curriculum
    let mut cfg3 = CurriculumConfig::default();
    cfg3.epochs = 6;
    cfg3.samples_per_epoch = 36;
    let r3 = train_single_seed(seed, splits, physics_cfg, &cfg3);
    let diag3 = compute_model_diagnostics(&r3.weights.net, &splits.val, physics_cfg, &noise);
    entries.push(AblationEntry {
        variant: "full-3stage-curriculum".to_string(),
        val_policy_top1_acc: r3.epoch_metrics.last().map_or(0.0, |m| m.val_policy_top1_acc),
        mean_policy_entropy: diag3.mean_policy_entropy,
        expected_calibration_error: diag3.expected_calibration_error,
    });

    AblationSuiteReport { seed, entries }
}
