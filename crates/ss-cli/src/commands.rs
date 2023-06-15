use std::fs;
use std::path::Path;

use ss_learn::{build_frozen_splits, run_curriculum_ablation};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{
    builtin_puzzles, extended_puzzle_pack, summarize_replay_analytics, BoardSpec, CsnDocument,
    GameMode, MatchPhase, MatchReplayV1, MatchState, PieceColor, RulesProfile,
};
use ss_search::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};
use ss_verify::{run_adversarial_fuzz_suite, run_net_stress_checks};

/// Renders a compact ASCII Carrom board snapshot for terminal match play & replay inspection.
pub fn render_ascii_board(state: &MatchState) -> String {
    const W: usize = 39;
    const H: usize = 21;
    let mut grid = vec![vec!['.'; W]; H];

    for y in 0..H {
        grid[y][0] = '|';
        grid[y][W - 1] = '|';
    }
    for x in 0..W {
        grid[0][x] = '-';
        grid[H - 1][x] = '-';
    }
    grid[0][0] = 'O';
    grid[0][W - 1] = 'O';
    grid[H - 1][0] = 'O';
    grid[H - 1][W - 1] = 'O';
    grid[H / 2][W / 2] = '+';

    for p in &state.board.pieces {
        if !p.on_board {
            continue;
        }
        let (x, y) = p.pos.to_f64_pair();
        let gx = (((x + 37.0) / 74.0) * ((W - 3) as f64)).round() as isize + 1;
        let gy = (((37.0 - y) / 74.0) * ((H - 3) as f64)).round() as isize + 1;
        let cx = gx.clamp(1, (W - 2) as isize) as usize;
        let cy = gy.clamp(1, (H - 2) as isize) as usize;
        grid[cy][cx] = match p.color {
            PieceColor::White => 'W',
            PieceColor::Black => 'B',
            PieceColor::Queen => 'Q',
        };
    }

    let mut out = format!(
        "Board #{} | Turn {} | Active: {:?} ({:?}) | Scores W:{} B:{} | Queen: {:?}\n",
        state.board_number,
        state.turn_index,
        state.active_seat,
        state.active_team(),
        state.scores[0],
        state.scores[1],
        state.queen
    );
    for row in grid {
        let s: String = row.into_iter().collect();
        out.push_str(&s);
        out.push('\n');
    }
    out
}

pub fn run_headless_play_demo(spec: &BoardSpec, plies: usize, seed: u64) -> Result<(), String> {
    let mut state = MatchState::new(
        GameMode::BotVsBot,
        spec.clone(),
        RulesProfile::icf_official(false),
    )
    .map_err(|e| e.to_string())?;
    let phys = PhysicsConfig::default();
    let bot = BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch);

    println!("{}", render_ascii_board(&state));
    for ply in 0..plies {
        if matches!(
            state.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        ) {
            break;
        }
        let dec = choose_bot_shot(&state, &phys, &bot, seed ^ (ply as u64 + 1))
            .ok_or_else(|| "no candidate shot".to_string())?;
        let tr = simulate_shot(&state, &dec.intent, &phys, NoiseSample::zero())
            .map_err(|e| e.to_string())?;
        let res = state
            .apply_shot_outcome(&dec.intent, &tr.outcome)
            .map_err(|e| e.to_string())?;
        println!(
            "Ply {}: {:?} s={:.2}cm ang={:.1}deg spd={:.1}cm/s -> {:?}",
            ply + 1,
            dec.family,
            dec.intent.baseline_s_cm.to_f64(),
            dec.intent.aim_angle_rad.to_f64().to_degrees(),
            dec.intent.power_speed_cm_s.to_f64(),
            res.audit_events
        );
    }
    println!("{}", render_ascii_board(&state));
    Ok(())
}

pub fn run_puzzle_suite_cli(spec: &BoardSpec) -> Result<(), String> {
    let mut all = builtin_puzzles(spec);
    all.extend(extended_puzzle_pack(spec));
    let phys = PhysicsConfig::default();
    let bot = BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch);
    let mut solved_n = 0_usize;

    for (idx, puz) in all.iter().enumerate() {
        let init = puz.into_match_state(spec.clone()).map_err(|e| e.to_string())?;
        let mut cur = init.clone();
        let mut shots = 0_u32;
        for s in 0..puz.max_shots {
            if let Some(dec) = choose_bot_shot(&cur, &phys, &bot, 3000 + (idx as u64) * 17 + s as u64) {
                if let Ok(tr) = simulate_shot(&cur, &dec.intent, &phys, NoiseSample::zero()) {
                    if cur.apply_shot_outcome(&dec.intent, &tr.outcome).is_ok() {
                        shots += 1;
                    }
                }
            }
        }
        let (ok, msg) = ss_rules::evaluate_puzzle_outcome(puz, &init, &cur, shots);
        if ok {
            solved_n += 1;
        }
        println!("  [{}] {} ({}) -> {} ({})", if ok { "PASS" } else { "MISS" }, puz.id, puz.category, msg, shots);
    }
    println!("Solved {}/{} built-in + extended puzzles.", solved_n, all.len());
    Ok(())
}

pub fn run_ablation_cli(spec: &BoardSpec, out_path: &Path) -> Result<(), String> {
    let splits = build_frozen_splits(spec, 20261222, 60, 24, 24);
    let phys = PhysicsConfig::default();
    let rep = run_curriculum_ablation(101, &splits, &phys);
    if let Some(p) = out_path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(out_path, serde_json::to_vec_pretty(&rep).unwrap()).map_err(|e| e.to_string())?;
    println!("{}", serde_json::to_string_pretty(&rep).unwrap());
    Ok(())
}

pub fn run_fuzz_and_stress_cli() -> Result<(), String> {
    let fuzz = run_adversarial_fuzz_suite(1000, 20261222);
    let stress = run_net_stress_checks(50);
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "fuzz": fuzz,
        "net_stress": stress,
    })).unwrap());
    if fuzz.passed && stress.passed {
        Ok(())
    } else {
        Err("fuzz or stress check failed".to_string())
    }
}

pub fn inspect_replay_cli(path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let rep: MatchReplayV1 = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    rep.verify_chain().map_err(|e| e.to_string())?;
    let summary = summarize_replay_analytics(&rep);
    let csn = CsnDocument::from_replay("Inspected Replay", &rep);
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
    println!("\n{}", csn.format_text());
    Ok(())
}
