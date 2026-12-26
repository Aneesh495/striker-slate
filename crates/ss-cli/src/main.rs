mod benchmark_suite;
mod commands;
mod commands_extended;
mod pipeline_runner;
mod report_export;
mod tournament_cli;
mod verify_bundle_cli;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use ss_calibrate::run_calibration_report;
use ss_learn::{build_frozen_splits, evaluate_multi_seed_campaign, CurriculumConfig};
use ss_net::{serve_blocking, ServerConfig};
use ss_oracle::{run_oracle_comparison, write_oracle_csv};
use ss_physics::{PhysicsConfig, SurfaceProfile};
use ss_rules::{builtin_puzzles, BoardSpec};
use ss_verify::{
    run_acceptance_campaign, run_negative_controls, run_ranked_tournament,
    verify_acceptance_bundle, CampaignConfig,
};

fn git_head_sha() -> String {
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn flag_value<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == key)
        .map(|w| w[1].as_str())
}

fn write_json(path: &Path, val: &impl serde::Serialize) -> Result<(), String> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())
}


fn validate_cli_flags(args: &[String]) -> Result<(), String> {
    const VALUE_FLAGS: &[&str] = &[
        "--scenarios",
        "--dt",
        "--out-dir",
        "--seeds",
        "--games",
        "--physical-csv",
        "--bundle",
        "--out",
        "--plies",
        "--file",
        "--preset",
        "--shots",
        "--oracle",
        "--rounds",
        "--host",
        "--port",
        "--web-dir",
        "--journal-dir",
    ];
    const SWITCHES: &[&str] = &["--doubles"];
    let mut i = 2;
    while i < args.len() {
        let arg = args[i].as_str();
        if SWITCHES.contains(&arg) {
            i += 1;
            continue;
        }
        if VALUE_FLAGS.contains(&arg) {
            let Some(value) = args.get(i + 1) else {
                return Err(format!("missing value for {arg}"));
            };
            if value.starts_with('-') && value.parse::<f64>().is_err() {
                return Err(format!("missing value for {arg}"));
            }
            match arg {
                "--scenarios" | "--seeds" | "--games" | "--plies" | "--shots" | "--oracle" | "--rounds" => {
                    value.parse::<u64>().map_err(|_| format!("invalid value for {arg}: {value}"))?;
                }
                "--port" => {
                    value.parse::<u16>().map_err(|_| format!("invalid value for {arg}: {value}"))?;
                }
                "--dt" => {
                    let parsed: f64 = value.parse().map_err(|_| format!("invalid value for {arg}: {value}"))?;
                    if !parsed.is_finite() || parsed <= 0.0 {
                        return Err(format!("invalid value for {arg}: {value}"));
                    }
                }
                _ => {}
            }
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!("unknown option `{arg}`"));
        }
        i += 1;
    }
    Ok(())
}

