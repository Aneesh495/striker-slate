use std::fs;
use std::path::Path;

use ss_calibrate::CalibrationReport;
use ss_learn::MultiSeedReport;
use ss_oracle::OracleComparisonReport;
use ss_verify::{audit_calibration_report, inspect_portfolio_showcase, verify_bundle_json_schemas, PortfolioDemoReport, TournamentReport};

/// Prints structured human-readable diagnostics across G02-G06 bundle JSON files.
pub fn inspect_full_bundle_cli(bundle_dir: &Path) -> Result<(), String> {
    let schema = verify_bundle_json_schemas(bundle_dir);
    println!("Schema contract check: valid={} (checked {} files)", schema.valid, schema.checked_files);
    for iss in &schema.issues {
        println!("  ISSUE [{}]: {}", iss.file_name, iss.reason);
    }

    if let Ok(raw) = fs::read_to_string(bundle_dir.join("g02_oracle_report.json")) {
        if let Ok(ora) = serde_json::from_str::<OracleComparisonReport>(&raw) {
            println!(
                "G02 Oracle: total={} pocket_agree={:.3}% mean_rmse={:.4}cm p95_rmse={:.4}cm",
                ora.total_scenarios,
                ora.pocket_agreement_rate * 100.0,
                ora.mean_pos_rmse_cm,
                ora.p95_pos_rmse_cm
            );
        }
    }

    if let Ok(raw) = fs::read_to_string(bundle_dir.join("g03_portfolio.json")) {
        if let Ok(port) = serde_json::from_str::<PortfolioDemoReport>(&raw) {
            let psum = inspect_portfolio_showcase(&port);
            println!(
                "G03 Portfolio: queen_covers={} due_repaid={} reconnect_ok={}",
                psum.queen_cover_events_found,
                psum.striker_due_repaid_found,
                psum.online_reconnect_verified
            );
        }
    }

    if let Ok(raw) = fs::read_to_string(bundle_dir.join("g04_ml_report.json")) {
        if let Ok(ml) = serde_json::from_str::<MultiSeedReport>(&raw) {
            let mean_rate = if ml.matchups.is_empty() {
                0.0
            } else {
                ml.matchups.iter().map(|m| m.win_rate_bounds.rate).sum::<f64>()
                    / ml.matchups.len() as f64
            };
            println!(
                "G04 ML: seeds={} held_out_layouts={} matchups={} mean_win_rate={:.3}",
                ml.seeds.len(),
                ml.held_out_layouts_evaluated,
                ml.matchups.len(),
                mean_rate
            );
        }
    }

    if let Ok(raw) = fs::read_to_string(bundle_dir.join("g05_calibration.json")) {
        if let Ok(cal) = serde_json::from_str::<CalibrationReport>(&raw) {
            let caud = audit_calibration_report(&cal);
            println!(
                "G05 Calibration: origin_sep={} fit_ok={} physical_status={}",
                caud.origin_separation_ok, caud.synthetic_fit_bounds_ok, caud.physical_status
            );
        }
    }

    if let Ok(raw) = fs::read_to_string(bundle_dir.join("g06_tournament.json")) {
        if let Ok(tr) = serde_json::from_str::<TournamentReport>(&raw) {
            println!("G06 Tournament: games={}", tr.games_played);
            for s in &tr.standings {
                println!(
                    "  #{} {} W={} L={} D={} pts={}",
                    s.rank, s.controller, s.wins, s.losses, s.draws, s.points_for
                );
            }
        }
    }

    Ok(())
}
