use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_math::sha256_hex;

use crate::campaign::{AcceptanceBundleManifest, GateStatus};
use crate::verifier::VerifyError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceFileEntry {
    pub relative_path: String,
    pub byte_len: u64,
    pub sha256: String,
    pub matches_manifest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceIndexReport {
    pub schema_version: u32,
    pub source_revision: String,
    pub merkle_root_sha256: String,
    pub total_files: usize,
    pub all_hashes_match: bool,
    pub all_gates_passed: bool,
    pub gates: Vec<GateStatus>,
    pub files: Vec<EvidenceFileEntry>,
}

/// Computes a deterministic binary Merkle tree digest over sorted `(path, sha256)` leaf pairs.
pub fn compute_manifest_merkle_root(file_sha256: &BTreeMap<String, String>) -> String {
    if file_sha256.is_empty() {
        return sha256_hex(b"empty-evidence-bundle");
    }
    let mut layer: Vec<String> = file_sha256
        .iter()
        .map(|(path, digest)| sha256_hex(format!("leaf:{path}:{digest}").as_bytes()))
        .collect();

    while layer.len() > 1 {
        let mut next = Vec::with_capacity((layer.len() + 1) / 2);
        let mut i = 0;
        while i < layer.len() {
            let left = &layer[i];
            let right = if i + 1 < layer.len() { &layer[i + 1] } else { left };
            next.push(sha256_hex(format!("node:{left}:{right}").as_bytes()));
            i += 2;
        }
        layer = next;
    }
    layer.pop().unwrap()
}

/// Indexes every artifact listed in `manifest.json` on disk, verifies its exact byte length
/// and SHA-256 digest, and emits a deterministic `EvidenceIndexReport` with Merkle root.
pub fn build_evidence_index(bundle_dir: &Path) -> Result<EvidenceIndexReport, VerifyError> {
    let manifest_path = bundle_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path).map_err(|e| VerifyError::Io {
        path: manifest_path.display().to_string(),
        reason: e.to_string(),
    })?;
    let manifest: AcceptanceBundleManifest = serde_json::from_str(&raw).map_err(|e| {
        VerifyError::Parse {
            file: "manifest.json".to_string(),
            reason: e.to_string(),
        }
    })?;

    let mut files = Vec::with_capacity(manifest.file_sha256.len());
    let mut all_ok = true;

    for (rel, expected_hash) in &manifest.file_sha256 {
        let full = bundle_dir.join(rel);
        let bytes = fs::read(&full).map_err(|e| VerifyError::Io {
            path: full.display().to_string(),
            reason: e.to_string(),
        })?;
        let actual = sha256_hex(&bytes);
        let matched = &actual == expected_hash;
        if !matched {
            all_ok = false;
        }
        files.push(EvidenceFileEntry {
            relative_path: rel.clone(),
            byte_len: bytes.len() as u64,
            sha256: actual,
            matches_manifest: matched,
        });
    }

    let merkle_root_sha256 = compute_manifest_merkle_root(&manifest.file_sha256);

    Ok(EvidenceIndexReport {
        schema_version: 1,
        source_revision: manifest.source_revision,
        merkle_root_sha256,
        total_files: files.len(),
        all_hashes_match: all_ok,
        all_gates_passed: manifest.all_gates_passed,
        gates: manifest.gates,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merkle_root_is_deterministic_and_sensitive_to_edits() {
        let mut m = BTreeMap::new();
        m.insert("a.json".to_string(), "1111".to_string());
        m.insert("b.json".to_string(), "2222".to_string());
        m.insert("c.json".to_string(), "3333".to_string());
        let r1 = compute_manifest_merkle_root(&m);
        let r2 = compute_manifest_merkle_root(&m);
        assert_eq!(r1, r2);

        m.insert("b.json".to_string(), "2223".to_string());
        let r3 = compute_manifest_merkle_root(&m);
        assert_ne!(r1, r3);
    }
}
