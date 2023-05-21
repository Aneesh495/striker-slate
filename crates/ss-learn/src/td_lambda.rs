use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, PieceColor, Team};
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};

#[derive(Debug, Clone)]
pub struct SelfPlayStep {
    pub state: MatchState,
    pub actor: Team,
    pub chosen_idx: usize,
    pub action_prob: f32,
    pub value_pred: f32,
    pub reward: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfPlayEpisodeSummary {
    pub plies: usize,
    pub winner: Option<Team>,
    pub total_white_reward: f32,
    pub total_black_reward: f32,
}

/// Computes Generalized Advantage Estimation (GAE-lambda) targets and returns
/// from a self-play trajectory sequence.
pub fn compute_gae_advantages(
    steps: &[SelfPlayStep],
    gamma: f32,
    lambda: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = steps.len();
    let mut advantages = vec![0.0_f32; n];
    let mut returns = vec![0.0_f32; n];
    let mut gae = 0.0_f32;

    for t in (0..n).rev() {
        let next_v = if t + 1 < n {
            if steps[t + 1].actor == steps[t].actor {
                steps[t + 1].value_pred
            } else {
                -steps[t + 1].value_pred
            }
        } else {
            0.0
        };
        let delta = steps[t].reward + gamma * next_v - steps[t].value_pred;
        let same_sign = if t + 1 < n && steps[t + 1].actor != steps[t].actor {
            -1.0
        } else {
            1.0
        };
        gae = delta + gamma * lambda * same_sign * gae;
        advantages[t] = gae;
        returns[t] = (gae + steps[t].value_pred).clamp(-1.0, 1.0);
    }
    (advantages, returns)
}

/// Runs a stochastic self-play episode with Boltzmann policy exploration under motor noise.
pub fn run_self_play_episode(
    initial: &MatchState,
    net: &PolicyValueNet,
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    temperature: f32,
    max_plies: usize,
    seed: u64,
) -> (Vec<SelfPlayStep>, SelfPlayEpisodeSummary) {
    let mut state = initial.clone();
    let mut rng = ChaCha8Rng::from_seed(seed);
    let mut steps = Vec::new();
    let mut w_rew = 0.0_f32;
    let mut b_rew = 0.0_f32;

    for _ in 0..max_plies {
        if matches!(
            state.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        ) {
            break;
        }
        let actor = state.active_team();
        let cands = generate_candidates(&state, 12);
        if cands.is_empty() {
            break;
        }
        let sf = extract_state_features(&state, &physics_cfg.surface, noise);
        let cfs: Vec<_> = cands
            .iter()
            .map(|c| extract_candidate_features(&state, c))
            .collect();
        let cache = net.forward(&sf, &cfs);
        let scaled_logits: Vec<f32> = cache
            .logits
            .iter()
            .map(|&l| l / temperature.max(0.1))
            .collect();
        let probs = softmax(&scaled_logits);

        // Sample action proportionally
        let u = rng.next_f64() as f32;
        let mut cum = 0.0_f32;
        let mut chosen = probs.len() - 1;
        for (idx, &p) in probs.iter().enumerate() {
            cum += p;
            if u <= cum {
                chosen = idx;
                break;
            }
        }

        let own_before = state.board.count_on_board(actor.piece_color()) as f32;
        let ns = NoiseSample::sample(
            &mut rng,
            noise.sigma_x_cm,
            noise.sigma_angle_rad,
            noise.sigma_power_frac,
        );
        let intent = cands[chosen].intent.clone();
        let reward = if let Ok(tr) = simulate_shot(&state, &intent, physics_cfg, ns) {
            if state.apply_shot_outcome(&intent, &tr.outcome).is_err() {
                -0.2
            } else {
                let own_after = state.board.count_on_board(actor.piece_color()) as f32;
                let mut r = (own_before - own_after) * 0.12;
                if tr.outcome.striker_pocketed.is_some() {
                    r -= 0.18;
                }
                if let MatchPhase::BoardComplete { winner, .. } = state.phase {
                    r += if winner == actor { 0.85 } else { -0.85 };
                }
                r
            }
        } else {
            -0.2
        };

        if actor == Team::White {
            w_rew += reward;
        } else {
            b_rew += reward;
        }

        steps.push(SelfPlayStep {
            state: state.clone(),
            actor,
            chosen_idx: chosen,
            action_prob: probs[chosen],
            value_pred: cache.value,
            reward,
        });
    }

    let winner = match state.phase {
        MatchPhase::BoardComplete { winner, .. } | MatchPhase::MatchComplete { winner, .. } => {
            Some(winner)
        }
        _ => {
            let wl = state.board.count_on_board(PieceColor::White);
            let bl = state.board.count_on_board(PieceColor::Black);
            if wl < bl {
                Some(Team::White)
            } else if bl < wl {
                Some(Team::Black)
            } else {
                None
            }
        }
    };

    let summary = SelfPlayEpisodeSummary {
        plies: steps.len(),
        winner,
        total_white_reward: w_rew,
        total_black_reward: b_rew,
    };
    (steps, summary)
}
