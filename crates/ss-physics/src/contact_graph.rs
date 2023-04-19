use serde::{Deserialize, Serialize};

/// Directed collision shockwave event recorded during shot simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContactEdge {
    pub seq: usize,
    pub time_s: f64,
    pub body_a: usize,
    pub body_b: usize,
    pub normal_impulse: f64,
    pub contact_pos_cm: (f64, f64),
}

/// Summary of collision wave propagation across a Carrom rack or carom chain.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContactWaveGraph {
    pub edges: Vec<ContactEdge>,
    pub total_impulse_transferred: f64,
    pub peak_impulse: f64,
    pub distinct_bodies_touched: usize,
}

impl ContactWaveGraph {
    pub fn from_edges(edges: Vec<ContactEdge>) -> Self {
        let mut touched = std::collections::HashSet::new();
        let mut total = 0.0;
        let mut peak = 0.0_f64;
        for e in &edges {
            touched.insert(e.body_a);
            touched.insert(e.body_b);
            total += e.normal_impulse;
            peak = peak.max(e.normal_impulse);
        }
        Self {
            edges,
            total_impulse_transferred: total,
            peak_impulse: peak,
            distinct_bodies_touched: touched.len(),
        }
    }
}
