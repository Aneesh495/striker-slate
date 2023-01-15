//! Authoritative Carrom multiplayer game server, versioned wire contracts,
//! crash-safe replay journaling, reconnect recovery, and HTTP/WebSocket transport.

pub mod journal;
pub mod protocol;
pub mod room;
pub mod server;

pub use journal::{JournalEntry, MatchJournal};
pub use protocol::{
    BotSuggestReq, BotSuggestResp, CreateRoomReq, CreateRoomResp, NetError, PieceView,
    ReplayExportResp, RoomSnapshotView, ShotFrameView, SubmitShotReq, SubmitShotResp,
    SyncDeltaResp, NET_PROTOCOL_VERSION,
};
pub use room::{AuthoritativeRoom, RoomManager};
pub use server::{serve_blocking, ServerConfig};
