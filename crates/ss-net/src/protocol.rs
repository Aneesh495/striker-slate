use serde::{Deserialize, Serialize};
use ss_rules::{
    BoardEndReason, GameMode, MatchPhase, PieceColor, QueenState, RuleAuditEvent, RulesError,
    RulesProfileKind, Seat, Team,
};
use ss_search::{BotDifficulty, BotStrategy, CandidateFamily};
use thiserror::Error;

pub const NET_PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NetError {
    #[error("unsupported protocol version {found} (expected {expected})")]
    UnsupportedVersion { expected: u32, found: u32 },
    #[error("room `{room_id}` not found")]
    RoomNotFound { room_id: String },
    #[error("unauthorized player token for seat {seat:?}")]
    UnauthorizedToken { seat: Seat },
    #[error("duplicate out-of-order sequence {got}, expected {expected}")]
    SequenceMismatch { expected: u64, got: u64 },
    #[error("invalid request parameter `{field}`: {reason}")]
    InvalidRequest { field: &'static str, reason: String },
    #[error("rules rejection: {0}")]
    Rules(#[from] RulesError),
    #[error("physics error: {0}")]
    Physics(#[from] ss_physics::PhysicsError),
    #[error("journal persistence error: {0}")]
    JournalIo(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRoomReq {
    pub schema_version: u32,
    pub mode: GameMode,
    pub rules_profile: RulesProfileKind,
    pub doubles: bool,
    pub surface_profile: String,
    pub bot_difficulty: Option<BotDifficulty>,
    pub bot_strategy: Option<BotStrategy>,
    pub puzzle_id: Option<String>,
    pub enable_aim_noise: bool,
    pub seed: Option<u64>,
}

impl Default for CreateRoomReq {
    fn default() -> Self {
        Self {
            schema_version: NET_PROTOCOL_VERSION,
            mode: GameMode::LocalHotSeat,
            rules_profile: RulesProfileKind::IcfOfficial,
            doubles: false,
            surface_profile: "tournament-powdered".to_string(),
            bot_difficulty: Some(BotDifficulty::Master),
            bot_strategy: Some(BotStrategy::NoiseAwareSearch),
            puzzle_id: None,
            enable_aim_noise: true,
            seed: Some(20261222),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRoomResp {
    pub room_id: String,
    pub seat_tokens: Vec<(Seat, String)>,
    pub snapshot: RoomSnapshotView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitShotReq {
    pub schema_version: u32,
    pub player_token: String,
    pub seq: u64,
    pub seat: Seat,
    pub baseline_s_cm: f64,
    pub aim_angle_rad: f64,
    pub power_speed_cm_s: f64,
    pub claim_queen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PieceView {
    pub id: u8,
    pub color: PieceColor,
    pub on_board: bool,
    pub x_cm: f64,
    pub y_cm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotFrameView {
    pub time_s: f64,
    pub bodies: Vec<(bool, f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomSnapshotView {
    pub schema_version: u32,
    pub room_id: String,
    pub seq: u64,
    pub mode: GameMode,
    pub rules_label: String,
    pub is_competition_official: bool,
    pub surface_label: String,
    pub board_number: u32,
    pub turn_index: u32,
    pub active_seat: Seat,
    pub active_team: Team,
    pub doubles_enabled: bool,
    pub scores: [u32; 2],
    pub pending_dues: [u32; 2],
    pub queen_state: QueenState,
    pub phase: MatchPhase,
    pub board_end_summary: Option<(Team, u32, BoardEndReason)>,
    pub legal_intervals_cm: Vec<(f64, f64)>,
    pub pieces: Vec<PieceView>,
    pub last_frames: Vec<ShotFrameView>,
    pub last_audit_events: Vec<RuleAuditEvent>,
    pub state_hash: String,
    pub ply_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitShotResp {
    pub accepted: bool,
    pub deduplicated: bool,
    pub snapshot: RoomSnapshotView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotSuggestReq {
    pub schema_version: u32,
    pub difficulty: Option<BotDifficulty>,
    pub strategy: Option<BotStrategy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotSuggestResp {
    pub seat: Seat,
    pub baseline_s_cm: f64,
    pub aim_angle_rad: f64,
    pub power_speed_cm_s: f64,
    pub family: CandidateFamily,
    pub expected_utility: Option<f64>,
    pub pocketing_probability: Option<f64>,
    pub foul_probability: Option<f64>,
    pub pre_state_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncDeltaResp {
    pub room_id: String,
    pub from_ply: usize,
    pub latest_ply: usize,
    pub turns: Vec<ss_rules::ReplayTurnV1>,
    pub snapshot: RoomSnapshotView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayExportResp {
    pub room_id: String,
    pub replay: ss_rules::MatchReplayV1,
    pub digest: String,
}
