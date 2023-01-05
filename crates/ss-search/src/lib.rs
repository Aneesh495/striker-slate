//! Native Carrom shot candidate generation, tactical board evaluation,
//! noise-aware continuous shot optimization, and exact small-position endgame resolution.

pub mod bot;
pub mod candidates;
pub mod optimizer;
pub mod utility;

pub use bot::{
    choose_bot_shot, BotConfig, BotDecision, BotDifficulty, BotStrategy, ShotNoiseProfile,
};
pub use candidates::{
    generate_candidates, BankPathInfo, CandidateFamily, ShotCandidate,
};
pub use optimizer::{optimize_shot_continuous, CandidateEvaluation, OptimizationReport};
pub use utility::{evaluate_board_utility, exact_endgame_value};
