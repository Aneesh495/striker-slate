use serde::{Deserialize, Serialize};
use ss_rules::{CsnDocument, MatchReplayV1};

/// Server-level observability counters exported via `/api/metrics`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerMetricsSnapshot {
    pub active_rooms: usize,
    pub total_shots_simulated: u64,
    pub deduplicated_retries: u64,
    pub rejected_intents: u64,
    pub ws_broadcasts: u64,
}

/// Formats a room's `MatchReplayV1` into portable Carrom Shot Notation (CSN-v1).
pub fn export_replay_as_csn(room_id: &str, replay: &MatchReplayV1) -> String {
    let doc = CsnDocument::from_replay(&format!("Striker Slate Room {room_id}"), replay);
    doc.format_text()
}
