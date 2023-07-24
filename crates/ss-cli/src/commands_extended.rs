use std::fs;
use std::path::Path;

use ss_calibrate::{bootstrap_calibration_uncertainty, calibrate_from_synthetic};
use ss_oracle::{run_cluster_cascade_benchmarks, run_thermodynamic_energy_audit};
use ss_physics::{PhysicsConfig, SurfaceProfile};
use ss_rules::{
    evaluate_puzzle_outcome, extended_puzzle_pack, summarize_replay_analytics,
    tournament_board_presets, BoardSpec, CsnDocument, GameMode, MatchReplayV1, MatchState,
    RulesProfile,
};
use ss_search::{
    choose_bot_shot, inspect_candidate_tradeoffs, BotConfig, BotDifficulty, BotStrategy,
    ShotNoiseProfile,
};
use ss_verify::{build_evidence_index, write_markdown_gate_report};

/// Evaluates tactical candidate tradeoffs for a named board preset and outputs JSON.
pub fn run_coach_preset_cli(spec: &BoardSpec, preset_id: &str) -> Result<(), String> {
    let presets = tournament_board_presets(spec);
    let preset = presets
        .iter()
        .find(|p| p.id == preset_id)
        .unwrap_or(&presets[0]);
    let cfg = PhysicsConfig {
        surface: SurfaceProfile::tournament_powdered(),
        ..Default::default()
    };
    let noise = ShotNoiseProfile::for_difficulty(BotDifficulty::Master);
    let tradeoffs = inspect_candidate_tradeoffs(&preset.state, &cfg, &noise, 5);
    println!("Preset: {} ({})", preset.id, preset.title);
    for (idx, row) in tradeoffs.iter().take(6).enumerate() {
        println!(
            "  #{}: family={} noisy_util={:.3} det_util={:.3} p_pot={:.2} p_foul={:.2} s={:.2}cm angle={:.2}deg speed={:.1}cm/s",
            idx + 1,
            row.family,
            row.noisy_utility,
            row.det_utility,
            row.p_pocket,
            row.p_foul,
            row.s_cm,
            row.angle_deg,
            row.speed_cm_s,
        );
    }
    Ok(())
}

/// Converts a `MatchReplayV1` JSON file into portable CSN notation text.
pub fn export_replay_to_csn_cli(replay_path: &Path, out_csn: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(replay_path).map_err(|e| e.to_string())?;
    let replay: MatchReplayV1 = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let doc = CsnDocument::from_replay("Striker Slate Match Export", &replay);
    let formatted = doc.format_text();
    if let Some(p) = out_csn.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(out_csn, &formatted).map_err(|e| e.to_string())?;
    println!("Exported CSN ({} plies) to {}", doc.moves.len(), out_csn.display());
    Ok(())
}

