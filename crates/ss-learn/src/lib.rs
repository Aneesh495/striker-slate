//! From-scratch DeepSets Policy & Value neural networks, AdamW optimization,
//! frozen train/val/held-out splits, 3-stage curriculum + self-play, and multi-seed
//! evaluation under deterministic and noisy physics.

pub mod ablation;
pub mod attention;
pub mod checkpoint_eval;
pub mod cross_attn_net;
pub mod curriculum;
pub mod curriculum_scheduler;
pub mod dataset_export;
pub mod dataset_stats;
pub mod diagnostics;
pub mod distill_loss;
pub mod eval;
pub mod experience_replay_io;
pub mod feature_importance;
pub mod features;
pub mod gradient_check;
pub mod layer_norm;
pub mod lr_finder;
pub mod lr_schedule;
pub mod model_registry;
pub mod network;
pub mod optim;
pub mod policy_entropy_audit;
pub mod ppo_trainer;
pub mod replay_buffer;
pub mod reward_shaping;
pub mod splits;
pub mod td_lambda;
pub mod value_ensemble;

pub use ablation::{run_curriculum_ablation, AblationEntry, AblationSuiteReport};
pub use attention::{AttnCache, AttnGrads, SelfAttentionBlock};
pub use checkpoint_eval::{evaluate_checkpoints_cross_surface, CheckpointSurfaceMatrixEntry};
pub use cross_attn_net::{AttnNetCache, AttnPolicyValueNet};
pub use curriculum::{train_single_seed, CurriculumConfig, EpochMetric, SeedTrainingResult};
pub use curriculum_scheduler::AdaptiveCurriculumScheduler;
pub use dataset_export::{export_split_manifest_jsonl, FeatureScaler};
pub use dataset_stats::{
    audit_split_feature_shift, FeatureDistributionSummary, SplitCovariateAudit,
};
pub use diagnostics::{compute_model_diagnostics, CalibrationBin, ModelDiagnosticsReport};
pub use distill_loss::{
    kl_policy_loss_and_grad, train_distillation_minibatch, DistillationStepMetrics,
};
pub use eval::{
    choose_learned_shot, evaluate_multi_seed_campaign, AdverseMatchupRecord, MatchupStats,
    MultiSeedReport,
};
pub use experience_replay_io::{
    load_verified_trajectory_shard, save_verified_trajectory_shard, ReplayDatasetShard,
    SerializedTrajectoryRecord,
};
pub use feature_importance::{
    compute_global_feature_saliency, FeatureImportanceRow, SaliencyAttributionReport,
};
pub use features::{
    extract_candidate_features, extract_state_features, CAND_FEAT_DIM, COIN_FEAT_DIM,
    GLOBAL_FEAT_DIM,
};
pub use gradient_check::{verify_net_gradients_finite_diff, GradientCheckResult};
pub use layer_norm::{LayerNorm, LayerNormCache};
pub use lr_finder::{run_exponential_lr_range_test, LrFinderReport, LrRangePoint};
pub use lr_schedule::{CosineWarmupSchedule, EmaWeightShadow};
pub use model_registry::{ModelArtifactBundle, ModelCheckpointMetadata, MODEL_REGISTRY_SCHEMA};
pub use network::{ForwardCache, ModelWeightsV1, PolicyValueNet};
pub use optim::AdamW;
pub use policy_entropy_audit::{audit_policy_entropy_and_sharpness, PolicySharpnessReport};
pub use ppo_trainer::{train_ppo_iteration, PpoConfig, PpoIterMetrics};
pub use replay_buffer::{BufferStats, PrioritizedReplayBuffer, SelfPlayExperience};
pub use reward_shaping::{compute_potential_shaped_reward, ShapedRewardComponents};
pub use splits::{build_frozen_splits, FrozenLayout, SplitRegistryV1};
pub use td_lambda::{compute_gae_advantages, run_self_play_episode, SelfPlayEpisodeSummary, SelfPlayStep};
pub use value_ensemble::{EnsemblePrediction, ValuePolicyEnsemble};
