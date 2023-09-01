use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_rules::{BoardSpec, GameMode, MatchState, PieceId, RulesProfile, Seat, ShotIntent, RULES_SCHEMA_VERSION};

use crate::engine::{simulate_shot, PhysicsConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakEnergyPartition {
    pub initial_striker_ke_ergs: f64,
    pub total_friction_work_ergs: f64,
    pub collision_inelastic_loss_ergs: f64,
    pub energy_balance_residual_ergs: f64,
    pub coins_moved_count: usize,
    pub queen_displacement_cm: f64,
    pub inner_ring_mean_displacement_cm: f64,
}

/// Evaluates how kinetic energy from an opening break disperses radially into Queen
/// and center ring displacement versus inelastic/frictional losses.
pub fn analyze_break_energy_partition(
    spec: &BoardSpec,
    s_cm: f64,
    angle_rad: f64,
    speed_cm_s: f64,
    cfg: &PhysicsConfig,
) -> Result<BreakEnergyPartition, String> {
    let st = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .map_err(|e| e.to_string())?;

    let intent = ShotIntent {
        schema_version: RULES_SCHEMA_VERSION,
        seat: Seat::South,
        baseline_s_cm: Fixed::from_f64(s_cm),
        aim_angle_rad: Fixed::wrap_angle(Fixed::from_f64(angle_rad)),
        power_speed_cm_s: Fixed::from_f64(speed_cm_s),
        claim_queen: false,
    };

    let sim = simulate_shot(&st, &intent, cfg, NoiseSample::zero()).map_err(|e| e.to_string())?;

    let mut moved = 0usize;
    let mut inner_disp_sum = 0.0_f64;
    let mut inner_cnt = 0usize;
    let mut queen_disp = 0.0_f64;

    for (idx, (_, on_b, f_pos)) in sim.outcome.final_positions.iter().enumerate() {
        let orig = st.board.pieces[idx].pos;
        let disp = if *on_b {
            f_pos.dist(orig).to_f64()
        } else {
            37.0
        };
        if disp > 0.2 {
            moved += 1;
        }
        if idx == PieceId::QUEEN.0 as usize {
            queen_disp = disp;
        } else if orig.x.to_f64().hypot(orig.y.to_f64()) < 4.5 {
            inner_disp_sum += disp;
            inner_cnt += 1;
        }
    }

    Ok(BreakEnergyPartition {
        initial_striker_ke_ergs: sim.energy.initial_ke_ergs,
        total_friction_work_ergs: sim.energy.friction_work_ergs,
        collision_inelastic_loss_ergs: sim.energy.collision_dissipation_ergs,
        energy_balance_residual_ergs: sim.energy.residual_ergs,
        coins_moved_count: moved,
        queen_displacement_cm: queen_disp,
        inner_ring_mean_displacement_cm: inner_disp_sum / inner_cnt.max(1) as f64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_energy_partition_distributes_momentum_into_queen_and_inner_ring() {
        let spec = BoardSpec::icf_standard();
        let cfg = PhysicsConfig::default();
        let part = analyze_break_energy_partition(&spec, 2.5, 1.50, 340.0, &cfg).unwrap();
        assert!(part.coins_moved_count >= 12);
        assert!(part.inner_ring_mean_displacement_cm > 5.0);
        assert!(part.energy_balance_residual_ergs.abs() < 250.0);
    }
}
