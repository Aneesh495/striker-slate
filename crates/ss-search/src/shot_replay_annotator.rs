use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchReplayV1, MatchState, ShotIntent};

use crate::bot::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotQualityGrade {
    Best,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotatedTurn {
    pub ply: usize,
    pub seat_label: String,
    pub played_intent: ShotIntent,
    pub best_bot_intent: ShotIntent,
    pub played_utility: f64,
    pub optimal_utility: f64,
    pub utility_loss: f64,
    pub grade: ShotQualityGrade,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayAnnotationReport {
    pub total_turns: usize,
    pub mean_utility_loss: f64,
    pub best_count: usize,
    pub inaccuracy_count: usize,
    pub blunder_count: usize,
    pub turns: Vec<AnnotatedTurn>,
}

/// Grades every recorded shot in a `MatchReplayV1` against deterministic Master search,
/// measuring utility loss in board-utility units.
pub fn annotate_replay_turns(
    replay: &MatchReplayV1,
    physics_cfg: &PhysicsConfig,
    max_turns: usize,
) -> Result<ReplayAnnotationReport, String> {
    let mut state = MatchState::new(
        replay.mode,
        replay.spec.clone(),
        replay.profile.clone(),
    )
    .map_err(|e| e.to_string())?;
    state.board = replay.initial_board.clone();
    state.active_seat = replay.initial_seat;
    state.queen = replay.initial_queen.clone();
    state.phase = replay.initial_phase.clone();

    let bot_cfg = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);
    let mut annotated = Vec::new();
    let mut loss_sum = 0.0;
    let mut best_count = 0usize;
    let mut inaccuracy_count = 0usize;
    let mut blunder_count = 0usize;

    for (idx, turn) in replay.turns.iter().take(max_turns).enumerate() {
        let persp = turn.intent.seat.team();
        let best_dec = choose_bot_shot(&state, physics_cfg, &bot_cfg, 1000 + idx as u64);

        let opt_util = if let Some(ref dec) = best_dec {
            let mut st_opt = state.clone();
            if let Ok(sim) = simulate_shot(&st_opt, &dec.intent, physics_cfg, NoiseSample::zero()) {
                let _ = st_opt.apply_shot_outcome(&dec.intent, &sim.outcome);
                evaluate_board_utility(&st_opt, persp)
            } else {
                evaluate_board_utility(&state, persp)
            }
        } else {
            evaluate_board_utility(&state, persp)
        };

        let _tr = state
            .apply_shot_outcome(&turn.intent, &turn.outcome)
            .map_err(|e| e.to_string())?;
        let played_util = evaluate_board_utility(&state, persp);
        let loss = (opt_util - played_util).max(0.0);

        let grade = if loss < 0.75 {
            best_count += 1;
            ShotQualityGrade::Best
        } else if loss < 2.5 {
            ShotQualityGrade::Good
        } else if loss < 5.5 {
            inaccuracy_count += 1;
            ShotQualityGrade::Inaccuracy
        } else if loss < 10.0 {
            ShotQualityGrade::Mistake
        } else {
            blunder_count += 1;
            ShotQualityGrade::Blunder
        };
        loss_sum += loss;

        annotated.push(AnnotatedTurn {
            ply: turn.ply,
            seat_label: turn.intent.seat.label().to_string(),
            played_intent: turn.intent.clone(),
            best_bot_intent: best_dec
                .map(|d| d.intent)
                .unwrap_or_else(|| turn.intent.clone()),
            played_utility: played_util,
            optimal_utility: opt_util,
            utility_loss: loss,
            grade,
        });
    }

    let total_turns = annotated.len();
    Ok(ReplayAnnotationReport {
        total_turns,
        mean_utility_loss: loss_sum / total_turns.max(1) as f64,
        best_count,
        inaccuracy_count,
        blunder_count,
        turns: annotated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, ReplayTurnV1, RulesProfile};

    #[test]
    fn shot_annotator_grades_recorded_bot_moves() {
        let spec = BoardSpec::icf_standard();
        let init = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let mut cur = init.clone();
        let phys = PhysicsConfig::default();
        let bot = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);
        let mut turns = Vec::new();
        for ply in 0..2 {
            let dec = choose_bot_shot(&cur, &phys, &bot, 55 + ply as u64).unwrap();
            let sim = simulate_shot(&cur, &dec.intent, &phys, NoiseSample::zero()).unwrap();
            let pre = cur.canonical_hash();
            let tr = cur.apply_shot_outcome(&dec.intent, &sim.outcome).unwrap();
            turns.push(ReplayTurnV1 {
                ply,
                intent: dec.intent,
                outcome: sim.outcome,
                pre_state_hash: pre,
                post_state_hash: tr.post_state_hash,
                audit_events: tr.audit_events,
            });
        }
        let replay = MatchReplayV1::from_initial_state(&init, turns);
        let rep = annotate_replay_turns(&replay, &phys, 2).unwrap();
        assert_eq!(rep.total_turns, 2);
        assert!(rep.mean_utility_loss < 2.0);
    }
}
