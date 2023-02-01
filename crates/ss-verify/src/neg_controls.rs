use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_math::{sha256_hex, Fixed};
use ss_rules::PieceId;

use crate::campaign::{AcceptanceBundleManifest, DecisionAuditEntry, PortfolioDemoReport};
use crate::verifier::verify_acceptance_bundle_with_min_scenarios;

#[allow(dead_code)]
fn _keep_default_verifier_linked(p: &Path) -> Result<crate::verifier::VerificationReport, crate::verifier::VerifyError> {
    crate::verifier::verify_acceptance_bundle(p)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NegControlKind {
    AlteredQueenClaim,
    HiddenFutureAimNoise,
    InvalidBankReflectionPath,
    AlteredPocketCollision,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegControlCase {
    pub kind: NegControlKind,
    pub description: String,
    pub hashes_recomputed: bool,
    pub rejected_by_verifier: bool,
    pub verifier_error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegControlReport {
    pub schema_version: u32,
    pub total_controls: usize,
    pub all_rejected: bool,
    pub cases: Vec<NegControlCase>,
}

fn copy_bundle_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    if dst.exists() {
        fs::remove_dir_all(dst)?;
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            fs::copy(&path, dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Recomputes ordinary SHA-256 hashes in `manifest.json` after semantic tampering
/// so that any verifier relying solely on file digests would falsely accept the bundle.
fn recompute_manifest_hashes(dir: &Path) -> std::io::Result<()> {
    let m_path = dir.join("manifest.json");
    let mut manifest: AcceptanceBundleManifest =
        serde_json::from_slice(&fs::read(&m_path)?)?;
    for (rel, hash_slot) in &mut manifest.file_sha256 {
        let bytes = fs::read(dir.join(rel))?;
        *hash_slot = sha256_hex(&bytes);
    }
    fs::write(m_path, serde_json::to_vec_pretty(&manifest)?)?;
    Ok(())
}

/// Runs 4 semantic negative controls against a verified acceptance bundle,
/// proving that `verify_acceptance_bundle` rejects each semantic cheat even after
/// ordinary SHA-256 file hashes are recomputed.
pub fn run_negative_controls(valid_bundle: &Path) -> std::io::Result<NegControlReport> {
    run_negative_controls_with_min_scenarios(valid_bundle, 30_000)
}

pub fn run_negative_controls_with_min_scenarios(
    valid_bundle: &Path,
    min_oracle_scenarios: usize,
) -> std::io::Result<NegControlReport> {
    let tmp_root = std::env::temp_dir().join(format!("ss_neg_controls_{}", std::process::id()));
    fs::create_dir_all(&tmp_root)?;

    let mut cases = Vec::new();

    // 1. AlteredQueenClaim: claim queen on a stroke where queen was neither pocketed nor pending
    {
        let dir = tmp_root.join("neg_1_queen_claim");
        copy_bundle_dir(valid_bundle, &dir)?;
        let p = dir.join("g03_portfolio_demo.json");
        let mut demo: PortfolioDemoReport = serde_json::from_slice(&fs::read(&p)?)?;
        if let Some(turn) = demo.due_fault_replay.turns.first_mut() {
            turn.intent.claim_queen = true;
        }
        fs::write(&p, serde_json::to_vec_pretty(&demo)?)?;
        recompute_manifest_hashes(&dir)?;
        let res = verify_acceptance_bundle_with_min_scenarios(&dir, min_oracle_scenarios);
        cases.push(NegControlCase {
            kind: NegControlKind::AlteredQueenClaim,
            description: "Asserted queen claim on non-queen fault stroke with recomputed manifest SHA-256".to_string(),
            hashes_recomputed: true,
            rejected_by_verifier: res.is_err(),
            verifier_error: res.err().map_or_else(|| "NONE".to_string(), |e| e.to_string()),
        });
    }

    // 2. HiddenFutureAimNoise: perturb recorded bot intent in g05_decision_audits.json
    {
        let dir = tmp_root.join("neg_2_hidden_noise");
        copy_bundle_dir(valid_bundle, &dir)?;
        let p = dir.join("g05_decision_audits.json");
        let mut audits: Vec<DecisionAuditEntry> = serde_json::from_slice(&fs::read(&p)?)?;
        if let Some(first) = audits.first_mut() {
            first.recorded_intent.aim_angle_rad =
                Fixed::wrap_angle(first.recorded_intent.aim_angle_rad + Fixed::from_f64(0.04));
        }
        fs::write(&p, serde_json::to_vec_pretty(&audits)?)?;
        recompute_manifest_hashes(&dir)?;
        let res = verify_acceptance_bundle_with_min_scenarios(&dir, min_oracle_scenarios);
        cases.push(NegControlCase {
            kind: NegControlKind::HiddenFutureAimNoise,
            description: "Injected hidden aim-noise compensation into source-bound decision with recomputed hashes".to_string(),
            hashes_recomputed: true,
            rejected_by_verifier: res.is_err(),
            verifier_error: res.err().map_or_else(|| "NONE".to_string(), |e| e.to_string()),
        });
    }

    // 3. InvalidBankReflectionPath: displace bank bounce coordinate off rail plane
    {
        let dir = tmp_root.join("neg_3_bank_path");
        copy_bundle_dir(valid_bundle, &dir)?;
        let p = dir.join("g03_portfolio_demo.json");
        let mut demo: PortfolioDemoReport = serde_json::from_slice(&fs::read(&p)?)?;
        demo.bank_fast_surface.bank_info.bounce_point_cm = (12.0, 12.0);
        fs::write(&p, serde_json::to_vec_pretty(&demo)?)?;
        recompute_manifest_hashes(&dir)?;
        let res = verify_acceptance_bundle_with_min_scenarios(&dir, min_oracle_scenarios);
        cases.push(NegControlCase {
            kind: NegControlKind::InvalidBankReflectionPath,
            description: "Moved bank reflection bounce point off rail boundary with recomputed hashes".to_string(),
            hashes_recomputed: true,
            rejected_by_verifier: res.is_err(),
            verifier_error: res.err().map_or_else(|| "NONE".to_string(), |e| e.to_string()),
        });
    }

    // 4. AlteredPocketCollision: forge extra pocketed coin in g05_decision_audits.json
    {
        let dir = tmp_root.join("neg_4_pocket_collision");
        copy_bundle_dir(valid_bundle, &dir)?;
        let p = dir.join("g05_decision_audits.json");
        let mut audits: Vec<DecisionAuditEntry> = serde_json::from_slice(&fs::read(&p)?)?;
        if let Some(first) = audits.first_mut() {
            first.pocketed_ids.push(PieceId(17));
        }
        fs::write(&p, serde_json::to_vec_pretty(&audits)?)?;
        recompute_manifest_hashes(&dir)?;
        let res = verify_acceptance_bundle_with_min_scenarios(&dir, min_oracle_scenarios);
        cases.push(NegControlCase {
            kind: NegControlKind::AlteredPocketCollision,
            description: "Altered pocket collision outcome list with recomputed SHA-256 hashes".to_string(),
            hashes_recomputed: true,
            rejected_by_verifier: res.is_err(),
            verifier_error: res.err().map_or_else(|| "NONE".to_string(), |e| e.to_string()),
        });
    }

    let _ = fs::remove_dir_all(&tmp_root);
    let all_rejected = cases.iter().all(|c| c.rejected_by_verifier);
    Ok(NegControlReport {
        schema_version: 1,
        total_controls: cases.len(),
        all_rejected,
        cases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{run_acceptance_campaign, CampaignConfig};

    #[test]
    fn acceptance_verifier_passes_valid_and_rejects_all_four_negative_controls() {
        let dir = std::env::temp_dir().join(format!("ss_verify_e2e_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cfg = CampaignConfig {
            oracle_scenarios: 400,
            oracle_dt_s: 0.0005,
            ml_seeds: vec![101, 202, 303],
            ml_train_layouts: 24,
            ml_val_layouts: 8,
            ml_test_layouts: 24,
            ml_eval_layouts: 24,
            ml_epochs: 3,
            tournament_games: 24,
            source_revision: "test-rev".to_string(),
        };
        let manifest = run_acceptance_campaign(&dir, &cfg).unwrap();
        assert!(manifest.all_gates_passed, "gates={:?}", manifest.gates);

        let vrep = verify_acceptance_bundle_with_min_scenarios(&dir, 400).unwrap();
        assert!(vrep.passed);

        let neg = run_negative_controls_with_min_scenarios(&dir, 400).unwrap();
        assert_eq!(neg.total_controls, 4);
        assert!(neg.all_rejected, "neg={:?}", neg.cases);

        let _ = fs::remove_dir_all(&dir);
    }
}
