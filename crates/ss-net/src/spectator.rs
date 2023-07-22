use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use ss_rules::Seat;
use ss_search::evaluate_board_utility;

use crate::protocol::RoomSnapshotView;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpectatorTelemetryPoint {
    pub seq: u64,
    pub active_seat: Seat,
    pub white_score: i32,
    pub black_score: i32,
    pub white_remaining: usize,
    pub black_remaining: usize,
    pub win_prob_white: f64,
    pub commentary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpectatorRoomFeed {
    pub room_id: String,
    pub anti_sniping_delay_turns: usize,
    pub latest_visible_snapshot: Option<RoomSnapshotView>,
    pub telemetry_timeline: Vec<SpectatorTelemetryPoint>,
}

/// Manages delayed anti-sniping spectator feeds and win-probability timelines per match room.
#[derive(Clone, Default)]
pub struct SpectatorHub {
    inner: Arc<Mutex<HashMap<String, RoomQueue>>>,
}

struct RoomQueue {
    delay_turns: usize,
    pending_snapshots: VecDeque<RoomSnapshotView>,
    visible_snapshot: Option<RoomSnapshotView>,
    timeline: Vec<SpectatorTelemetryPoint>,
}

impl SpectatorHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn publish_turn(
        &self,
        room_id: &str,
        snapshot: RoomSnapshotView,
        delay_turns: usize,
        commentary: String,
        board_eval_score: Option<f64>,
    ) {
        let mut map = self.inner.lock().unwrap();
        let entry = map.entry(room_id.to_string()).or_insert_with(|| RoomQueue {
            delay_turns,
            pending_snapshots: VecDeque::new(),
            visible_snapshot: None,
            timeline: Vec::new(),
        });

        let w_rem = snapshot
            .pieces
            .iter()
            .filter(|p| p.on_board && matches!(p.color, ss_rules::PieceColor::White))
            .count();
        let b_rem = snapshot
            .pieces
            .iter()
            .filter(|p| p.on_board && matches!(p.color, ss_rules::PieceColor::Black))
            .count();

        let eval_raw = board_eval_score.unwrap_or_else(|| (b_rem as f64 - w_rem as f64) * 3.0);
        let win_prob_white = 1.0 / (1.0 + (-0.35 * eval_raw).exp());

        entry.timeline.push(SpectatorTelemetryPoint {
            seq: snapshot.seq,
            active_seat: snapshot.active_seat,
            white_score: snapshot.scores[0] as i32,
            black_score: snapshot.scores[1] as i32,
            white_remaining: w_rem,
            black_remaining: b_rem,
            win_prob_white,
            commentary,
        });

        entry.pending_snapshots.push_back(snapshot);
        while entry.pending_snapshots.len() > entry.delay_turns {
            entry.visible_snapshot = entry.pending_snapshots.pop_front();
        }
    }

    pub fn publish_with_state(
        &self,
        room_id: &str,
        snapshot: RoomSnapshotView,
        state: &ss_rules::MatchState,
        delay_turns: usize,
        commentary: String,
    ) {
        let eval = evaluate_board_utility(state, ss_rules::Team::White);
        self.publish_turn(room_id, snapshot, delay_turns, commentary, Some(eval));
    }

    pub fn latest_feed(&self, room_id: &str) -> Option<SpectatorRoomFeed> {
        let map = self.inner.lock().unwrap();
        let q = map.get(room_id)?;
        Some(SpectatorRoomFeed {
            room_id: room_id.to_string(),
            anti_sniping_delay_turns: q.delay_turns,
            latest_visible_snapshot: q.visible_snapshot.clone(),
            telemetry_timeline: q.timeline.clone(),
        })
    }

    pub fn active_room_count(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{CreateRoomReq, RoomSnapshotView};
    use crate::room::RoomManager;
    use ss_rules::GameMode;

    #[test]
    fn spectator_anti_sniping_delays_visible_snapshot_and_records_timeline() {
        let mgr = RoomManager::new(None).unwrap();
        let mut req = CreateRoomReq::default();
        req.mode = GameMode::LocalHotSeat;
        req.seed = Some(11);
        let created = mgr.create_room(req).unwrap();
        let hub = SpectatorHub::new();
        let mut snap1: RoomSnapshotView = created.snapshot.clone();
        snap1.seq = 1;
        hub.publish_turn(&created.room_id, snap1, 1, "Break shot".to_string(), Some(0.0));
        let feed1 = hub.latest_feed(&created.room_id).unwrap();
        assert!(feed1.latest_visible_snapshot.is_none());

        let mut snap2 = created.snapshot;
        snap2.seq = 2;
        hub.publish_turn(&created.room_id, snap2, 1, "Cut shot".to_string(), Some(2.5));
        let feed2 = hub.latest_feed(&created.room_id).unwrap();
        assert_eq!(feed2.latest_visible_snapshot.unwrap().seq, 1);
        assert_eq!(feed2.telemetry_timeline.len(), 2);
    }
}
