use serde::{Deserialize, Serialize};
use ss_math::Fixed;

use crate::error::RulesError;

pub const RULES_SCHEMA_VERSION: u32 = 1;

/// Supported Carrom game modes exposed in CLI, server, and UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameMode {
    LocalHotSeat,
    PrivateOnlinePvp,
    SoloPve,
    TrainingPuzzle,
    BotVsBot,
}

impl GameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalHotSeat => "local",
            Self::PrivateOnlinePvp => "pvp",
            Self::SoloPve => "pve",
            Self::TrainingPuzzle => "training",
            Self::BotVsBot => "bot-vs-bot",
        }
    }
}

/// Rules profile identifier distinguishing pinned ICF competition rules from casual variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RulesProfileKind {
    IcfOfficial,
    CasualFreestyle,
    CasualFast,
    TrainingPuzzle,
}

/// Official ICF board geometry and mass specifications in centimeters and grams.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardSpec {
    pub schema_version: u32,
    pub playing_surface_cm: Fixed,
    pub half_board_cm: Fixed,
    pub pocket_diameter_cm: Fixed,
    pub pocket_radius_cm: Fixed,
    pub pocket_center_offset_cm: Fixed,
    pub corner_inner_radius_cm: Fixed,
    pub coin_diameter_cm: Fixed,
    pub coin_radius_cm: Fixed,
    pub coin_mass_g: Fixed,
    pub striker_diameter_cm: Fixed,
    pub striker_radius_cm: Fixed,
    pub striker_mass_g: Fixed,
    pub baseline_length_cm: Fixed,
    pub baseline_half_len_cm: Fixed,
    pub baseline_center_offset_cm: Fixed,
    pub baseline_band_width_cm: Fixed,
    pub base_circle_radius_cm: Fixed,
    pub center_circle_radius_cm: Fixed,
    pub outer_circle_radius_cm: Fixed,
}

impl BoardSpec {
    /// Pinned Indian Carrom Federation (ICF) tournament geometry.
    pub fn icf_standard() -> Self {
        let playing_surface = Fixed::from_f64(74.0);
        let half_board = Fixed::from_f64(37.0);
        let pocket_dia = Fixed::from_f64(4.45);
        let pocket_r = Fixed::from_f64(2.225);
        // Pocket center positioned so outer edge sits 0.375 cm inside the 37.0 cm wall
        let pocket_center = Fixed::from_f64(34.40);
        let coin_dia = Fixed::from_f64(3.10);
        let coin_r = Fixed::from_f64(1.55);
        let striker_dia = Fixed::from_f64(4.10);
        let striker_r = Fixed::from_f64(2.05);
        let baseline_len = Fixed::from_f64(47.0);
        // Outer baseline at 10.15 cm from frame edge, band width 3.18 cm => centerline at 37 - 10.15 - 1.59 = 25.26 cm
        let baseline_center = Fixed::from_f64(25.26);
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            playing_surface_cm: playing_surface,
            half_board_cm: half_board,
            pocket_diameter_cm: pocket_dia,
            pocket_radius_cm: pocket_r,
            pocket_center_offset_cm: pocket_center,
            corner_inner_radius_cm: Fixed::from_f64(2.60),
            coin_diameter_cm: coin_dia,
            coin_radius_cm: coin_r,
            coin_mass_g: Fixed::from_f64(5.375),
            striker_diameter_cm: striker_dia,
            striker_radius_cm: striker_r,
            striker_mass_g: Fixed::from_f64(15.0),
            baseline_length_cm: baseline_len,
            baseline_half_len_cm: Fixed::from_f64(23.50),
            baseline_center_offset_cm: baseline_center,
            baseline_band_width_cm: Fixed::from_f64(3.18),
            base_circle_radius_cm: Fixed::from_f64(1.59),
            center_circle_radius_cm: Fixed::from_f64(1.59),
            outer_circle_radius_cm: Fixed::from_f64(8.50),
        }
    }

    /// Validates physical geometry bounds before simulation or rule evaluation.
    pub fn validate(&self) -> Result<(), RulesError> {
        if self.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        let ps = self.playing_surface_cm.to_f64();
        if !(73.50..=74.05).contains(&ps) {
            return Err(RulesError::InvalidConfig {
                field: "playing_surface_cm",
                reason: format!("ICF requires 73.50..=74.00 cm, got {ps:.3}"),
            });
        }
        if self.coin_radius_cm <= Fixed::ZERO || self.striker_radius_cm <= self.coin_radius_cm {
            return Err(RulesError::InvalidConfig {
                field: "striker_radius_cm",
                reason: "striker radius must exceed coin radius".to_string(),
            });
        }
        if self.pocket_radius_cm <= self.striker_radius_cm {
            return Err(RulesError::InvalidConfig {
                field: "pocket_radius_cm",
                reason: "pocket radius must exceed striker radius".to_string(),
            });
        }
        if self.coin_mass_g <= Fixed::ZERO || self.striker_mass_g <= self.coin_mass_g {
            return Err(RulesError::InvalidConfig {
                field: "striker_mass_g",
                reason: "striker mass must be positive and heavier than carrommen".to_string(),
            });
        }
        Ok(())
    }
}

