use serde::{Deserialize, Serialize};

use crate::protocol::{PieceView, RoomSnapshotView, ShotFrameView};

/// Compact quantized pose frame (`0.01 cm` integer grid) for low-bandwidth WebSocket streaming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactFramePacket {
    pub time_ms: u32,
    /// `[active_mask_u32, (idx, x_mm_tenths, y_mm_tenths)...]` for active disks only.
    pub quantized_bodies: Vec<(u8, i32, i32)>,
}

/// Incremental turn-to-turn state patch avoiding resending unchanged board pieces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDeltaPacket {
    pub room_id: String,
    pub from_seq: u64,
    pub to_seq: u64,
    pub changed_pieces: Vec<PieceView>,
    pub quantized_frames: Vec<CompactFramePacket>,
    pub state_hash: String,
}

pub fn quantize_frames(frames: &[ShotFrameView]) -> Vec<CompactFramePacket> {
    frames
        .iter()
        .map(|f| {
            let mut qb = Vec::new();
            for (idx, &(active, x_cm, y_cm)) in f.bodies.iter().enumerate() {
                if active {
                    qb.push((
                        idx as u8,
                        (x_cm * 100.0).round() as i32,
                        (y_cm * 100.0).round() as i32,
                    ));
                }
            }
            CompactFramePacket {
                time_ms: (f.time_s * 1000.0).round().max(0.0) as u32,
                quantized_bodies: qb,
            }
        })
        .collect()
}

pub fn dequantize_frames(packets: &[CompactFramePacket], total_bodies: usize) -> Vec<ShotFrameView> {
    packets
        .iter()
        .map(|pk| {
            let mut bodies = vec![(false, 0.0, 0.0); total_bodies];
            for &(idx, qx, qy) in &pk.quantized_bodies {
                if (idx as usize) < total_bodies {
                    bodies[idx as usize] = (true, qx as f64 / 100.0, qy as f64 / 100.0);
                }
            }
            ShotFrameView {
                time_s: pk.time_ms as f64 / 1000.0,
                bodies,
            }
        })
        .collect()
}

pub fn compute_snapshot_delta(prev: &RoomSnapshotView, next: &RoomSnapshotView) -> SnapshotDeltaPacket {
    let mut changed = Vec::new();
    for p_next in &next.pieces {
        let same = prev.pieces.iter().any(|p_prev| {
            p_prev.id == p_next.id
                && p_prev.on_board == p_next.on_board
                && (p_prev.x_cm - p_next.x_cm).abs() < 1e-4
                && (p_prev.y_cm - p_next.y_cm).abs() < 1e-4
        });
        if !same {
            changed.push(p_next.clone());
        }
    }
    SnapshotDeltaPacket {
        room_id: next.room_id.clone(),
        from_seq: prev.seq,
        to_seq: next.seq,
        changed_pieces: changed,
        quantized_frames: quantize_frames(&next.last_frames),
        state_hash: next.state_hash.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_quantization_round_trips_within_hundredth_millimeter() {
        let frames = vec![ShotFrameView {
            time_s: 0.125,
            bodies: vec![(true, 12.345, -25.26), (false, 0.0, 0.0)],
        }];
        let q = quantize_frames(&frames);
        let dq = dequantize_frames(&q, 2);
        assert_eq!(dq[0].bodies[0].0, true);
        assert!((dq[0].bodies[0].1 - 12.35).abs() < 0.01);
        assert!(!dq[0].bodies[1].0);
    }
}
