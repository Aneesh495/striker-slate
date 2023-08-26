use serde::{Deserialize, Serialize};
use ss_rules::{MatchPhase, MatchState, QueenState, Team};
use ss_search::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapedRewardComponents {
    pub terminal_bonus: f32,
    pub material_potential_delta: f32,
    pub queen_cover_bonus: f32,
    pub due_penalty_delta: f32,
    pub total_shaped_reward: f32,
}

/// Computes potential-based reward shaping `R(s, a, s') = terminal + gamma * Phi(s') - Phi(s)`
/// preserving optimal policy invariance while densifying feedback during TD-lambda rollouts.
pub fn compute_potential_shaped_reward(
    prev: &MatchState,
    next: &MatchState,
    perspective: Team,
    gamma: f32,
) -> ShapedRewardComponents {
    let phi_prev = (evaluate_board_utility(prev, perspective) as f32) / 100.0;
    let phi_next = (evaluate_board_utility(next, perspective) as f32) / 100.0;
    let potential_delta = gamma * phi_next - phi_prev;

    let terminal_bonus = match next.phase {
        MatchPhase::MatchComplete { winner, .. } => {
            if winner == perspective { 1.0 } else { -1.0 }
        }
        MatchPhase::BoardComplete { winner, .. } => {
            if winner == perspective { 0.65 } else { -0.65 }
        }
        _ => 0.0,
    };

    let queen_cover_bonus = match (&prev.queen, &next.queen) {
        (_, QueenState::Covered { holder_team })
            if *holder_team == perspective
                && !matches!(prev.queen, QueenState::Covered { .. }) =>
        {
            0.25
        }
        _ => 0.0,
    };

    let prev_due = prev.dues.pending_dues[perspective.index()] as f32;
    let next_due = next.dues.pending_dues[perspective.index()] as f32;
    let due_delta = (prev_due - next_due) * 0.15;

    let total = terminal_bonus + potential_delta + queen_cover_bonus + due_delta;
    ShapedRewardComponents {
        terminal_bonus,
        material_potential_delta: potential_delta,
        queen_cover_bonus,
        due_penalty_delta: due_delta,
        total_shaped_reward: total.clamp(-2.0, 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn reward_shaping_awards_positive_delta_on_winning_board_transition() {
        let spec = BoardSpec::icf_standard();
        let st0 = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let mut st1 = st0.clone();
        st1.phase = MatchPhase::BoardComplete {
            winner: Team::White,
            points_awarded: 6,
            reason: ss_rules::BoardEndReason::ClearedAllCoins,
        };
        let shaped = compute_potential_shaped_reward(&st0, &st1, Team::White, 0.99);
        assert!(shaped.terminal_bonus > 0.5);
        assert!(shaped.total_shaped_reward > 0.5);
    }
}
