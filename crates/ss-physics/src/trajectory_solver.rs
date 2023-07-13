use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};
use ss_rules::{baseline_world_pos, BoardSpec, Seat, ShotIntent, RULES_SCHEMA_VERSION};

use crate::geometry::pocket_centers;
use crate::surface::SurfaceProfile;

/// Physics-informed inverse cut-shot solver computing exact launch speed and angle
/// accounting for kinetic sliding deceleration before and after impact, mass ratio
/// transfer, and disk restitution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InverseShotSolution {
    pub intent: ShotIntent,
    pub cut_angle_deg: f64,
    pub ghost_pos_cm: (f64, f64),
    pub striker_pre_impact_speed: f64,
    pub target_post_impact_speed: f64,
}

pub fn solve_inverse_cut_shot(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    seat: Seat,
    baseline_s_cm: f64,
    coin_pos: Vec2Fx,
    pocket_index: usize,
    pocket_exit_margin_cm_s: f64,
) -> Option<InverseShotSolution> {
    let pk = *pocket_centers(spec).get(pocket_index)?;
    let (cx, cy) = coin_pos.to_f64_pair();
    let (px, py) = pk.to_f64_pair();
    let d_cp = (px - cx).hypot(py - cy);
    if d_cp < 1e-4 {
        return None;
    }
    let ux = (px - cx) / d_cp;
    let uy = (py - cy) / d_cp;

    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();
    let gx = cx - ux * sum_r;
    let gy = cy - uy * sum_r;
    let lim = (spec.half_board_cm - spec.striker_radius_cm).to_f64();
    if gx.abs() > lim || gy.abs() > lim {
        return None;
    }

    let s_fx = Fixed::from_f64(baseline_s_cm);
    let s_pos = baseline_world_pos(spec, seat, s_fx);
    let (sx, sy) = s_pos.to_f64_pair();
    let dx = gx - sx;
    let dy = gy - sy;
    let d_sg = dx.hypot(dy);
    if d_sg < 1.0 {
        return None;
    }
    let vx = dx / d_sg;
    let vy = dy / d_sg;
    let cos_cut = (vx * ux + vy * uy).clamp(-1.0, 1.0);
    if cos_cut < 0.2 {
        return None;
    }

    let g = surface.gravity_cm_s2.to_f64();
    let mu_c = surface.mu_kinetic_coin.to_f64();
    let mu_s = surface.mu_kinetic_striker.to_f64();
    let e = surface.restitution_disk.to_f64();
    let m1 = spec.striker_mass_g.to_f64();
    let m2 = spec.coin_mass_g.to_f64();

    // Required coin post-impact speed so it reaches pocket with `pocket_exit_margin_cm_s`
    let v_coin_req = (pocket_exit_margin_cm_s * pocket_exit_margin_cm_s + 2.0 * mu_c * g * d_cp).sqrt();
    // Impulse transfer along line of centers: v2 = (1 + e) * m1 / (m1 + m2) * (v1_pre * cos_cut)
    let transfer = ((1.0 + e) * m1 / (m1 + m2)) * cos_cut;
    let v1_pre = v_coin_req / transfer.max(0.1);
    let v1_launch = (v1_pre * v1_pre + 2.0 * mu_s * g * d_sg).sqrt().clamp(25.0, 415.0);

    Some(InverseShotSolution {
        intent: ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat,
            baseline_s_cm: s_fx,
            aim_angle_rad: Fixed::from_f64(vy.atan2(vx)),
            power_speed_cm_s: Fixed::from_f64(v1_launch),
            claim_queen: false,
        },
        cut_angle_deg: cos_cut.acos().to_degrees(),
        ghost_pos_cm: (gx, gy),
        striker_pre_impact_speed: v1_pre,
        target_post_impact_speed: v_coin_req,
    })
}
