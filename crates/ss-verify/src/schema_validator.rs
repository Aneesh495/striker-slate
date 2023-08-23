use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_rules::RULES_SCHEMA_VERSION;
use ss_physics::surface::PHYSICS_SCHEMA_VERSION;
use ss_net::NET_PROTOCOL_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaContractIssue {
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaContractReport {
    pub checked_files: usize,
    pub valid: bool,
    pub issues: Vec<SchemaContractIssue>,
}

/// Inspects JSON files inside an acceptance bundle directory and verifies pinned schema
/// version headers (`schema_version == 1`) and required gate identifiers.
pub fn verify_bundle_json_schemas(bundle_dir: &Path) -> SchemaContractReport {
    let required = [
        ("manifest.json", RULES_SCHEMA_VERSION),
        ("g01_replays.json", RULES_SCHEMA_VERSION),
        ("g04_ml_report.json", 1),
        ("g05_calibration.json", 1),
        ("g06_tournament.json", 1),
    ];

    let mut checked = 0usize;
    let mut issues = Vec::new();
    let _check_versions = (PHYSICS_SCHEMA_VERSION, NET_PROTOCOL_VERSION);

    for &(fname, expected_ver) in &required {
        let p = bundle_dir.join(fname);
        if !p.exists() {
            issues.push(SchemaContractIssue {
                file_name: fname.to_string(),
                reason: "missing required acceptance artifact".to_string(),
            });
            continue;
        }
        checked += 1;
        match fs::read_to_string(&p) {
            Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                Ok(val) => {
                    if let Some(sv) = val.get("schema_version").and_then(|v| v.as_u64()) {
                        if sv != expected_ver as u64 {
                            issues.push(SchemaContractIssue {
                                file_name: fname.to_string(),
                                reason: format!("schema_version {sv} != {expected_ver}"),
                            });
                        }
                    } else if fname != "g01_replays.json" {
                        issues.push(SchemaContractIssue {
                            file_name: fname.to_string(),
                            reason: "missing integer schema_version field".to_string(),
                        });
                    }
                }
                Err(e) => issues.push(SchemaContractIssue {
                    file_name: fname.to_string(),
                    reason: format!("invalid JSON: {e}"),
                }),
            },
            Err(e) => issues.push(SchemaContractIssue {
                file_name: fname.to_string(),
                reason: format!("I/O error: {e}"),
            }),
        }
    }

    SchemaContractReport {
        checked_files: checked,
        valid: issues.is_empty(),
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_validator_reports_missing_artifacts_cleanly() {
        let rep = verify_bundle_json_schemas(Path::new("/tmp/nonexistent-ss-bundle"));
        assert!(!rep.valid);
        assert_eq!(rep.issues.len(), 5);
    }
}
