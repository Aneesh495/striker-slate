use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::network::PolicyValueNet;

pub const MODEL_REGISTRY_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelCheckpointMetadata {
    pub schema_version: u32,
    pub model_id: String,
    pub architecture: String,
    pub seed: u64,
    pub epochs_trained: usize,
    pub validation_win_rate: f64,
    pub held_out_win_rate: f64,
    pub parameter_count: usize,
    pub weights_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelArtifactBundle {
    pub metadata: ModelCheckpointMetadata,
    pub net: PolicyValueNet,
}

impl ModelArtifactBundle {
    pub fn package(
        model_id: &str,
        seed: u64,
        epochs_trained: usize,
        validation_win_rate: f64,
        held_out_win_rate: f64,
        net: PolicyValueNet,
    ) -> Result<Self, String> {
        let weights_sha256 = net.weights_sha256();
        let parameter_count = net.total_parameters();
        Ok(Self {
            metadata: ModelCheckpointMetadata {
                schema_version: MODEL_REGISTRY_SCHEMA,
                model_id: model_id.to_string(),
                architecture: "DeepSets+ResidualPolicyValueNet".to_string(),
                seed,
                epochs_trained,
                validation_win_rate,
                held_out_win_rate,
                parameter_count,
                weights_sha256,
            },
            net,
        })
    }

    pub fn save_json(&self, path: &Path) -> Result<(), String> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, bytes).map_err(|e| e.to_string())
    }

    pub fn load_and_verify_json(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let bundle: Self = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        if bundle.metadata.schema_version != MODEL_REGISTRY_SCHEMA {
            return Err("unsupported model checkpoint schema version".to_string());
        }
        let actual = bundle.net.weights_sha256();
        if actual != bundle.metadata.weights_sha256 {
            return Err("model checkpoint weight SHA-256 mismatch".to_string());
        }
        Ok(bundle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_registry_round_trip_verifies_weights_digest() {
        let net = PolicyValueNet::random_init(42);
        let bundle = ModelArtifactBundle::package("ds-seed-42", 42, 6, 0.72, 0.69, net).unwrap();
        let tmp = std::env::temp_dir().join("ss_model_registry_test.json");
        bundle.save_json(&tmp).unwrap();
        let loaded = ModelArtifactBundle::load_and_verify_json(&tmp).unwrap();
        assert_eq!(loaded.metadata.weights_sha256, bundle.metadata.weights_sha256);
        let _ = fs::remove_file(&tmp);
    }
}
