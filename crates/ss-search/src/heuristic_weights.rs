use serde::{Deserialize, Serialize};

/// Tunable linear utility weight vector parameterizing Carrom tactical board evaluation
/// across material differential, Queen cover value, pending dues, and corner hangers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TacticalEvalWeights {
    pub material_per_coin: f64,
    pub queen_covered_bonus: f64,
    pub queen_pending_bonus: f64,
    pub pending_due_penalty: f64,
    pub turn_initiative_bonus: f64,
    pub open_hanger_bonus: f64,
    pub safety_threat_weight: f64,
}

impl Default for TacticalEvalWeights {
    fn default() -> Self {
        Self::icf_standard()
    }
}

impl TacticalEvalWeights {
    pub fn icf_standard() -> Self {
        Self {
            material_per_coin: 5.2,
            queen_covered_bonus: 7.5,
            queen_pending_bonus: 4.2,
            pending_due_penalty: 4.5,
            turn_initiative_bonus: 1.8,
            open_hanger_bonus: 1.15,
            safety_threat_weight: 0.65,
        }
    }

    /// Profile tailored when trailing opponent or racing near 22+ pts where Queen bonus caps out.
    pub fn post_cap_defensive() -> Self {
        Self {
            material_per_coin: 5.6,
            queen_covered_bonus: 0.0,
            queen_pending_bonus: 0.0,
            pending_due_penalty: 5.0,
            turn_initiative_bonus: 2.1,
            open_hanger_bonus: 1.0,
            safety_threat_weight: 1.10,
        }
    }

    pub fn blended(&self, other: &Self, t: f64) -> Self {
        let a = t.clamp(0.0, 1.0);
        let b = 1.0 - a;
        Self {
            material_per_coin: self.material_per_coin * b + other.material_per_coin * a,
            queen_covered_bonus: self.queen_covered_bonus * b + other.queen_covered_bonus * a,
            queen_pending_bonus: self.queen_pending_bonus * b + other.queen_pending_bonus * a,
            pending_due_penalty: self.pending_due_penalty * b + other.pending_due_penalty * a,
            turn_initiative_bonus: self.turn_initiative_bonus * b + other.turn_initiative_bonus * a,
            open_hanger_bonus: self.open_hanger_bonus * b + other.open_hanger_bonus * a,
            safety_threat_weight: self.safety_threat_weight * b + other.safety_threat_weight * a,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_cap_weights_zero_queen_bonus_and_interpolate_linearly() {
        let std_w = TacticalEvalWeights::icf_standard();
        let cap_w = TacticalEvalWeights::post_cap_defensive();
        assert_eq!(cap_w.queen_covered_bonus, 0.0);
        let mid = std_w.blended(&cap_w, 0.5);
        assert!((mid.queen_covered_bonus - 3.75).abs() < 1e-9);
        assert!(mid.safety_threat_weight > std_w.safety_threat_weight);
    }
}
