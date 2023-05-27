use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_math::sha256_hex;

use crate::features::GLOBAL_FEAT_DIM;
use crate::splits::SplitRegistryV1;

/// Running mean/std feature scaler computed exclusively on the frozen `train` split.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureScaler {
    pub mean: [f32; GLOBAL_FEAT_DIM],
    pub inv_std: [f32; GLOBAL_FEAT_DIM],
    pub train_split_hash: String,
}

impl FeatureScaler {
    pub fn identity(train_split_hash: &str) -> Self {
        Self {
            mean: [0.0; GLOBAL_FEAT_DIM],
            inv_std: [1.0; GLOBAL_FEAT_DIM],
            train_split_hash: train_split_hash.to_string(),
        }
    }

    pub fn normalize(&self, global: &[f32; GLOBAL_FEAT_DIM]) -> [f32; GLOBAL_FEAT_DIM] {
        let mut out = [0.0_f32; GLOBAL_FEAT_DIM];
        for i in 0..GLOBAL_FEAT_DIM {
            out[i] = (global[i] - self.mean[i]) * self.inv_std[i];
        }
        out
    }
}

/// Exports frozen split metadata and layout hashes as a deterministic JSONL manifest
/// without leaking test positions into training artifacts.
pub fn export_split_manifest_jsonl(path: &Path, splits: &SplitRegistryV1) -> std::io::Result<String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    let mut digest_buf = String::new();

    for (split_name, list) in [
        ("train", &splits.train),
        ("val", &splits.val),
        ("held_out_test", &splits.held_out_test),
    ] {
        for lay in list {
            let row = serde_json::json!({
                "split": split_name,
                "id": lay.id,
                "stage": lay.stage,
                "category": lay.category,
                "layout_hash": lay.layout_hash,
            });
            let line = serde_json::to_string(&row)?;
            writeln!(w, "{line}")?;
            digest_buf.push_str(&lay.layout_hash);
        }
    }
    w.flush()?;
    Ok(sha256_hex(digest_buf.as_bytes()))
}
