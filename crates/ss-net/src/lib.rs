//! Authoritative Carrom multiplayer game server, versioned wire contracts,
//! crash-safe replay journaling, reconnect recovery, and HTTP/WebSocket transport.

pub mod admin_metrics;
pub mod auth_token;
pub mod heartbeat;
pub mod http_router;
pub mod journal;
pub mod lobby;
pub mod matchmaking;
pub mod metrics_exporter;
pub mod protocol;
pub mod protocol_v2;
pub mod rate_limit;
pub mod rate_limiter_v2;
pub mod reconcile;
pub mod replay_stream;
pub mod room;
pub mod room_archive;
pub mod room_snapshots_v2;
pub mod server;
pub mod spectator;
pub mod ws_protocol;

pub use admin_metrics::{export_replay_as_csn, ServerMetricsSnapshot};
pub use auth_token::{RoomTokenAuthority, SignedSeatToken};
pub use heartbeat::{ClientHeartbeat, SessionHeartbeatRegistry};
pub use http_router::{handle_extended_route, serve_safe_static, HttpResponse};
pub use journal::{JournalEntry, MatchJournal};
pub use lobby::{PlayerRating, RatingLedger};
pub use matchmaking::{MatchQueueTicket, MatchedPairing, MatchmakingQueue};
pub use metrics_exporter::LatencyMetricsRecorder;
pub use protocol::{
    BotSuggestReq, BotSuggestResp, CreateRoomReq, CreateRoomResp, NetError, PieceView,
    ReplayExportResp, RoomSnapshotView, ShotFrameView, SubmitShotReq, SubmitShotResp,
    SyncDeltaResp, NET_PROTOCOL_VERSION,
};
pub use protocol_v2::{create_custom_board_room, CustomBoardReq, RoomAnalysisResp};
pub use rate_limit::TokenBucketLimiter;
pub use rate_limiter_v2::{RateCheckDecision, SlidingWindowLimiter};
pub use reconcile::{simulate_jitter_reconciliation, JitterRecoveryReport};
pub use replay_stream::{
    compute_snapshot_delta, dequantize_frames, quantize_frames, CompactFramePacket,
    SnapshotDeltaPacket,
};
pub use room::{AuthoritativeRoom, RoomManager};
pub use room_archive::{ArchivedMatchSummary, CompletedMatchArchive};
pub use room_snapshots_v2::{RewindDiffSummary, RoomSnapshotTimeline};
pub use server::{serve_blocking, ServerConfig};
pub use spectator::{SpectatorHub, SpectatorRoomFeed, SpectatorTelemetryPoint};
pub use ws_protocol::WsWireFrame;
