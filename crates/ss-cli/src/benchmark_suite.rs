use std::time::Instant;

use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_oracle::{run_oracle_comparison, OracleComparisonReport};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile};
use ss_search::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};
use ss_verify::{run_bit_identical_determinism_suite, run_replay_tamper_checks};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceBenchmarkSummary {
    pub physics_shots_simulated: usize,
    pub physics_shots_per_sec: f64,
    pub bot_decisions_computed: usize,
    pub bot_decisions_per_sec: f64,
    pub oracle_scenarios: usize,
    pub oracle_scenarios_per_sec: f64,
    pub determinism_passed: bool,
    pub tamper_checks_passed: bool,
}

/// Runs quantitative throughput and determinism benchmarks for CLI inspection.
pub fn run_throughput_benchmark_cli(
    spec: &BoardSpec,
    shots_n: usize,
    oracle_n: usize,
) -> Result<(), String> {
    let mut state = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .map_err(|e| e.to_string())?;
    let phys = PhysicsConfig::default();
    let club = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);
    let break_dec = choose_bot_shot(&state, &phys, &club, 42)
        .ok_or_else(|| "missing break decision".to_string())?;

    let t0 = Instant::now();
    for _ in 0..shots_n.max(1) {
        let _ = simulate_shot(&state, &break_dec.intent, &phys, NoiseSample::zero())
            .map_err(|e| e.to_string())?;
    }
    let dt_phys = t0.elapsed().as_secs_f64().max(1e-6);

    // Advance one shot so candidate generator benchmarks active open-board search
    let sim0 = simulate_shot(&state, &break_dec.intent, &phys, NoiseSample::zero())
        .map_err(|e| e.to_string())?;
    let _ = state.apply_shot_outcome(&break_dec.intent, &sim0.outcome);

    let bot_iters = (shots_n / 4).max(8);
    let t1 = Instant::now();
    for k in 0..bot_iters {
        let _ = choose_bot_shot(&state, &phys, &club, 100 + k as u64);
    }
    let dt_bot = t1.elapsed().as_secs_f64().max(1e-6);

    let t2 = Instant::now();
    let ora: OracleComparisonReport = run_oracle_comparison(spec, oracle_n.max(16), 99, 2.5e-4);
    let dt_ora = t2.elapsed().as_secs_f64().max(1e-6);

    let det = run_bit_identical_determinism_suite(spec, 4, 2026);
    let tamper = run_replay_tamper_checks(spec, 2026);

    let summary = PerformanceBenchmarkSummary {
        physics_shots_simulated: shots_n.max(1),
        physics_shots_per_sec: (shots_n.max(1) as f64) / dt_phys,
        bot_decisions_computed: bot_iters,
        bot_decisions_per_sec: (bot_iters as f64) / dt_bot,
        oracle_scenarios: ora.total_scenarios,
        oracle_scenarios_per_sec: (ora.total_scenarios as f64) / dt_ora,
        determinism_passed: det.all_identical,
        tamper_checks_passed: tamper.all_detected,
    };

    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
    if !det.all_identical || !tamper.all_detected {
        return Err("determinism or tamper check failed during benchmark".to_string());
    }
    Ok(())
}