/// Rules configuration distinguishing competition ICF laws from labeled casual modes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesProfile {
    pub schema_version: u32,
    pub kind: RulesProfileKind,
    pub label: String,
    pub is_competition_official: bool,
    pub queen_requires_prior_own_coin: bool,
    pub queen_bonus_points: u32,
    pub queen_score_cap: u32,
    pub target_match_points: u32,
    pub max_boards_per_match: u32,
    pub break_attempts_limit: u32,
    pub forgive_partial_base_circle_overlap: bool,
    pub forfeit_board_if_last_coin_with_uncovered_queen: bool,
    pub doubles_enabled: bool,
    pub max_striker_speed_cm_s: Fixed,
    pub min_striker_speed_cm_s: Fixed,
    pub shot_clock_secs: u32,
}

impl RulesProfile {
    /// Pinned Indian Carrom Federation (ICF) official competition profile (singles or doubles).
    pub fn icf_official(doubles: bool) -> Self {
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            kind: RulesProfileKind::IcfOfficial,
            label: if doubles {
                "ICF Official Competition (Doubles)".to_string()
            } else {
                "ICF Official Competition (Singles)".to_string()
            },
            is_competition_official: true,
            queen_requires_prior_own_coin: true,
            queen_bonus_points: 3,
            queen_score_cap: 22,
            target_match_points: 29,
            max_boards_per_match: 8,
            break_attempts_limit: 3,
            forgive_partial_base_circle_overlap: false,
            forfeit_board_if_last_coin_with_uncovered_queen: true,
            doubles_enabled: doubles,
            max_striker_speed_cm_s: Fixed::from_f64(420.0),
            min_striker_speed_cm_s: Fixed::from_f64(18.0),
            shot_clock_secs: 10,
        }
    }

    /// Clearly labeled casual alternative relaxing strict base-circle moon-cut & 22-pt cap.
    pub fn casual_freestyle(doubles: bool) -> Self {
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            kind: RulesProfileKind::CasualFreestyle,
            label: "Casual Freestyle (Non-ICF)".to_string(),
            is_competition_official: false,
            queen_requires_prior_own_coin: false,
            queen_bonus_points: 3,
            queen_score_cap: 100,
            target_match_points: 25,
            max_boards_per_match: 10,
            break_attempts_limit: 1,
            forgive_partial_base_circle_overlap: true,
            forfeit_board_if_last_coin_with_uncovered_queen: false,
            doubles_enabled: doubles,
            max_striker_speed_cm_s: Fixed::from_f64(450.0),
            min_striker_speed_cm_s: Fixed::from_f64(12.0),
            shot_clock_secs: 30,
        }
    }

    /// Short casual match preset (5 boards, 15 points).
    pub fn casual_fast() -> Self {
        let mut p = Self::casual_freestyle(false);
        p.kind = RulesProfileKind::CasualFast;
        p.label = "Casual Fast 15 (Non-ICF)".to_string();
        p.target_match_points = 15;
        p.max_boards_per_match = 5;
        p
    }

    /// Training / puzzle preset with relaxed shot clock.
    pub fn training_puzzle() -> Self {
        let mut p = Self::icf_official(false);
        p.kind = RulesProfileKind::TrainingPuzzle;
        p.label = "Training & Puzzle Mode".to_string();
        p.is_competition_official = false;
        p.shot_clock_secs = 0;
        p
    }

    pub fn validate(&self) -> Result<(), RulesError> {
        if self.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        if self.target_match_points == 0 || self.max_boards_per_match == 0 {
            return Err(RulesError::InvalidConfig {
                field: "target_match_points",
                reason: "match points and board limit must be positive".to_string(),
            });
        }
        if self.min_striker_speed_cm_s <= Fixed::ZERO
            || self.max_striker_speed_cm_s <= self.min_striker_speed_cm_s
        {
            return Err(RulesError::InvalidConfig {
                field: "max_striker_speed_cm_s",
                reason: "max speed must exceed min speed".to_string(),
            });
        }
        if self.break_attempts_limit == 0 {
            return Err(RulesError::InvalidConfig {
                field: "break_attempts_limit",
                reason: "break attempts limit must be >= 1".to_string(),
            });
        }
        Ok(())
    }
}
