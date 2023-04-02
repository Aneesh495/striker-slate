//! From-scratch DeepSets Policy & Value neural networks, AdamW optimization,
//! frozen train/val/held-out splits, 3-stage curriculum + self-play, and multi-seed
//! evaluation under deterministic and noisy physics.

pub mod ablation;
pub mod curriculum;
pub mod diagnostics;
pub mod eval;
pub mod features;
pub mod network;
pub mod optim;
pub mod replay_buffer;
pub mod splits;

pub use ablation::{run_curriculum_ablation, AblationEntry, AblationSuiteReport};
pub use curriculum::{train_single_seed, CurriculumConfig, EpochMetric, SeedTrainingResult};
pub use diagnostics::{compute_model_diagnostics, CalibrationBin, ModelDiagnosticsReport};
pub use eval::{
    choose_learned_shot, evaluate_multi_seed_campaign, AdverseMatchupRecord, MatchupStats,
    MultiSeedReport,
};
pub use features::{
    extract_candidate_features, extract_state_features, CAND_FEAT_DIM, COIN_FEAT_DIM,
    GLOBAL_FEAT_DIM,
};
pub use network::{ForwardCache, ModelWeightsV1, PolicyValueNet};
pub use optim::AdamW;
pub use replay_buffer::{BufferStats, PrioritizedReplayBuffer, SelfPlayExperience};
pub use splits::{build_frozen_splits, FrozenLayout, SplitRegistryV1};
