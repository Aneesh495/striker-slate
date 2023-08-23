use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

use crate::engine::{simulate_shot, PhysicsConfig};
use crate::surface::SurfaceProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakScatterMetrics {
    pub profile_label: String,
    pub break_speed_cm_s: f64,
    pub coins_scattered_outside_center_ring: usize,
    pub pocketed_on_break: usize,
    pub mean_nearest_neighbor_cm: f64,
    pub quadrant_entropy: f64,
    pub total_coin_contacts: u32,
}

/// Evaluates opening-break rack dispersion physics across surface profiles, quantifying
/// radial breakout, nearest-neighbor spacing, and quadrant Shannon entropy.
pub fn evaluate_break_dispersion(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    s_cm: f64,
    angle_rad: f64,
    speed_cm_s: f64,
) -> Result<BreakScatterMetrics, String> {
    let st = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .map_err(|e| e.to_string())?;
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surface.clone();
    let intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::from_f64(s_cm),
        aim_angle_rad: Fixed::wrap_angle(Fixed::from_f64(angle_rad)),
        power_speed_cm_s: Fixed::from_f64(speed_cm_s),
        claim_queen: false,
    };
    let sim = simulate_shot(&st, &intent, &cfg, NoiseSample::zero()).map_err(|e| e.to_string())?;

    let active: Vec<(f64, f64)> = sim
        .outcome
        .final_positions
        .iter()
        .filter(|(_, on_b, _)| *on_b)
        .map(|(_, _, p)| p.to_f64_pair())
        .collect();

    let outside_center = active.iter().filter(|&&(x, y)| x.hypot(y) > 8.5).count();
    let mut nn_sum = 0.0_f64;
    let mut quad_counts = [0usize; 4];

    for (i, &(x, y)) in active.iter().enumerate() {
        let q = match (x >= 0.0, y >= 0.0) {
            (true, true) => 0,
            (false, true) => 1,
            (false, false) => 2,
            (true, false) => 3,
        };
        quad_counts[q] += 1;
        let mut min_d = f64::INFINITY;
        for (j, &(ox, oy)) in active.iter().enumerate() {
            if i != j {
                min_d = min_d.min((x - ox).hypot(y - oy));
            }
        }
        if min_d.is_finite() {
            nn_sum += min_d;
        }
    }

    let total_q = active.len().max(1) as f64;
    let entropy: f64 = quad_counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / total_q;
            -p * p.ln()
        })
        .sum();

    Ok(BreakScatterMetrics {
        profile_label: surface.label.clone(),
        break_speed_cm_s: speed_cm_s,
        coins_scattered_outside_center_ring: outside_center,
        pocketed_on_break: sim.outcome.pocketed_pieces.len(),
        mean_nearest_neighbor_cm: nn_sum / active.len().max(1) as f64,
        quadrant_entropy: entropy,
        total_coin_contacts: sim.outcome.contact_summary.total_coin_contacts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_speed_break_creates_multi_quadrant_dispersion() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let rep = evaluate_break_dispersion(&spec, &surf, 2.0, 1.54, 340.0).unwrap();
        assert!(rep.coins_scattered_outside_center_ring >= 10);
        assert!(rep.quadrant_entropy > 1.0);
        assert!(rep.total_coin_contacts >= 15);
    }
}
