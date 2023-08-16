use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ss_rules::{CsnDocument, MatchReplayV1};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedMatchSummary {
    pub room_id: String,
    pub rules_label: String,
    pub plies: usize,
    pub final_state_hash: String,
    pub archived_at_step: u64,
    pub csn_text: String,
}

/// Bounded FIFO archive for completed match replays and CSN scorecards, supporting
/// TTL room eviction and top leaderboard queries without unbounded memory growth.
#[derive(Debug, Clone)]
pub struct CompletedMatchArchive {
    max_entries: usize,
    entries: BTreeMap<String, ArchivedMatchSummary>,
    insertion_order: Vec<String>,
}

impl CompletedMatchArchive {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(8),
            entries: BTreeMap::new(),
            insertion_order: Vec::new(),
        }
    }

    pub fn archive_replay(
        &mut self,
        room_id: &str,
        replay: &MatchReplayV1,
        archived_at_step: u64,
    ) -> Result<(), String> {
        replay.verify_chain().map_err(|e| e.to_string())?;
        let csn = CsnDocument::from_replay(&format!("Room {room_id}"), replay).format_text();
        let summary = ArchivedMatchSummary {
            room_id: room_id.to_string(),
            rules_label: replay.profile.label.clone(),
            plies: replay.turns.len(),
            final_state_hash: replay.final_state_hash.clone(),
            archived_at_step,
            csn_text: csn,
        };

        if !self.entries.contains_key(room_id) {
            self.insertion_order.push(room_id.to_string());
        }
        self.entries.insert(room_id.to_string(), summary);

        while self.entries.len() > self.max_entries {
            if let Some(oldest) = self.insertion_order.first().cloned() {
                self.insertion_order.remove(0);
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        Ok(())
    }

    pub fn get(&self, room_id: &str) -> Option<&ArchivedMatchSummary> {
        self.entries.get(room_id)
    }

    pub fn list_recent(&self, limit: usize) -> Vec<&ArchivedMatchSummary> {
        self.insertion_order
            .iter()
            .rev()
            .take(limit)
            .filter_map(|id| self.entries.get(id))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile};

    #[test]
    fn archive_evicts_oldest_entries_beyond_capacity() {
        let mut arch = CompletedMatchArchive::new(8);
        let spec = BoardSpec::icf_standard();
        let st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        for i in 0..10 {
            let r = MatchReplayV1::from_initial_state(&st, vec![]);
            arch.archive_replay(&format!("room-{i}"), &r, i as u64).unwrap();
        }
        assert_eq!(arch.len(), 8);
        assert!(arch.get("room-0").is_none());
        assert!(arch.get("room-9").is_some());
    }
}
