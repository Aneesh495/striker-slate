//! Indian Carrom Federation (ICF) rules engine, casual profiles, board specifications,
//! legal striker placement validation, turn/queen/due/scoring FSM, puzzles, and replay contracts.

pub mod board;
pub mod board_presets;
pub mod coach_puzzle_gen;
pub mod coach_rules;
pub mod doubles_rotation;
pub mod doubles_strategy;
pub mod endgame_adjudicator;
pub mod error;
pub mod events;
pub mod foul_ledger;
pub mod foul_recovery;
pub mod fsm;
pub mod handicap_profiles;
pub mod icf_audit_report;
pub mod icf_glossary;
pub mod match_history;
pub mod match_series;
pub mod notation;
pub mod opening_validator;
pub mod pgn_export;
pub mod placement;
pub mod puzzle_verifier;
pub mod puzzles;
pub mod puzzles_pack;
pub mod queen_edge_cases;
pub mod record_diff;
pub mod replay;
pub mod replay_repair;
pub mod rules_audit;
pub mod spec;
pub mod tournament_rules;

pub use board::{standard_icf_rack, BoardState, PieceColor, PieceId, PieceState, Seat, Team};
pub use board_presets::{tournament_board_presets, NamedBoardPreset};
pub use coach_puzzle_gen::generate_verified_coach_drills;
pub use coach_rules::{analyze_rule_advisories, CoachAdvisory, CoachWarningKind};
pub use doubles_rotation::{audit_doubles_partnership_replay, DoublesPartnershipStats};
pub use doubles_strategy::{audit_doubles_turn_sequence, DoublesSeatAttribution};
pub use endgame_adjudicator::{
    adjudicate_endgame_board, is_queen_bonus_eligible, max_remaining_board_sweep_points,
    EndgameSettlement,
};
pub use error::RulesError;
pub use events::{
    ContactSummary, PhysicsShotOutcome, PocketedPieceEvent, ShotIntent, StrikerPocketEvent,
};
pub use foul_ledger::{FoulLedgerEntry, InfractionKind, MatchFoulLedger};
pub use foul_recovery::{restore_multiple_pieces_to_center, RestoredPiecePlacement};
pub use fsm::{
    BoardEndReason, DueState, MatchPhase, MatchState, QueenState, RuleAuditEvent, TurnResolution,
};
pub use handicap_profiles::HandicapProfileConfig;
pub use icf_audit_report::{
    run_icf_compliance_audit, IcfComplianceAuditReport, IcfComplianceClauseStatus,
};
pub use icf_glossary::{audit_icf_clauses, IcfLawClause};
pub use match_history::{summarize_replay_analytics, BoardScorecard, MatchAnalyticsSummary};
pub use match_series::{MatchSeriesDirector, SeriesBoardResult};
pub use notation::{CsnDocument, CsnMove};
pub use opening_validator::{audit_rack_symmetry, RackSymmetryAudit};
pub use pgn_export::{build_tournament_archive_book, TournamentArchiveBook};
pub use placement::{
    baseline_world_pos, legal_baseline_intervals, nearest_legal_baseline_param,
    validate_striker_placement, BaselineInterval, PlacementCheck,
};
pub use puzzle_verifier::{profile_puzzle_geometry, PuzzleDifficultyEstimate};
pub use puzzles::{builtin_puzzles, evaluate_puzzle_outcome, PuzzleObjective, PuzzleSpec};
pub use puzzles_pack::{extended_puzzle_pack, generate_procedural_puzzle, PuzzlePackStats};
pub use queen_edge_cases::{inspect_queen_eligibility, QueenEligibilityReport};
pub use record_diff::{diff_replays, ReplayDiffReport};
pub use replay::{BoardSnapshotV1, MatchReplayV1, ReplayTurnV1};
pub use replay_repair::{
    pinpoint_first_replay_divergence, ReplayAlignmentDiagnosis, ReplayDivergencePoint,
};
pub use rules_audit::audit_match_invariants;
pub use spec::{BoardSpec, GameMode, RulesProfile, RulesProfileKind, RULES_SCHEMA_VERSION};
pub use tournament_rules::{BracketPlayer, PairedFixture, TournamentBracket};
