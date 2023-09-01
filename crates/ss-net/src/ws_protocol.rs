use serde::{Deserialize, Serialize};

use crate::protocol::RoomSnapshotView;

/// Versioned WebSocket wire frames exchanged between tabletop clients and `striker-slate serve`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum WsWireFrame {
    Subscribe { room_id: String, last_seen_seq: u64 },
    Ping { client_ts_ms: u64 },
    Pong { client_ts_ms: u64, server_seq: u64 },
    Snapshot { snapshot: RoomSnapshotView },
    Error { code: String, message: String },
}

impl WsWireFrame {
    pub fn to_json_text(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    pub fn from_json_text(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_wire_frame_round_trips_control_messages() {
        let sub = WsWireFrame::Subscribe {
            room_id: "ss-0012".to_string(),
            last_seen_seq: 4,
        };
        let encoded = sub.to_json_text().unwrap();
        let decoded = WsWireFrame::from_json_text(&encoded).unwrap();
        match decoded {
            WsWireFrame::Subscribe {
                room_id,
                last_seen_seq,
            } => {
                assert_eq!(room_id, "ss-0012");
                assert_eq!(last_seen_seq, 4);
            }
            _ => panic!("unexpected variant"),
        }
    }
}
