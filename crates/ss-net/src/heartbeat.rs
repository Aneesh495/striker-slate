use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ss_rules::Seat;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientHeartbeat {
    pub seat: Seat,
    pub last_seen_ms: u64,
    pub rtt_ms: f64,
}

/// Tracks per-room seated client liveness and smooth EWMA round-trip latency
/// for timeout eviction and multiplayer health diagnostics.
#[derive(Debug, Default, Clone)]
pub struct SessionHeartbeatRegistry {
    sessions: HashMap<(String, Seat), ClientHeartbeat>,
}

impl SessionHeartbeatRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_ping(&mut self, room_id: &str, seat: Seat, now_ms: u64, observed_rtt_ms: f64) {
        let key = (room_id.to_string(), seat);
        let rtt = observed_rtt_ms.clamp(0.0, 30_000.0);
        self.sessions
            .entry(key)
            .and_modify(|e| {
                e.last_seen_ms = now_ms;
                e.rtt_ms = 0.75 * e.rtt_ms + 0.25 * rtt;
            })
            .or_insert(ClientHeartbeat {
                seat,
                last_seen_ms: now_ms,
                rtt_ms: rtt,
            });
    }

    pub fn stale_seats(&self, room_id: &str, now_ms: u64, timeout_ms: u64) -> Vec<Seat> {
        self.sessions
            .iter()
            .filter(|((r, _), hb)| r == room_id && now_ms.saturating_sub(hb.last_seen_ms) > timeout_ms)
            .map(|(_, hb)| hb.seat)
            .collect()
    }

    pub fn room_mean_rtt_ms(&self, room_id: &str) -> Option<f64> {
        let vals: Vec<f64> = self
            .sessions
            .iter()
            .filter(|((r, _), _)| r == room_id)
            .map(|(_, hb)| hb.rtt_ms)
            .collect();
        if vals.is_empty() {
            None
        } else {
            Some(vals.iter().sum::<f64>() / vals.len() as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_registry_identifies_stale_seats_and_tracks_ewma_rtt() {
        let mut reg = SessionHeartbeatRegistry::new();
        reg.record_ping("r1", Seat::South, 1000, 20.0);
        reg.record_ping("r1", Seat::South, 2000, 28.0);
        reg.record_ping("r1", Seat::North, 1000, 40.0);

        let stale = reg.stale_seats("r1", 5000, 3500);
        assert_eq!(stale, vec![Seat::North]);
        assert!(reg.room_mean_rtt_ms("r1").unwrap() > 25.0);
    }
}
