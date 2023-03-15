use serde::{Deserialize, Serialize};
use ss_math::{HermiteTrajectory, TrajectorySample};

use crate::engine::{ShotTrace, STRIKER_BODY_INDEX, TOTAL_BODIES};

/// Compressed shot replay payload pairing Hermite arc summaries with energy metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactTraceExport {
    pub duration_s: f64,
    pub total_arc_length_cm: f64,
    pub disk_collisions: u32,
    pub rail_collisions: u32,
    pub energy_residual_ergs: f64,
    pub striker_arc: Vec<(f64, f64, f64)>,
    pub pocketed_times: Vec<(u8, u8, f64)>,
}

pub fn export_compact_trace(trace: &ShotTrace) -> CompactTraceExport {
    let mut samples = Vec::with_capacity(trace.frames.len());
    let mut striker_arc = Vec::with_capacity(trace.frames.len());
    for f in &trace.frames {
        if f.positions.len() == TOTAL_BODIES {
            let (active, x, y) = f.positions[STRIKER_BODY_INDEX];
            if active {
                samples.push(TrajectorySample {
                    t_s: f.time_s,
                    x_cm: x,
                    y_cm: y,
                });
                striker_arc.push((f.time_s, x, y));
            }
        }
    }
    let hermite = HermiteTrajectory::from_samples(samples);
    let pocketed_times = trace
        .outcome
        .pocketed_pieces
        .iter()
        .map(|p| (p.piece_id.0, p.pocket_index, p.time_s.to_f64()))
        .collect();

    CompactTraceExport {
        duration_s: trace.stats.duration_s,
        total_arc_length_cm: hermite.total_arc_length_cm(),
        disk_collisions: trace.stats.disk_collisions,
        rail_collisions: trace.stats.rail_collisions,
        energy_residual_ergs: trace.energy.residual_ergs,
        striker_arc,
        pocketed_times,
    }
}
