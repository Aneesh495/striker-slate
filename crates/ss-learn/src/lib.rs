//! From-scratch DeepSets Policy & Value neural networks, AdamW optimization,
//! frozen train/val/held-out splits, 3-stage curriculum + self-play, and multi-seed
//! evaluation under deterministic and noisy physics.

pub mod curriculum;
pub mod eval;
pub mod features;
pub mod network;
pub mod optim;
pub mod splits;

pub use curriculum::{train_single_seed, CurriculumConfig, EpochMetric, SeedTrainingResult};
pub use eval::{
    choose_learned_shot, evaluate_multi_seed_campaign, AdverseMatchupRecord, MatchupStats,
    MultiSeedReport,
};
pub use features::{
    extract_candidate_features, extract_state_features, CAND_FEAT_DIM, COIN_FEAT_DIM,
    GLOBAL_FEAT_DIM,
};
pub use network::{ModelWeightsV1, PolicyValueNet, ForwardCache};
pub use optim::AdamW;
pub use splits::{build_frozen_splits, FrozenLayout, SplitRegistryV1};
