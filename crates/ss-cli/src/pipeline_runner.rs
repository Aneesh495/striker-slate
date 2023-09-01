use std::fs;
use std::path::Path;

use ss_math::sha256_hex;
use ss_rules::{audit_rack_symmetry, run_icf_compliance_audit, standard_icf_rack, BoardSpec, Seat};
use ss_verify::{build_evidence_index, verify_cross_surface_invariants, write_markdown_gate_report};

/// Runs full pre-release audit checklist (ICF rule compliance, rack symmetry,
/// cross-surface physics invariants, optional bundle verification, and SHA-256 checksums).
pub fn run_release_preflight_cli(
    spec: &BoardSpec,
    bundle_opt: Option<&Path>,
    out_dir: &Path,
) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let icf = run_icf_compliance_audit();
    let rack = standard_icf_rack(spec, Seat::South);
    let sym = audit_rack_symmetry(&rack, spec);
    let surf = verify_cross_surface_invariants(spec);

    let report = serde_json::json!({
        "icf_compliance": icf,
        "rack_symmetry": sym,
        "cross_surface_invariants": surf,
    });
    let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    let report_path = out_dir.join("preflight_report.json");
    fs::write(&report_path, &bytes).map_err(|e| e.to_string())?;
    let digest = sha256_hex(&bytes);

    println!(
        "Preflight: icf={} rack={} surface={} sha256={}",
        icf.all_clauses_verified, sym.valid, surf.passed, &digest[..16]
    );

    if let Some(bundle_dir) = bundle_opt {
        if bundle_dir.join("manifest.json").exists() {
            let idx = build_evidence_index(bundle_dir).map_err(|e| e.to_string())?;
            write_markdown_gate_report(bundle_dir, &out_dir.join("scorecard.md"))
                .map_err(|e| e.to_string())?;
            println!(
                "Acceptance bundle merkle={} hashes_ok={} gates_ok={}",
                &idx.merkle_root_sha256[..16],
                idx.all_hashes_match,
                idx.all_gates_passed
            );
        }
    }

    if !icf.all_clauses_verified || !sym.valid || !surf.passed {
        return Err("release preflight invariant check failed".to_string());
    }
    Ok(())
}
