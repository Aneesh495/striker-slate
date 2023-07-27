use serde::{Deserialize, Serialize};
use ss_math::Fixed;
use ss_physics::SurfaceProfile;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AmbientBoardCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub powder_coat_grams: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbientAdjustedSurface {
    pub base_label: String,
    pub condition: AmbientBoardCondition,
    pub humidity_drag_multiplier: f64,
    pub wood_restitution_offset: f64,
    pub adjusted_profile: SurfaceProfile,
}

/// Models how indoor humidity and boric powder mass shift kinetic friction
/// and rosewood frame restitution relative to nominal ICF climate specs.
pub fn adjust_surface_for_ambient(
    base: &SurfaceProfile,
    cond: AmbientBoardCondition,
) -> AmbientAdjustedSurface {
    let rh = cond.relative_humidity_pct.clamp(10.0, 95.0);
    let temp = cond.temperature_c.clamp(5.0, 45.0);
    let powder = cond.powder_coat_grams.clamp(0.0, 20.0);

    // Above 55% RH, plywood moisture & powder clumping elevate sliding friction noticeably.
    let excess_rh = (rh - 50.0).max(0.0) / 45.0;
    let powder_relief = 1.0 - 0.16 * (powder / 10.0).min(1.0);
    let drag_mult = (1.0 + 0.34 * excess_rh * excess_rh) * powder_relief;

    // Cooler/damped wood lowers cushion restitution slightly.
    let rest_delta = -0.04 * excess_rh + 0.0008 * (temp - 24.0);

    let mut prof = base.clone();
    prof.label = format!("{} [RH {:.0}% {:.0}C]", base.label, rh, temp);
    prof.mu_kinetic_striker =
        Fixed::from_f64((base.mu_kinetic_striker.to_f64() * drag_mult).clamp(0.05, 0.45));
    prof.mu_kinetic_coin =
        Fixed::from_f64((base.mu_kinetic_coin.to_f64() * drag_mult).clamp(0.05, 0.55));
    prof.restitution_rail =
        Fixed::from_f64((base.restitution_rail.to_f64() + rest_delta).clamp(0.45, 0.96));

    AmbientAdjustedSurface {
        base_label: base.label.clone(),
        condition: cond,
        humidity_drag_multiplier: drag_mult,
        wood_restitution_offset: rest_delta,
        adjusted_profile: prof,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_humidity_increases_friction_and_softens_wood_rebound() {
        let base = SurfaceProfile::tournament_powdered();
        let humid = adjust_surface_for_ambient(
            &base,
            AmbientBoardCondition {
                temperature_c: 29.0,
                relative_humidity_pct: 84.0,
                powder_coat_grams: 2.0,
            },
        );
        assert!(humid.adjusted_profile.mu_kinetic_striker > base.mu_kinetic_striker);
        assert!(humid.adjusted_profile.restitution_rail < base.restitution_rail);
    }
}
