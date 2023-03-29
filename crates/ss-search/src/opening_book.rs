use serde::{Deserialize, Serialize};
use ss_math::Fixed;
use ss_physics::SurfaceProfileKind;
use ss_rules::{Seat, ShotIntent, RULES_SCHEMA_VERSION};

/// Curated ICF break-shot parameters calibrated across board friction profiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakBookEntry {
    pub label: String,
    pub surface: SurfaceProfileKind,
    pub baseline_offset_cm: f64,
    pub target_offset_x_cm: f64,
    pub speed_cm_s: f64,
}

pub fn default_break_book() -> Vec<BreakBookEntry> {
    vec![
        BreakBookEntry {
            label: "Center Y-Split (Fast Powder)".to_string(),
            surface: SurfaceProfileKind::TournamentPowdered,
            baseline_offset_cm: 0.0,
            target_offset_x_cm: 0.45,
            speed_cm_s: 315.0,
        },
        BreakBookEntry {
            label: "Off-Center Wing Cut (Fast Powder)".to_string(),
            surface: SurfaceProfileKind::TournamentPowdered,
            baseline_offset_cm: 9.5,
            target_offset_x_cm: -1.35,
            speed_cm_s: 340.0,
        },
        BreakBookEntry {
            label: "Heavy Center Punch (Club Standard)".to_string(),
            surface: SurfaceProfileKind::ClubStandard,
            baseline_offset_cm: -4.0,
            target_offset_x_cm: 0.65,
            speed_cm_s: 355.0,
        },
        BreakBookEntry {
            label: "High-Power Scatter (Worn Dry)".to_string(),
            surface: SurfaceProfileKind::WornDry,
            baseline_offset_cm: 5.0,
            target_offset_x_cm: -0.90,
            speed_cm_s: 390.0,
        },
    ]
}

impl BreakBookEntry {
    pub fn to_shot_intent(&self, seat: Seat, baseline_center_offset_cm: f64) -> ShotIntent {
        let s = self.baseline_offset_cm;
        let dx = self.target_offset_x_cm - s;
        let dy = baseline_center_offset_cm;
        let local_angle = dy.atan2(dx);
        let seat_rot = match seat {
            Seat::South => 0.0,
            Seat::East => core::f64::consts::FRAC_PI_2,
            Seat::North => core::f64::consts::PI,
            Seat::West => -core::f64::consts::FRAC_PI_2,
        };
        ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat,
            baseline_s_cm: Fixed::from_f64(s),
            aim_angle_rad: Fixed::wrap_angle(Fixed::from_f64(local_angle + seat_rot)),
            power_speed_cm_s: Fixed::from_f64(self.speed_cm_s),
            claim_queen: false,
        }
    }
}
