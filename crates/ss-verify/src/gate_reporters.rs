use std::fmt::Write;
use std::fs;
use std::path::Path;

use crate::evidence_index::build_evidence_index;
use crate::verifier::{verify_acceptance_bundle, VerifyError};

/// Renders a clean plain-text / Markdown gate-by-gate audit scorecard for an acceptance bundle.
pub fn format_acceptance_markdown_summary(bundle_dir: &Path) -> Result<String, VerifyError> {
    let idx = build_evidence_index(bundle_dir)?;
    let ver_res = verify_acceptance_bundle(bundle_dir);

    let mut out = String::new();
    writeln!(out, "# Striker Slate Acceptance Verification Summary\n").unwrap();
    writeln!(out, "- Source Revision: `{}`", idx.source_revision).unwrap();
    writeln!(out, "- Merkle Root: `{}`", idx.merkle_root_sha256).unwrap();
    writeln!(out, "- Artifact Count: `{}`", idx.total_files).unwrap();
    writeln!(
        out,
        "- Manifest Hashes Match: `{}`",
        if idx.all_hashes_match { "PASS" } else { "FAIL" }
    )
    .unwrap();
    match &ver_res {
        Ok(ver) => {
            writeln!(
                out,
                "- Independent Verifier Passed: `{}`\n",
                if ver.passed { "PASS" } else { "FAIL" }
            )
            .unwrap();
        }
        Err(err) => {
            writeln!(out, "- Independent Verifier Passed: `FAIL ({err})`\n").unwrap();
        }
    }

    writeln!(out, "| Gate | Status | Summary |").unwrap();
    writeln!(out, "| --- | --- | --- |").unwrap();
    for g in &idx.gates {
        let status = if g.passed { "PASS" } else { "FAIL" };
        writeln!(out, "| {} | {} | {} |", g.gate, status, g.summary).unwrap();
    }

    writeln!(out, "\n## Audited Artifact Manifest\n").unwrap();
    writeln!(out, "| File | Bytes | Hash Prefix | Check |").unwrap();
    writeln!(out, "| --- | ---: | --- | --- |").unwrap();
    for f in &idx.files {
        let prefix: String = f.sha256.chars().take(12).collect();
        let st = if f.matches_manifest { "OK" } else { "MISMATCH" };
        writeln!(
            out,
            "| `{}` | {} | `{}` | {} |",
            f.relative_path, f.byte_len, prefix, st
        )
        .unwrap();
    }

    if let Ok(ver) = &ver_res {
        writeln!(out, "\n## Verifier Recomputation Metrics\n").unwrap();
        writeln!(out, "- G01 replays verified: `{}`", ver.g01_replays_verified).unwrap();
        writeln!(out, "- G02 oracle scenarios checked: `{}`", ver.g02_scenarios_checked).unwrap();
        writeln!(out, "- G03 portfolio showcase verified: `{}`", ver.g03_portfolio_verified).unwrap();
        writeln!(out, "- G04 ML seeds verified: `{}`", ver.g04_seeds_verified).unwrap();
        writeln!(out, "- G05 source decisions recomputed: `{}`", ver.g05_decisions_recomputed).unwrap();
        writeln!(out, "- G06 tournament games verified: `{}`", ver.g06_tournament_games).unwrap();
    }

    Ok(out)
}

pub fn write_markdown_gate_report(bundle_dir: &Path, out_md: &Path) -> Result<(), VerifyError> {
    let md = format_acceptance_markdown_summary(bundle_dir)?;
    if let Some(p) = out_md.parent() {
        fs::create_dir_all(p).map_err(|e| VerifyError::Io {
            path: p.display().to_string(),
            reason: e.to_string(),
        })?;
    }
    fs::write(out_md, md).map_err(|e| VerifyError::Io {
        path: out_md.display().to_string(),
        reason: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{run_acceptance_campaign, CampaignConfig};

    #[test]
    fn gate_reporter_formats_smoke_acceptance_bundle() {
        let tmp = std::env::temp_dir().join("ss_gate_reporter_smoke_test");
        let _ = fs::remove_dir_all(&tmp);
        let cfg = CampaignConfig {
            oracle_scenarios: 80,
            oracle_dt_s: 5e-4,
            ml_seeds: vec![11, 22, 33],
            ml_train_layouts: 18,
            ml_val_layouts: 6,
            ml_test_layouts: 12,
            ml_eval_layouts: 12,
            ml_epochs: 2,
            tournament_games: 6,
            source_revision: "test-rev".to_string(),
        };
        let _ = run_acceptance_campaign(&tmp, &cfg).unwrap();
        let md = format_acceptance_markdown_summary(&tmp).unwrap();
        assert!(md.contains("Merkle Root"));
        assert!(md.contains("| G01 |"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