fn print_usage() {
    println!(
        "striker-slate CLI (schema v1)\n\n\
         Subcommands:\n\
         \tdoctor                     Verify board spec, physics profiles, puzzles, and git revision\n\
         \toracle-check               Run 30k+ scenario physics vs analytic oracle comparison\n\
         \ttrain                      Train 3 independent ML seeds and evaluate on frozen held-out splits\n\
         \ttournament                 Run headless ranked bot tournament\n\
         \tcalibrate                  Run synthetic and optional physical calibration\n\
         \tacceptance                 Execute full G01-G06 acceptance campaign\n\
         \tverify                     Independently verify acceptance bundle\n\
         \tneg-controls               Run semantic negative control suite against verifier\n\
         \tplay                       Run ASCII headless Carrom bot match demo\n\
         \tpuzzle                     Solve built-in & extended ICF puzzle suite\n\
         \tablation                   Run controlled ML curriculum ablation suite\n\
         \tfuzz                       Run adversarial input fuzzing & network stress checks\n\
         \treplay-inspect             Verify a MatchReplayV1 JSON file and emit CSN + analytics\n\
         \tcoach                      Evaluate candidate tradeoffs for a tournament board preset\n\
         \texport-csn                 Export a MatchReplayV1 JSON file to CSN text\n\
         \tmatch-sim                  Run full singles or doubles match simulation with analytics\n\
         \tcluster-uq                 Run cluster cascade, thermodynamic energy audit, and bootstrap UQ\n\
         \tbundle-audit               Build Merkle evidence index and markdown gate scorecard\n\
         \tbench                      Run physics, bot search, oracle, and determinism throughput suite\n\
         \texport-html                Export standalone HTML verification report for an acceptance bundle\n\
         \tswiss-tourney              Run a 4-bot Swiss tournament with live Elo tracking\n\
         \tinspect-bundle             Print detailed diagnostics across G02-G06 acceptance artifacts\n\
         \tpreflight                  Run pre-release ICF, rack, physics, and bundle checks\n\
         \tserve                      Launch authoritative HTTP/WebSocket tabletop server\n"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let cmd = args[1].as_str();
    if matches!(cmd, "--help" | "-h" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if args.iter().skip(1).any(|arg| arg == "--help" || arg == "-h") {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if let Err(msg) = validate_cli_flags(&args) {
        eprintln!("error: {msg}");
        return ExitCode::FAILURE;
    }
    let spec = BoardSpec::icf_standard();
    let res: Result<(), String> = match cmd {
        "doctor" => {
            spec.validate().map_err(|e| e.to_string()).and_then(|_| {
                let puz = builtin_puzzles(&spec);
                let surf = SurfaceProfile::tournament_powdered();
                surf.validate().map_err(|e| e.to_string())?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "source_revision": git_head_sha(),
                        "board_surface_cm": spec.playing_surface_cm.to_f64(),
                        "puzzles_loaded": puz.len(),
                        "default_surface": surf.label,
                    }))
                    .unwrap()
                );
                Ok(())
            })
        }
        "oracle-check" => {
            let n: usize = flag_value(&args, "--scenarios")
                .and_then(|s| s.parse().ok())
                .unwrap_or(30_000);
            let dt: f64 = flag_value(&args, "--dt")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0002);
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/oracle_30k"));
            let report = run_oracle_comparison(&spec, n, 20261222, dt);
            write_oracle_csv(&out_dir.join("oracle_residuals.csv"), &report.sample_deltas)
                .map_err(|e| e.to_string())
                .and_then(|_| write_json(&out_dir.join("oracle_report.json"), &report))
                .map(|_| {
                    println!(
                        "Oracle check complete: {} scenarios, agreement={:.4}, mean_rmse={:.4} cm, max_E_res={:.2e}",
                        report.total_scenarios,
                        report.pocket_agreement_rate,
                        report.mean_pos_rmse_cm,
                        report.max_phys_energy_residual
                    );
                })
        }
        "train" => {
            let seeds_n: usize = flag_value(&args, "--seeds")
                .and_then(|s| s.parse().ok())
                .unwrap_or(3);
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/ml_training"));
            let seeds: Vec<u64> = (0..seeds_n).map(|i| 101 + (i as u64) * 101).collect();
            let splits = build_frozen_splits(&spec, 20261222, 240, 80, 200);
            let phys = PhysicsConfig::default();
            let cfg = CurriculumConfig::default();
            let (trained, report) = evaluate_multi_seed_campaign(&seeds, &splits, &phys, &cfg, 200);
            write_json(&out_dir.join("ml_report.json"), &report)
                .and_then(|_| {
                    let hist: Vec<_> = trained
                        .iter()
                        .map(|t| {
                            serde_json::json!({
                                "seed": t.seed,
                                "optimizer_steps": t.total_optimizer_steps,
                                "weights_sha256": t.weights.weights_sha256,
                                "epochs": t.epoch_metrics,
                            })
                        })
                        .collect();
                    write_json(&out_dir.join("training_history.json"), &hist)
                })
                .map(|_| {
                    println!(
                        "Trained {} seeds across {} held-out layouts ({} adverse matchups preserved).",
                        trained.len(),
                        report.held_out_layouts_evaluated,
                        report.adverse_matchups.len()
                    );
                })
        }
        "tournament" => {
            let games: usize = flag_value(&args, "--games")
                .and_then(|s| s.parse().ok())
                .unwrap_or(120);
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/tournament"));
            let rep = run_ranked_tournament(&spec, (games / 6).max(4), 20261222);
            write_json(&out_dir.join("tournament_report.json"), &rep).map(|_| {
                println!("Tournament complete ({} games):", rep.games_played);
                for st in &rep.standings {
                    println!("  #{}: {} (W={} L={} D={})", st.rank, st.controller, st.wins, st.losses, st.draws);
                }
            })
        }
        "calibrate" => {
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/calibration"));
            let phys_csv = flag_value(&args, "--physical-csv").map(PathBuf::from);
            run_calibration_report(
                &spec,
                &SurfaceProfile::tournament_powdered(),
                phys_csv.as_deref(),
            )
            .map_err(|e| e.to_string())
            .and_then(|rep| {
                write_json(&out_dir.join("calibration_report.json"), &rep).map(|_| {
                    println!(
                        "Calibration complete: mu_striker={:.4}, mu_coin={:.4}, icf_3.5_runs={}",
                        rep.synthetic_fit.fitted_mu_striker,
                        rep.synthetic_fit.fitted_mu_coin,
                        rep.synthetic_fit.icf_three_half_runs_verified
                    );
                })
            })
        }
        "acceptance" => {
            let out_dir = PathBuf::from(
                flag_value(&args, "--out-dir").unwrap_or("evidence/acceptance_bundle"),
            );
            let mut cfg = CampaignConfig::default();
            cfg.source_revision = git_head_sha();
            if let Some(n) = flag_value(&args, "--scenarios").and_then(|s| s.parse().ok()) {
                cfg.oracle_scenarios = n;
            }
            run_acceptance_campaign(&out_dir, &cfg)
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    println!("{}", serde_json::to_string_pretty(&m).unwrap());
                    if m.all_gates_passed {
                        Ok(())
                    } else {
                        Err("one or more acceptance gates failed".to_string())
                    }
                })
        }
        "verify" => {
            let bundle = PathBuf::from(
                flag_value(&args, "--bundle").unwrap_or("evidence/acceptance_bundle"),
            );
            let out_path = PathBuf::from(
                flag_value(&args, "--out").unwrap_or("evidence/verification_report.json"),
            );
            verify_acceptance_bundle(&bundle)
                .map_err(|e| e.to_string())
                .and_then(|rep| {
                    write_json(&out_path, &rep)?;
                    println!("{}", serde_json::to_string_pretty(&rep).unwrap());
                    Ok(())
                })
        }
        "neg-controls" => {
            let bundle = PathBuf::from(
                flag_value(&args, "--bundle").unwrap_or("evidence/acceptance_bundle"),
            );
            let out_path = PathBuf::from(
                flag_value(&args, "--out").unwrap_or("evidence/neg_controls_report.json"),
            );
            run_negative_controls(&bundle)
                .map_err(|e| e.to_string())
                .and_then(|rep| {
                    write_json(&out_path, &rep)?;
                    println!("{}", serde_json::to_string_pretty(&rep).unwrap());
                    if rep.all_rejected {
                        Ok(())
                    } else {
                        Err("at least one semantic negative control was not rejected".to_string())
                    }
                })
        }
        "play" => {
            let plies: usize = flag_value(&args, "--plies")
                .and_then(|s| s.parse().ok())
                .unwrap_or(10);
            commands::run_headless_play_demo(&spec, plies, 20261222)
        }
        "puzzle" => commands::run_puzzle_suite_cli(&spec),
        "ablation" => {
            let out = PathBuf::from(flag_value(&args, "--out").unwrap_or("evidence/ablation_report.json"));
            commands::run_ablation_cli(&spec, &out)
        }
        "fuzz" => commands::run_fuzz_and_stress_cli(),
        "replay-inspect" => {
            let p = PathBuf::from(flag_value(&args, "--file").unwrap_or("evidence/acceptance_bundle/g01_replays.json"));
            commands::inspect_replay_cli(&p)
        }
        "coach" => {
            let preset = flag_value(&args, "--preset").unwrap_or("icf-break-opener");
            commands_extended::run_coach_preset_cli(&spec, preset)
        }
        "export-csn" => {
            let replay = PathBuf::from(flag_value(&args, "--file").unwrap_or("evidence/match_replay.json"));
            let out_csn = PathBuf::from(flag_value(&args, "--out").unwrap_or("evidence/match.csn"));
            commands_extended::export_replay_to_csn_cli(&replay, &out_csn)
        }
        "match-sim" => {
            let doubles = args.iter().any(|a| a == "--doubles");
            let plies: usize = flag_value(&args, "--plies").and_then(|s| s.parse().ok()).unwrap_or(24);
            let out = flag_value(&args, "--out").map(PathBuf::from);
            commands_extended::simulate_full_match_cli(&spec, doubles, plies, 20261222, out.as_deref())
        }
        "cluster-uq" => {
            let scenarios: usize = flag_value(&args, "--scenarios").and_then(|s| s.parse().ok()).unwrap_or(160);
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/diagnostics"));
            commands_extended::run_cluster_energy_uq_cli(&spec, scenarios, &out_dir)
        }
        "bundle-audit" => {
            let bundle = PathBuf::from(flag_value(&args, "--bundle").unwrap_or("evidence/acceptance_bundle"));
            let out_md = PathBuf::from(flag_value(&args, "--out").unwrap_or("evidence/acceptance_scorecard.md"));
            commands_extended::run_bundle_audit_cli(&bundle, &out_md)
        }
        "bench" => {
            let shots: usize = flag_value(&args, "--shots").and_then(|s| s.parse().ok()).unwrap_or(60);
            let oracle_n: usize = flag_value(&args, "--oracle").and_then(|s| s.parse().ok()).unwrap_or(40);
            benchmark_suite::run_throughput_benchmark_cli(&spec, shots, oracle_n)
        }
        "export-html" => {
            let bundle = PathBuf::from(flag_value(&args, "--bundle").unwrap_or("evidence/acceptance_bundle"));
            let out_html = PathBuf::from(flag_value(&args, "--out").unwrap_or("evidence/acceptance_report.html"));
            report_export::export_acceptance_html_report(&bundle, &out_html)
        }
        "swiss-tourney" => {
            let rounds: u32 = flag_value(&args, "--rounds").and_then(|s| s.parse().ok()).unwrap_or(3);
            let plies: usize = flag_value(&args, "--plies").and_then(|s| s.parse().ok()).unwrap_or(28);
            tournament_cli::run_swiss_elo_tournament_cli(&spec, rounds, plies, 20261222)
        }
        "inspect-bundle" => {
            let bundle = PathBuf::from(flag_value(&args, "--bundle").unwrap_or("evidence/acceptance_bundle"));
            verify_bundle_cli::inspect_full_bundle_cli(&bundle)
        }
        "preflight" => {
            let bundle = flag_value(&args, "--bundle").map(PathBuf::from);
            let out_dir = PathBuf::from(flag_value(&args, "--out-dir").unwrap_or("evidence/preflight"));
            pipeline_runner::run_release_preflight_cli(&spec, bundle.as_deref(), &out_dir)
        }
        "serve" => {
            let host = flag_value(&args, "--host").unwrap_or("127.0.0.1").to_string();
            let port: u16 = flag_value(&args, "--port")
                .and_then(|s| s.parse().ok())
                .unwrap_or(8788);
            let web_dir = PathBuf::from(flag_value(&args, "--web-dir").unwrap_or("web"));
            let journal_dir = flag_value(&args, "--journal-dir").map(PathBuf::from);
            serve_blocking(ServerConfig {
                host,
                port,
                web_dir,
                journal_dir,
            })
            .map_err(|e| e.to_string())
        }
        _ => {
            print_usage();
            Err(format!("unknown subcommand `{cmd}`"))
        }
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}
