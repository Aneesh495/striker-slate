use serde::{Deserialize, Serialize};

use crate::compare::ScenarioDelta;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramBin {
    pub lo: f64,
    pub hi: f64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OraclePlotSummary {
    pub total_points: usize,
    pub rmse_histogram: Vec<HistogramBin>,
    pub log10_energy_residual_histogram: Vec<HistogramBin>,
}

/// Bins per-scenario RMSE and log10 energy residuals for G02 distribution plots.
pub fn summarize_oracle_distributions(deltas: &[ScenarioDelta]) -> OraclePlotSummary {
    let rmse_edges = [0.0, 0.01, 0.05, 0.25, 1.0, 5.0, 50.0];
    let mut rmse_bins = vec![0_usize; rmse_edges.len()];
    for d in deltas {
        let mut placed = false;
        for (i, w) in rmse_edges.windows(2).enumerate() {
            if d.pos_rmse_cm >= w[0] && d.pos_rmse_cm < w[1] {
                rmse_bins[i] += 1;
                placed = true;
                break;
            }
        }
        if !placed {
            rmse_bins[rmse_edges.len() - 1] += 1;
        }
    }

    let rmse_histogram = rmse_edges
        .windows(2)
        .enumerate()
        .map(|(i, w)| HistogramBin {
            lo: w[0],
            hi: w[1],
            count: rmse_bins[i],
        })
        .collect();

    let e_edges = [-10.0, -8.0, -6.0, -4.0, -2.0, 0.0];
    let mut e_bins = vec![0_usize; e_edges.len() - 1];
    for d in deltas {
        let l = d.phys_energy_residual.abs().max(1e-10).log10();
        for (i, w) in e_edges.windows(2).enumerate() {
            if l >= w[0] && l < w[1] {
                e_bins[i] += 1;
                break;
            }
        }
    }
    let log10_energy_residual_histogram = e_edges
        .windows(2)
        .enumerate()
        .map(|(i, w)| HistogramBin {
            lo: w[0],
            hi: w[1],
            count: e_bins[i],
        })
        .collect();

    OraclePlotSummary {
        total_points: deltas.len(),
        rmse_histogram,
        log10_energy_residual_histogram,
    }
}
