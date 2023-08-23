use ss_math::NoiseSample;
use ss_net::RatingLedger;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{BoardSpec, GameMode, MatchPhase, MatchState, RulesProfile, TournamentBracket};
use ss_search::{choose_bot_shot, BotConfig, BotDifficulty, BotStrategy};

/// Runs a headless 4-player Swiss bot tournament tracking live Elo ratings
/// and printing round-by-round fixture results.
pub fn run_swiss_elo_tournament_cli(
    spec: &BoardSpec,
    rounds: u32,
    max_plies_per_board: usize,
    seed: u64,
) -> Result<(), String> {
    let entrants = vec![
        ("master-na".to_string(), "Master (Noise-Aware)".to_string(), 1600),
        ("club-na".to_string(), "Club (Noise-Aware)".to_string(), 1500),
        ("club-det".to_string(), "Club (Greedy)".to_string(), 1480),
        ("novice".to_string(), "Novice".to_string(), 1350),
    ];

    let mut bracket = TournamentBracket::new("Striker Slate Swiss Invitational", rounds.max(1), entrants);
    let mut elo = RatingLedger::default();
    let phys = PhysicsConfig::default();

    let bot_for = |id: &str| -> BotConfig {
        match id {
            "master-na" => BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch),
            "club-na" => BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::NoiseAwareSearch),
            "club-det" => BotConfig::from_difficulty(BotDifficulty::Club, BotStrategy::GreedyDeterministic),
            _ => BotConfig::from_difficulty(BotDifficulty::Novice, BotStrategy::GeometricBaseline),
        }
    };

    for r in 0..rounds.max(1) {
        let fixtures = bracket.pair_next_round();
        println!("=== Swiss Round {} ===", r + 1);
        for (fi, fx) in fixtures.iter().enumerate() {
            let mut st = MatchState::new(
                GameMode::BotVsBot,
                spec.clone(),
                RulesProfile::icf_official(false),
            )
            .map_err(|e| e.to_string())?;
            let bw = bot_for(&fx.white_id);
            let bb = bot_for(&fx.black_id);
            for ply in 0..max_plies_per_board {
                if matches!(
                    st.phase,
                    MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
                ) {
                    break;
                }
                let active_bot = if st.active_team() == ss_rules::Team::White {
                    &bw
                } else {
                    &bb
                };
                let Some(dec) = choose_bot_shot(&st, &phys, active_bot, seed ^ (((r as u64 + 1) << 16) + (fi as u64 * 100) + ply as u64)) else {
                    break;
                };
                let sim = simulate_shot(&st, &dec.intent, &phys, NoiseSample::zero())
                    .map_err(|e| e.to_string())?;
                let _ = st.apply_shot_outcome(&dec.intent, &sim.outcome);
            }

            let w_left = st.board.count_on_board(ss_rules::PieceColor::White) as i32;
            let b_left = st.board.count_on_board(ss_rules::PieceColor::Black) as i32;
            let w_score_f = if b_left > w_left {
                1.0
            } else if w_left > b_left {
                0.0
            } else {
                0.5
            };
            let (w_q, b_q) = match st.queen {
                ss_rules::QueenState::Covered { holder_team: ss_rules::Team::White } => (1_u32, 0_u32),
                ss_rules::QueenState::Covered { holder_team: ss_rules::Team::Black } => (0_u32, 1_u32),
                _ => (0_u32, 0_u32),
            };
            elo.record_match(&fx.white_id, &fx.black_id, w_score_f);
            bracket.record_result(&fx.white_id, &fx.black_id, b_left as u32, w_left as u32, w_q, b_q);
            println!(
                "  Table {}: {} (W:{}) vs {} (B:{}) -> W_pts={}",
                fx.table, fx.white_id, w_left, fx.black_id, b_left, w_score_f
            );
        }
    }

    println!("\n=== Final Elo Standings ===");
    for p in &bracket.players {
        let rating = elo.ensure_player(&p.id).elo;
        println!("  {:<22} match_pts={} elo={:.1}", p.display_name, p.match_points, rating);
    }
    Ok(())
}
