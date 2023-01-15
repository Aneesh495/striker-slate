use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ss_rules::{MatchReplayV1, ReplayTurnV1};

use crate::protocol::NetError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub turn: ReplayTurnV1,
}

/// Crash-safe write-ahead replay journal using atomic snapshot rename and line-delimited
/// turn appending with partial-tail truncation tolerance.
#[derive(Debug, Clone)]
pub struct MatchJournal {
    dir: PathBuf,
}

impl MatchJournal {
    pub fn open(dir: &Path) -> Result<Self, NetError> {
        fs::create_dir_all(dir).map_err(|e| NetError::JournalIo(e.to_string()))?;
        Ok(Self {
            dir: dir.to_path_buf(),
        })
    }

    pub fn append_turn(&self, room_id: &str, entry: &JournalEntry) -> Result<(), NetError> {
        let log_path = self.dir.join(format!("{room_id}.turns.jsonl"));
        let mut line = serde_json::to_string(entry).map_err(|e| NetError::JournalIo(e.to_string()))?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| NetError::JournalIo(e.to_string()))?;
        file.write_all(line.as_bytes())
            .map_err(|e| NetError::JournalIo(e.to_string()))?;
        file.sync_data()
            .map_err(|e| NetError::JournalIo(e.to_string()))?;
        Ok(())
    }

    /// Writes full replay snapshot atomically via `*.tmp -> sync_all -> rename`
    /// so a mid-write crash never corrupts the committed replay file.
    pub fn write_replay_atomic(&self, room_id: &str, replay: &MatchReplayV1) -> Result<PathBuf, NetError> {
        let final_path = self.dir.join(format!("{room_id}.replay.json"));
        let tmp_path = self.dir.join(format!("{room_id}.replay.json.tmp"));
        let bytes = serde_json::to_vec_pretty(replay)
            .map_err(|e| NetError::JournalIo(e.to_string()))?;
        {
            let mut f = File::create(&tmp_path).map_err(|e| NetError::JournalIo(e.to_string()))?;
            f.write_all(&bytes)
                .map_err(|e| NetError::JournalIo(e.to_string()))?;
            f.sync_all()
                .map_err(|e| NetError::JournalIo(e.to_string()))?;
        }
        fs::rename(&tmp_path, &final_path).map_err(|e| NetError::JournalIo(e.to_string()))?;
        Ok(final_path)
    }

    /// Recovers committed turns from disk, safely discarding a truncated trailing line
    /// left behind by a simulated or real mid-write power loss.
    pub fn load_turns_resilient(&self, room_id: &str) -> Result<Vec<JournalEntry>, NetError> {
        let log_path = self.dir.join(format!("{room_id}.turns.jsonl"));
        if !log_path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&log_path).map_err(|e| NetError::JournalIo(e.to_string()))?;
        let reader = BufReader::new(file);
        let mut out = Vec::new();
        for (idx, line_res) in reader.lines().enumerate() {
            match line_res {
                Ok(line) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<JournalEntry>(trimmed) {
                        Ok(entry) => out.push(entry),
                        Err(_) => {
                            // Truncated partial write on tail line: stop cleanly here
                            let _ = idx;
                            break;
                        }
                    }
                }
                Err(_) => break,
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::{Fixed, Vec2Fx};
    use ss_rules::{
        ContactSummary, PhysicsShotOutcome, PieceId, Seat, ShotIntent, RULES_SCHEMA_VERSION,
    };

    #[test]
    fn journal_recovers_cleanly_after_truncated_tail_write() {
        let dir = std::env::temp_dir().join(format!("ss_journal_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let journal = MatchJournal::open(&dir).unwrap();

        let entry = JournalEntry {
            seq: 1,
            turn: ReplayTurnV1 {
                ply: 0,
                intent: ShotIntent {
                    schema_version: RULES_SCHEMA_VERSION,
                    seat: Seat::South,
                    baseline_s_cm: Fixed::ZERO,
                    aim_angle_rad: Fixed::FRAC_PI_2,
                    power_speed_cm_s: Fixed::from_f64(200.0),
                    claim_queen: false,
                },
                outcome: PhysicsShotOutcome {
                    schema_version: RULES_SCHEMA_VERSION,
                    final_positions: [(PieceId(0), true, Vec2Fx::ZERO); 19],
                    pocketed_pieces: vec![],
                    striker_pocketed: None,
                    contact_summary: ContactSummary {
                        first_coin_hit: None,
                        total_coin_contacts: 0,
                        total_rail_contacts: 0,
                        max_speed_cm_s: Fixed::from_f64(200.0),
                        pack_disturbed: false,
                    },
                    trace_hash: "abc".to_string(),
                },
                pre_state_hash: "h0".to_string(),
                post_state_hash: "h1".to_string(),
                audit_events: vec![],
            },
        };
        journal.append_turn("room1", &entry).unwrap();

        // Simulate crash mid-write on second line
        let log_path = dir.join("room1.turns.jsonl");
        let mut f = OpenOptions::new().append(true).open(&log_path).unwrap();
        f.write_all(b"{\"seq\":2,\"turn\":{\"ply\":1,\"intent\":TRUNCATED").unwrap();

        let loaded = journal.load_turns_resilient("room1").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].seq, 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
