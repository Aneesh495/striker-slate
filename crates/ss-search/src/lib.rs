//! Native Carrom shot candidate generation, tactical board evaluation,
//! noise-aware continuous shot optimization, and exact small-position endgame resolution.

pub mod bandit_cem;
pub mod baseline_coverage;
pub mod bot;
pub mod candidates;
pub mod carom_chain_planner;
pub mod carom_patterns;
pub mod cluster_break_opt;
pub mod defensive_planner;
pub mod endgame_dp;
pub mod endgame_patterns;
pub mod endgame_tree;
pub mod heuristic_weights;
pub mod mcts;
pub mod multi_turn_planner;
pub mod opening_book;
pub mod optimizer;
pub mod pocket_line_scorer;
pub mod queen_cover_planner;
pub mod rollout_policy;
pub mod rollout_scheduler;
pub mod safety_map;
pub mod shot_clusters_gmm;
pub mod shot_inspector;
pub mod shot_replay_annotator;
pub mod three_ball_combo;
pub mod threat_horizon;
pub mod two_rail_bank;
pub mod utility;

pub use bandit_cem::{optimize_multimodal_gmm_cem, GmmClusterMode, GmmOptimizationReport};
pub use baseline_coverage::{analyze_baseline_coverage, BaselineControlReport};
pub use bot::{
    choose_bot_shot, BotConfig, BotDecision, BotDifficulty, BotStrategy, ShotNoiseProfile,
};
pub use candidates::{
    generate_candidates, BankPathInfo, CandidateFamily, ShotCandidate,
};
pub use carom_chain_planner::generate_two_coin_kiss_caroms;
pub use carom_patterns::{
    analyze_tactical_patterns, generate_defensive_dislodge_candidates, ClusterZone, PocketHanger,
    TacticalPatternSummary,
};
pub use cluster_break_opt::{select_optimal_break_shot, BreakCandidateEval};
pub use defensive_planner::{select_threat_aware_safety_shot, SafetyPlanEvaluation};
pub use endgame_dp::{solve_endgame_expectimax, EndgameDpSolution};
pub use endgame_patterns::{detect_endgame_motifs, EndgameMotif, EndgameMotifKind};
pub use endgame_tree::EndgameTreeSolver;
pub use heuristic_weights::TacticalEvalWeights;
pub use mcts::{run_progressive_mcts, MctsSearchStats};
pub use multi_turn_planner::{plan_two_turn_continuation, TwoTurnSequencePlan};
pub use opening_book::{default_break_book, BreakBookEntry};
pub use optimizer::{optimize_shot_continuous, CandidateEvaluation, OptimizationReport};
pub use pocket_line_scorer::{score_pocket_funnel_accessibility, PocketEntryQuality};
pub use queen_cover_planner::{plan_queen_capture_and_cover, QueenCoverPlan};
pub use rollout_policy::{allocate_rollouts_ucb1, UcbArmStats};
pub use rollout_scheduler::{sequential_halving_select_shot, HalvingCandidateStats};
pub use safety_map::{classify_shot_difficulty, compute_opponent_threat_map, OpponentThreatReport};
pub use shot_clusters_gmm::{cluster_multimodal_shot_basins, TacticalBasinCluster};
pub use shot_inspector::{inspect_candidate_tradeoffs, GmmMode, ShotComparisonRow};
pub use shot_replay_annotator::{
    annotate_replay_turns, AnnotatedTurn, ReplayAnnotationReport, ShotQualityGrade,
};
pub use three_ball_combo::generate_three_ball_combo_candidates;
pub use threat_horizon::{evaluate_opponent_threat_horizon, OpponentRunoutRisk};
pub use two_rail_bank::generate_two_rail_bank_candidates;
pub use utility::{evaluate_board_utility, exact_endgame_value};
