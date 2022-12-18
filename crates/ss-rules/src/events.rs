use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};

use crate::board::{PieceColor, PieceId, Seat};
use crate::error::RulesError;
use crate::spec::{BoardSpec, RulesProfile, RULES_SCHEMA_VERSION};

/// Deterministic player/bot shot command sent before physics execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotIntent {
    pub schema_version: u32,
    pub seat: Seat,
    pub baseline_s_cm: Fixed,
    pub aim_angle_rad: Fixed,
    pub power_speed_cm_s: Fixed,
    /// Optional explicit queen-cover intention metadata (verified against rule state).
    pub claim_queen: bool,
}

impl ShotIntent {
    pub fn validate(&self, _spec: &BoardSpec, profile: &RulesProfile) -> Result<(), RulesError> {
        if self.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        if self.power_speed_cm_s < profile.min_striker_speed_cm_s
            || self.power_speed_cm_s > profile.max_striker_speed_cm_s
        {
            return Err(RulesError::InvalidShotIntent {
                field: "power_speed_cm_s",
                reason: format!(
                    "speed {:.2} cm/s outside [{:.2}, {:.2}]",
                    self.power_speed_cm_s.to_f64(),
                    profile.min_striker_speed_cm_s.to_f64(),
                    profile.max_striker_speed_cm_s.to_f64()
                ),
            });
        }
        if self.aim_angle_rad.abs() > Fixed::PI + Fixed::EPSILON {
            return Err(RulesError::InvalidShotIntent {
                field: "aim_angle_rad",
                reason: "angle must be wrapped within [-pi, pi]".to_string(),
            });
        }
        Ok(())
    }
}

/// Ordered record of a carromman pocketed during a single shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PocketedPieceEvent {
    pub piece_id: PieceId,
    pub color: PieceColor,
    pub pocket_index: u8,
    pub time_s: Fixed,
}

/// Record of striker falling into a pocket (due/fault).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrikerPocketEvent {
    pub pocket_index: u8,
    pub time_s: Fixed,
}

/// Rule-relevant contact summary extracted from physics simulation without geometry leakage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactSummary {
    pub first_coin_hit: Option<PieceId>,
    pub total_coin_contacts: u32,
    pub total_rail_contacts: u32,
    pub max_speed_cm_s: Fixed,
    pub pack_disturbed: bool,
}

/// Output contract consumed by `ss-rules` after a shot concludes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicsShotOutcome {
    pub schema_version: u32,
    pub final_positions: [(PieceId, bool, Vec2Fx); PieceId::TOTAL_PIECES],
    pub pocketed_pieces: Vec<PocketedPieceEvent>,
    pub striker_pocketed: Option<StrikerPocketEvent>,
    pub contact_summary: ContactSummary,
    pub trace_hash: String,
}
