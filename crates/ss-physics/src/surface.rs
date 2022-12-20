use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};

use crate::error::PhysicsError;

pub const PHYSICS_SCHEMA_VERSION: u32 = 1;

/// Predefined surface friction and restitution presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceProfileKind {
    TournamentPowdered,
    ClubStandard,
    WornDry,
    ZeroFrictionElastic,
    CustomVariation,
}

/// Physical surface and restitution constants for a Carrom board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceProfile {
    pub schema_version: u32,
    pub kind: SurfaceProfileKind,
    pub label: String,
    pub gravity_cm_s2: Fixed,
    pub mu_kinetic_coin: Fixed,
    pub mu_kinetic_striker: Fixed,
    pub restitution_disk: Fixed,
    pub restitution_rail: Fixed,
    pub contact_friction_mu: Fixed,
    /// Optional spatial friction modulation amplitude (0 = uniform surface).
    pub spatial_variation_amp: Fixed,
    pub spatial_variation_freq: Fixed,
    /// Linear drag coefficient (1/s) capturing subtle air/powder shear.
    pub linear_drag_per_s: Fixed,
    pub stop_speed_threshold_cm_s: Fixed,
}

impl SurfaceProfile {
    /// Fast, freshly boric-powdered ICF tournament board (~3.5+ striker runs).
    pub fn tournament_powdered() -> Self {
        Self {
            schema_version: PHYSICS_SCHEMA_VERSION,
            kind: SurfaceProfileKind::TournamentPowdered,
            label: "Tournament Powdered (Fast)".to_string(),
            gravity_cm_s2: Fixed::from_f64(981.0),
            mu_kinetic_coin: Fixed::from_f64(0.115),
            mu_kinetic_striker: Fixed::from_f64(0.085),
            restitution_disk: Fixed::from_f64(0.935),
            restitution_rail: Fixed::from_f64(0.840),
            contact_friction_mu: Fixed::from_f64(0.06),
            spatial_variation_amp: Fixed::ZERO,
            spatial_variation_freq: Fixed::from_f64(0.18),
            linear_drag_per_s: Fixed::from_f64(0.02),
            stop_speed_threshold_cm_s: Fixed::from_f64(0.35),
        }
    }

    /// Standard club plywood board with moderate friction.
    pub fn club_standard() -> Self {
        Self {
            schema_version: PHYSICS_SCHEMA_VERSION,
            kind: SurfaceProfileKind::ClubStandard,
            label: "Club Standard".to_string(),
            gravity_cm_s2: Fixed::from_f64(981.0),
            mu_kinetic_coin: Fixed::from_f64(0.145),
            mu_kinetic_striker: Fixed::from_f64(0.110),
            restitution_disk: Fixed::from_f64(0.915),
            restitution_rail: Fixed::from_f64(0.800),
            contact_friction_mu: Fixed::from_f64(0.08),
            spatial_variation_amp: Fixed::ZERO,
            spatial_variation_freq: Fixed::from_f64(0.18),
            linear_drag_per_s: Fixed::from_f64(0.03),
            stop_speed_threshold_cm_s: Fixed::from_f64(0.40),
        }
    }

    /// Worn, dry board surface with higher sliding friction and dampened rails.
    pub fn worn_dry() -> Self {
        Self {
            schema_version: PHYSICS_SCHEMA_VERSION,
            kind: SurfaceProfileKind::WornDry,
            label: "Worn Dry (High Friction)".to_string(),
            gravity_cm_s2: Fixed::from_f64(981.0),
            mu_kinetic_coin: Fixed::from_f64(0.210),
            mu_kinetic_striker: Fixed::from_f64(0.165),
            restitution_disk: Fixed::from_f64(0.880),
            restitution_rail: Fixed::from_f64(0.740),
            contact_friction_mu: Fixed::from_f64(0.11),
            spatial_variation_amp: Fixed::from_f64(0.08),
            spatial_variation_freq: Fixed::from_f64(0.22),
            linear_drag_per_s: Fixed::from_f64(0.05),
            stop_speed_threshold_cm_s: Fixed::from_f64(0.45),
        }
    }

    /// Idealized frictionless elastic setup used for oracle energy-conservation tests.
    pub fn zero_friction_elastic() -> Self {
        Self {
            schema_version: PHYSICS_SCHEMA_VERSION,
            kind: SurfaceProfileKind::ZeroFrictionElastic,
            label: "Zero-Friction Elastic Reference".to_string(),
            gravity_cm_s2: Fixed::from_f64(981.0),
            mu_kinetic_coin: Fixed::ZERO,
            mu_kinetic_striker: Fixed::ZERO,
            restitution_disk: Fixed::ONE,
            restitution_rail: Fixed::ONE,
            contact_friction_mu: Fixed::ZERO,
            spatial_variation_amp: Fixed::ZERO,
            spatial_variation_freq: Fixed::ZERO,
            linear_drag_per_s: Fixed::ZERO,
            stop_speed_threshold_cm_s: Fixed::from_f64(0.01),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicsError> {
        if self.schema_version != PHYSICS_SCHEMA_VERSION {
            return Err(PhysicsError::UnsupportedSchemaVersion {
                expected: PHYSICS_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        if self.gravity_cm_s2 <= Fixed::ZERO {
            return Err(PhysicsError::InvalidConfig {
                field: "gravity_cm_s2",
                reason: "gravity must be positive".to_string(),
            });
        }
        if self.mu_kinetic_coin < Fixed::ZERO || self.mu_kinetic_striker < Fixed::ZERO {
            return Err(PhysicsError::InvalidConfig {
                field: "mu_kinetic",
                reason: "friction cannot be negative".to_string(),
            });
        }
        if self.restitution_disk < Fixed::ZERO
            || self.restitution_disk > Fixed::ONE
            || self.restitution_rail < Fixed::ZERO
            || self.restitution_rail > Fixed::ONE
        {
            return Err(PhysicsError::InvalidConfig {
                field: "restitution",
                reason: "restitution must lie in [0, 1]".to_string(),
            });
        }
        if self.spatial_variation_amp.abs() >= Fixed::from_f64(0.5) {
            return Err(PhysicsError::InvalidConfig {
                field: "spatial_variation_amp",
                reason: "spatial friction modulation must stay within (-0.5, 0.5)".to_string(),
            });
        }
        Ok(())
    }
}

/// Evaluates deterministic spatially varying surface friction factor around a position.
#[derive(Debug, Clone)]
pub struct SurfaceField {
    profile: SurfaceProfile,
}

impl SurfaceField {
    pub fn new(profile: SurfaceProfile) -> Self {
        Self { profile }
    }

    pub fn profile(&self) -> &SurfaceProfile {
        &self.profile
    }

    /// Computes effective deceleration magnitude `a = mu(x, y) * g` in `cm/s^2`.
    pub fn deceleration_at(&self, pos: Vec2Fx, is_striker: bool) -> Fixed {
        let base_mu = if is_striker {
            self.profile.mu_kinetic_striker
        } else {
            self.profile.mu_kinetic_coin
        };
        if base_mu <= Fixed::ZERO {
            return Fixed::ZERO;
        }
        let factor = if self.profile.spatial_variation_amp == Fixed::ZERO {
            Fixed::ONE
        } else {
            // Smooth anisotropic wood-grain + powder patch modulation
            let freq = self.profile.spatial_variation_freq;
            let wave_x = (pos.x * freq).cos();
            let wave_y = (pos.y * freq).sin();
            Fixed::ONE + self.profile.spatial_variation_amp * (wave_x * wave_y)
        };
        base_mu * self.profile.gravity_cm_s2 * factor
    }
}
