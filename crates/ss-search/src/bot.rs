use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::candidates::{generate_candidates, CandidateFamily};
use crate::optimizer::{optimize_shot_continuous, OptimizationReport};
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BotDifficulty {
    Novice,
    Club,
    Master,
    Grandmaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BotStrategy {
    GeometricBaseline,
    GreedyDeterministic,
    NoiseAwareSearch,
}

/// Public motor-execution noise profile known to the planner (never future RNG draws).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShotNoiseProfile {
    pub sigma_x_cm: f64,
    pub sigma_angle_rad: f64,
    pub sigma_power_frac: f64,
}

impl ShotNoiseProfile {
    pub fn zero() -> Self {
        Self {
            sigma_x_cm: 0.0,
            sigma_angle_rad: 0.0,
            sigma_power_frac: 0.0,
        }
    }

    pub fn for_difficulty(diff: BotDifficulty) -> Self {
        match diff {
            BotDifficulty::Novice => Self {
                sigma_x_cm: 0.25,
                sigma_angle_rad: 0.045,
                sigma_power_frac: 0.09,
            },
            BotDifficulty::Club => Self {
                sigma_x_cm: 0.14,
                sigma_angle_rad: 0.022,
                sigma_power_frac: 0.05,
            },
            BotDifficulty::Master => Self {
                sigma_x_cm: 0.07,
                sigma_angle_rad: 0.011,
                sigma_power_frac: 0.025,
            },
            BotDifficulty::Grandmaster => Self {
                sigma_x_cm: 0.03,
                sigma_angle_rad: 0.005,
                sigma_power_frac: 0.012,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotConfig {
    pub difficulty: BotDifficulty,
    pub strategy: BotStrategy,
    pub noise_profile: ShotNoiseProfile,
    pub max_candidates: usize,
    pub mc_samples: usize,
    pub cem_steps: usize,
}

impl BotConfig {
    pub fn from_difficulty(difficulty: BotDifficulty, strategy: BotStrategy) -> Self {
        let (max_candidates, mc_samples, cem_steps) = match difficulty {
            BotDifficulty::Novice => (12, 2, 0),
            BotDifficulty::Club => (24, 4, 1),
            BotDifficulty::Master => (36, 6, 2),
            BotDifficulty::Grandmaster => (48, 8, 3),
        };
        Self {
            difficulty,
            strategy,
            noise_profile: ShotNoiseProfile::for_difficulty(difficulty),
            max_candidates,
            mc_samples,
            cem_steps,
        }
    }
}

/// Self-contained bot decision emitted strictly from pre-shot public state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotDecision {
    pub intent: ShotIntent,
    pub family: CandidateFamily,
    pub strategy: BotStrategy,
    pub difficulty: BotDifficulty,
    pub pre_state_hash: String,
    pub report: Option<OptimizationReport>,
}

/// Computes a bot shot decision using ONLY the public `MatchState`, `PhysicsConfig`,
/// `BotConfig`, and an independent planner seed (never future execution noise).
pub fn choose_bot_shot(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    bot_cfg: &BotConfig,
    planner_seed: u64,
) -> Option<BotDecision> {
    let pre_hash = state.canonical_hash();
    let candidates = generate_candidates(state, bot_cfg.max_candidates);
    if candidates.is_empty() {
        return None;
    }

    match bot_cfg.strategy {
        BotStrategy::GeometricBaseline => {
            let best = candidates[0].clone();
            Some(BotDecision {
                intent: best.intent,
                family: best.family,
                strategy: bot_cfg.strategy,
                difficulty: bot_cfg.difficulty,
                pre_state_hash: pre_hash,
                report: None,
            })
        }
        BotStrategy::GreedyDeterministic => {
            let actor_team = state.active_team();
            let mut best = candidates[0].clone();
            let mut best_u = f64::NEG_INFINITY;
            for cand in candidates.iter().take(bot_cfg.max_candidates.min(20)) {
                if let Ok(tr) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) {
                    let mut nxt = state.clone();
                    if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                        let u = evaluate_board_utility(&nxt, actor_team);
                        if u > best_u {
                            best_u = u;
                            best = cand.clone();
                        }
                    }
                }
            }
            Some(BotDecision {
                intent: best.intent,
                family: best.family,
                strategy: bot_cfg.strategy,
                difficulty: bot_cfg.difficulty,
                pre_state_hash: pre_hash,
                report: None,
            })
        }
        BotStrategy::NoiseAwareSearch => {
            let (best, report) = optimize_shot_continuous(
                state,
                &candidates,
                physics_cfg,
                &bot_cfg.noise_profile,
                bot_cfg.mc_samples,
                bot_cfg.cem_steps,
                planner_seed,
            )?;
            Some(BotDecision {
                intent: best.intent,
                family: best.family,
                strategy: bot_cfg.strategy,
                difficulty: bot_cfg.difficulty,
                pre_state_hash: pre_hash,
                report: Some(report),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{builtin_puzzles, BoardSpec};

    #[test]
    fn noise_aware_bot_solves_direct_corner_puzzle() {
        let spec = BoardSpec::icf_standard();
        let puzzle = &builtin_puzzles(&spec)[0];
        let mut state = puzzle.into_match_state(spec).unwrap();
        let cfg = PhysicsConfig::default();
        let bot = BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch);
        let dec = choose_bot_shot(&state, &cfg, &bot, 1001).unwrap();
        let tr = simulate_shot(&state, &dec.intent, &cfg, NoiseSample::zero()).unwrap();
        state.apply_shot_outcome(&dec.intent, &tr.outcome).unwrap();
        let (solved, reason) = ss_rules::evaluate_puzzle_outcome(puzzle, &puzzle.into_match_state(BoardSpec::icf_standard()).unwrap(), &state, 1);
        assert!(solved, "puzzle not solved: {reason}");
    }
}