/// Simulates a singles or doubles match headlessly and writes analytics + replay JSON.
pub fn simulate_full_match_cli(
    spec: &BoardSpec,
    doubles: bool,
    max_plies: usize,
    seed: u64,
    out_json: Option<&Path>,
) -> Result<(), String> {
    let profile = RulesProfile::icf_official(doubles);
    let init_state = MatchState::new(GameMode::BotVsBot, spec.clone(), profile)
        .map_err(|e| e.to_string())?;
    let mut state = init_state.clone();
    let phys = PhysicsConfig::default();
    let bot_w = BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch);
    let bot_b = BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic);

    let mut turns = Vec::new();
    for ply in 0..max_plies {
        if matches!(
            state.phase,
            ss_rules::MatchPhase::BoardComplete { .. } | ss_rules::MatchPhase::MatchComplete { .. }
        ) {
            break;
        }
        let bot = match state.active_team() {
            ss_rules::Team::White => &bot_w,
            ss_rules::Team::Black => &bot_b,
        };
        let dec = choose_bot_shot(&state, &phys, bot, seed ^ ((ply as u64 + 1) * 0x9E37_79B9))
            .ok_or_else(|| "bot failed to produce candidate".to_string())?;
        let pre_hash = state.canonical_hash();
        let sim = ss_physics::simulate_shot(&state, &dec.intent, &phys, ss_math::NoiseSample::zero())
            .map_err(|e| e.to_string())?;
        let tr = state.apply_shot_outcome(&dec.intent, &sim.outcome).map_err(|e| e.to_string())?;
        let post_hash = state.canonical_hash();
        let pocketed_count = sim.outcome.pocketed_pieces.len();
        turns.push(ss_rules::ReplayTurnV1 {
            ply,
            intent: dec.intent,
            outcome: sim.outcome,
            pre_state_hash: pre_hash,
            post_state_hash: post_hash,
            audit_events: tr.audit_events,
        });
        if ply % 10 == 0 || pocketed_count > 0 {
            println!(
                "ply {:>2} {:?}: score W={} B={} pocketed={}",
                ply + 1,
                state.active_seat,
                state.scores[0],
                state.scores[1],
                pocketed_count
            );
        }
    }

    let replay = MatchReplayV1::from_initial_state(&init_state, turns);
    let analytics = summarize_replay_analytics(&replay);
    if let Some(path) = out_json {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::write(path, serde_json::to_vec_pretty(&replay).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    println!(
        "Match summary: total_plies={} white_acc={:.2} black_acc={:.2} dues=(W:{}, B:{})",
        analytics.total_plies,
        analytics.white_shot_accuracy,
        analytics.black_shot_accuracy,
        analytics.white_dues,
        analytics.black_dues,
    );
    Ok(())
}

/// Runs cluster cascades + thermodynamic energy audit + synthetic UQ summary.
pub fn run_cluster_energy_uq_cli(spec: &BoardSpec, scenarios: usize, out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let clusters = run_cluster_cascade_benchmarks(spec);
    let energy = run_thermodynamic_energy_audit(spec, scenarios, 20261222, 64);
    let surf = SurfaceProfile::tournament_powdered();
    let (meas, fit) = calibrate_from_synthetic(spec, &surf);
    let uq = bootstrap_calibration_uncertainty(&meas, &fit, 128, 777).map_err(|e| e.to_string())?;

    fs::write(
        out_dir.join("cluster_bench.json"),
        serde_json::to_vec_pretty(&clusters).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        out_dir.join("energy_audit.json"),
        serde_json::to_vec_pretty(&energy).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        out_dir.join("calibration_uq.json"),
        serde_json::to_vec_pretty(&uq).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    println!(
        "Cluster cascades={} mean_pos_delta={:.4}cm | Energy audit: pass={}/{} non_passive={} | UQ mu_s=[{:.5}, {:.5}]",
        clusters.cases.len(),
        clusters.mean_pos_delta_cm,
        energy.pass_count,
        energy.total_scenarios,
        energy.non_passive_count,
        uq.mu_striker_ci.ci95_low,
        uq.mu_striker_ci.ci95_high
    );
    Ok(())
}

/// Audits an acceptance bundle and generates a Merkle index + Markdown scorecard.
pub fn run_bundle_audit_cli(bundle_dir: &Path, out_md: &Path) -> Result<(), String> {
    let idx = build_evidence_index(bundle_dir).map_err(|e| e.to_string())?;
    write_markdown_gate_report(bundle_dir, out_md).map_err(|e| e.to_string())?;
    println!(
        "Bundle audit: files={} merkle={} hashes_ok={} gates_ok={}",
        idx.total_files,
        &idx.merkle_root_sha256[..16],
        idx.all_hashes_match,
        idx.all_gates_passed
    );
    let puzzles = extended_puzzle_pack( &BoardSpec::icf_standard());
    let _ = evaluate_puzzle_outcome;
    let _ = puzzles.len();
    Ok(())
}
