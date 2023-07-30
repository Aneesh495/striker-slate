use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_math::sha256_hex;

use crate::features::{CAND_FEAT_DIM, COIN_FEAT_DIM, GLOBAL_FEAT_DIM};
use crate::splits::SplitRegistryV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedTrajectoryRecord {
    pub layout_id: String,
    pub layout_hash: String,
    pub split_tag: String,
    pub coin_features: Vec<[f32; COIN_FEAT_DIM]>,
    pub global_features: [f32; GLOBAL_FEAT_DIM],
    pub candidate_features: Vec<[f32; CAND_FEAT_DIM]>,
    pub target_policy_probs: Vec<f32>,
    pub target_value: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayDatasetShard {
    pub schema_version: u32,
    pub split_registry_seed: u64,
    pub split_hash: String,
    pub records_sha256: String,
    pub records: Vec<SerializedTrajectoryRecord>,
}

/// Serializes self-play training trajectories into a JSON shard bound to a frozen
/// train/val `SplitRegistryV1` digest, rejecting any layout overlapping `held_out_test`.
pub fn save_verified_trajectory_shard(
    path: &Path,
    splits: &SplitRegistryV1,
    split_tag: &str,
    records: Vec<SerializedTrajectoryRecord>,
) -> Result<ReplayDatasetShard, String> {
    if !splits.verify_disjoint() {
        return Err("split registry failed disjointness verification".to_string());
    }
    let test_hashes: std::collections::HashSet<&str> = splits
        .held_out_test
        .iter()
        .map(|l| l.layout_hash.as_str())
        .collect();
    for rec in &records {
        if split_tag != "held_out_test" && test_hashes.contains(rec.layout_hash.as_str()) {
            return Err(format!(
                "split leakage detected: layout {} belongs to held_out_test",
                rec.layout_id
            ));
        }
    }

    let split_hash = match split_tag {
        "train" => splits.train_hash.clone(),
        "val" => splits.val_hash.clone(),
        "held_out_test" => splits.held_out_test_hash.clone(),
        other => return Err(format!("unknown split_tag `{other}`")),
    };

    let rec_bytes = serde_json::to_vec(&records).map_err(|e| e.to_string())?;
    let shard = ReplayDatasetShard {
        schema_version: 1,
        split_registry_seed: splits.split_seed,
        split_hash,
        records_sha256: sha256_hex(&rec_bytes),
        records,
    };

    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(path, serde_json::to_vec_pretty(&shard).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(shard)
}

pub fn load_verified_trajectory_shard(path: &Path) -> Result<ReplayDatasetShard, String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let shard: ReplayDatasetShard = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let rec_bytes = serde_json::to_vec(&shard.records).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&rec_bytes);
    if actual != shard.records_sha256 {
        return Err("trajectory shard integrity hash mismatch".to_string());
    }
    Ok(shard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn trajectory_shard_rejects_held_out_leakage_and_verifies_roundtrip() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 42, 6, 4, 4);
        let leaked = SerializedTrajectoryRecord {
            layout_id: splits.held_out_test[0].id.clone(),
            layout_hash: splits.held_out_test[0].layout_hash.clone(),
            split_tag: "train".to_string(),
            coin_features: vec![],
            global_features: [0.0; GLOBAL_FEAT_DIM],
            candidate_features: vec![],
            target_policy_probs: vec![1.0],
            target_value: 0.2,
        };
        let p = std::env::temp_dir().join("ss_traj_shard_test.json");
        assert!(save_verified_trajectory_shard(&p, &splits, "train", vec![leaked]).is_err());

        let clean = SerializedTrajectoryRecord {
            layout_id: splits.train[0].id.clone(),
            layout_hash: splits.train[0].layout_hash.clone(),
            split_tag: "train".to_string(),
            coin_features: vec![],
            global_features: [0.0; GLOBAL_FEAT_DIM],
            candidate_features: vec![],
            target_policy_probs: vec![1.0],
            target_value: 0.2,
        };
        let saved = save_verified_trajectory_shard(&p, &splits, "train", vec![clean]).unwrap();
        let loaded = load_verified_trajectory_shard(&p).unwrap();
        assert_eq!(loaded.records_sha256, saved.records_sha256);
        let _ = fs::remove_file(&p);
    }
}
