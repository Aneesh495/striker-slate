//! Native Carrom shot candidate generation, tactical board evaluation,
//! noise-aware continuous shot optimization, and exact small-position endgame resolution.

pub mod bot;
pub mod candidates;
pub mod endgame_tree;
pub mod opening_book;
pub mod optimizer;
pub mod two_rail_bank;
pub mod utility;

pub use bot::{
    choose_bot_shot, BotConfig, BotDecision, BotDifficulty, BotStrategy, ShotNoiseProfile,
};
pub use candidates::{
    generate_candidates, BankPathInfo, CandidateFamily, ShotCandidate,
};
pub use endgame_tree::EndgameTreeSolver;
pub use opening_book::{default_break_book, BreakBookEntry};
pub use optimizer::{optimize_shot_continuous, CandidateEvaluation, OptimizationReport};
pub use two_rail_bank::generate_two_rail_bank_candidates;
pub use utility::{evaluate_board_utility, exact_endgame_value};
