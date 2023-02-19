//! Indian Carrom Federation (ICF) rules engine, casual profiles, board specifications,
//! legal striker placement validation, turn/queen/due/scoring FSM, puzzles, and replay contracts.

pub mod board;
pub mod coach_rules;
pub mod error;
pub mod events;
pub mod fsm;
pub mod notation;
pub mod placement;
pub mod puzzles;
pub mod replay;
pub mod spec;
pub mod tournament_rules;

pub use board::{standard_icf_rack, BoardState, PieceColor, PieceId, PieceState, Seat, Team};
pub use coach_rules::{analyze_rule_advisories, CoachAdvisory, CoachWarningKind};
pub use error::RulesError;
pub use events::{
    ContactSummary, PhysicsShotOutcome, PocketedPieceEvent, ShotIntent, StrikerPocketEvent,
};
pub use fsm::{
    BoardEndReason, DueState, MatchPhase, MatchState, QueenState, RuleAuditEvent, TurnResolution,
};
pub use notation::{CsnDocument, CsnMove};
pub use placement::{
    baseline_world_pos, legal_baseline_intervals, nearest_legal_baseline_param,
    validate_striker_placement, BaselineInterval, PlacementCheck,
};
pub use puzzles::{builtin_puzzles, evaluate_puzzle_outcome, PuzzleObjective, PuzzleSpec};
pub use replay::{BoardSnapshotV1, MatchReplayV1, ReplayTurnV1};
pub use spec::{BoardSpec, GameMode, RulesProfile, RulesProfileKind, RULES_SCHEMA_VERSION};
pub use tournament_rules::{BracketPlayer, PairedFixture, TournamentBracket};
