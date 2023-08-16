use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;

use crate::candidates::{CandidateFamily, ShotCandidate};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalBasinCluster {
    pub cluster_id: usize,
    pub family: CandidateFamily,
    pub centroid_s_cm: f64,
    pub centroid_angle_rad: f64,
    pub centroid_speed_cm_s: f64,
    pub member_count: usize,
    pub representative: ShotCandidate,
}

/// Groups geometric `ShotCandidate` vectors in normalized `(baseline_s, aim_angle, speed)`
/// space using deterministic k-means clustering so planners preserve multimodal diversity
/// (e.g., direct pocket vs rail-bank alternative vs cluster split).
pub fn cluster_multimodal_shot_basins(
    candidates: &[ShotCandidate],
    k_clusters: usize,
    seed: u64,
) -> Vec<TacticalBasinCluster> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let k = k_clusters.max(1).min(candidates.len());

    let feat = |c: &ShotCandidate| -> [f64; 3] {
        [
            c.intent.baseline_s_cm.to_f64() / 23.5,
            c.intent.aim_angle_rad.to_f64() / std::f64::consts::PI,
            c.intent.power_speed_cm_s.to_f64() / 400.0,
        ]
    };

    // Deterministic spread-out centroid initialization
    let mut rng = ChaCha8Rng::from_seed(seed);
    let first_idx = (rng.next_u64() as usize) % candidates.len();
    let mut centers = vec![feat(&candidates[first_idx])];

    while centers.len() < k {
        let mut best_idx = 0;
        let mut best_d2 = -1.0_f64;
        for (i, c) in candidates.iter().enumerate() {
            let f = feat(c);
            let min_d2 = centers
                .iter()
                .map(|ctr| {
                    (f[0] - ctr[0]).powi(2) + (f[1] - ctr[1]).powi(2) + (f[2] - ctr[2]).powi(2)
                })
                .fold(f64::INFINITY, f64::min);
            if min_d2 > best_d2 {
                best_d2 = min_d2;
                best_idx = i;
            }
        }
        centers.push(feat(&candidates[best_idx]));
    }

    let mut assignments = vec![0usize; candidates.len()];
    for _ in 0..8 {
        for (i, c) in candidates.iter().enumerate() {
            let f = feat(c);
            let mut best_c = 0;
            let mut best_d2 = f64::INFINITY;
            for (ci, ctr) in centers.iter().enumerate() {
                let d2 =
                    (f[0] - ctr[0]).powi(2) + (f[1] - ctr[1]).powi(2) + (f[2] - ctr[2]).powi(2);
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_c = ci;
                }
            }
            assignments[i] = best_c;
        }

        let mut sums = vec![[0.0_f64; 3]; k];
        let mut counts = vec![0usize; k];
        for (i, c) in candidates.iter().enumerate() {
            let ci = assignments[i];
            let f = feat(c);
            sums[ci][0] += f[0];
            sums[ci][1] += f[1];
            sums[ci][2] += f[2];
            counts[ci] += 1;
        }
        for ci in 0..k {
            if counts[ci] > 0 {
                centers[ci][0] = sums[ci][0] / counts[ci] as f64;
                centers[ci][1] = sums[ci][1] / counts[ci] as f64;
                centers[ci][2] = sums[ci][2] / counts[ci] as f64;
            }
        }
    }

    let mut basins = Vec::new();
    for ci in 0..k {
        let members: Vec<&ShotCandidate> = candidates
            .iter()
            .enumerate()
            .filter(|(i, _)| assignments[*i] == ci)
            .map(|(_, c)| c)
            .collect();
        if members.is_empty() {
            continue;
        }
        let best_rep = (*members
            .iter()
            .max_by(|a, b| a.heuristic_prior.total_cmp(&b.heuristic_prior))
            .unwrap())
        .clone();
        let n = members.len() as f64;
        basins.push(TacticalBasinCluster {
            cluster_id: ci,
            family: best_rep.family,
            centroid_s_cm: members.iter().map(|m| m.intent.baseline_s_cm.to_f64()).sum::<f64>() / n,
            centroid_angle_rad: members.iter().map(|m| m.intent.aim_angle_rad.to_f64()).sum::<f64>() / n,
            centroid_speed_cm_s: members.iter().map(|m| m.intent.power_speed_cm_s.to_f64()).sum::<f64>() / n,
            member_count: members.len(),
            representative: best_rep,
        });
    }
    basins.sort_by(|a, b| {
        b.representative
            .heuristic_prior
            .total_cmp(&a.representative.heuristic_prior)
    });
    basins
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::generate_candidates;
    use ss_rules::{standard_icf_rack, BoardSpec, GameMode, MatchPhase, MatchState, RulesProfile, Seat};

    #[test]
    fn basin_clusterer_preserves_distinct_shot_modes() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec.clone(),
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.phase = MatchPhase::NormalPlay;
        st.board = standard_icf_rack(&spec, Seat::South);
        let cands = generate_candidates(&st, 24);
        let clusters = cluster_multimodal_shot_basins(&cands, 4, 42);
        assert!(!clusters.is_empty());
        assert!(clusters.len() <= 4);
    }
}
