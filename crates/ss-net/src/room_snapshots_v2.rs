use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::protocol::RoomSnapshotView;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewindDiffSummary {
    pub from_seq: u64,
    pub to_seq: u64,
    pub pieces_moved: usize,
    pub pieces_pocketed: usize,
    pub score_delta: [i32; 2],
}

/// Bounded ring buffer retaining full historical `RoomSnapshotView` keyframes so
/// UI clients and spectators can scrub backward across earlier plies without resending traces.
#[derive(Debug, Clone)]
pub struct RoomSnapshotTimeline {
    max_keyframes: usize,
    frames: VecDeque<RoomSnapshotView>,
}

impl RoomSnapshotTimeline {
    pub fn new(max_keyframes: usize) -> Self {
        Self {
            max_keyframes: max_keyframes.max(4),
            frames: VecDeque::new(),
        }
    }

    pub fn push(&mut self, snap: RoomSnapshotView) {
        if self.frames.back().map_or(false, |b| b.seq == snap.seq) {
            return;
        }
        self.frames.push_back(snap);
        while self.frames.len() > self.max_keyframes {
            self.frames.pop_front();
        }
    }

    pub fn get_by_seq(&self, seq: u64) -> Option<&RoomSnapshotView> {
        self.frames.iter().find(|s| s.seq == seq)
    }

    pub fn latest(&self) -> Option<&RoomSnapshotView> {
        self.frames.back()
    }

    pub fn diff_sequences(&self, seq_a: u64, seq_b: u64) -> Option<RewindDiffSummary> {
        let a = self.get_by_seq(seq_a)?;
        let b = self.get_by_seq(seq_b)?;
        let mut moved = 0usize;
        let mut pocketed = 0usize;

        for (pa, pb) in a.pieces.iter().zip(b.pieces.iter()) {
            if pa.on_board && !pb.on_board {
                pocketed += 1;
            } else if pa.on_board
                && pb.on_board
                && ((pa.x_cm - pb.x_cm).hypot(pa.y_cm - pb.y_cm) > 0.05)
            {
                moved += 1;
            }
        }

        Some(RewindDiffSummary {
            from_seq: seq_a,
            to_seq: seq_b,
            pieces_moved: moved,
            pieces_pocketed: pocketed,
            score_delta: [
                b.scores[0] as i32 - a.scores[0] as i32,
                b.scores[1] as i32 - a.scores[1] as i32,
            ],
        })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::CreateRoomReq;
    use crate::room::RoomManager;

    #[test]
    fn snapshot_timeline_retains_keyframes_and_diffs_changes() {
        let mgr = RoomManager::new(None).unwrap();
        let created = mgr.create_room(CreateRoomReq::default()).unwrap();
        let mut tl = RoomSnapshotTimeline::new(16);
        let mut s0 = created.snapshot.clone();
        s0.seq = 0;
        let mut s1 = created.snapshot;
        s1.seq = 1;
        s1.pieces[0].on_board = false;
        s1.scores = [1, 0];

        tl.push(s0);
        tl.push(s1);
        assert_eq!(tl.len(), 2);
        let d = tl.diff_sequences(0, 1).unwrap();
        assert_eq!(d.pieces_pocketed, 1);
        assert_eq!(d.score_delta, [1, 0]);
    }
}
