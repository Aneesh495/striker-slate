use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

/// Closed-form analytical two-body collision & Coulomb stopping predictor
/// (zero time-stepping) for checking exact deflection angles and slide lengths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExactTwoBodyVerification {
    pub impact_parameter_cm: f64,
    pub analytical_coin_speed_cm_s: f64,
    pub analytical_coin_slide_cm: f64,
    pub simulated_coin_slide_cm: f64,
    pub slide_error_cm: f64,
    pub deflection_angle_error_deg: f64,
}

pub fn verify_closed_form_two_body(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    impact_b_cm: f64,
    v_striker_cm_s: f64,
) -> ExactTwoBodyVerification {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surface.clone();
    // Isolate single collision by disabling tangential contact friction for clean central-impulse reference
    cfg.surface.contact_friction_mu = ss_math::Fixed::ZERO;

    let sum_r = (spec.striker_radius_cm + spec.coin_radius_cm).to_f64();
    let b = impact_b_cm.clamp(-sum_r * 0.98, sum_r * 0.98);
    let m1 = spec.striker_mass_g.to_f64();
    let m2 = spec.coin_mass_g.to_f64();
    let e = surface.restitution_disk.to_f64();
    let g = surface.gravity_cm_s2.to_f64();
    let mu_s = surface.mu_kinetic_striker.to_f64();
    let mu_c = surface.mu_kinetic_coin.to_f64();

    // Striker starts at y = -10, coin at (b, 0)
    let start_y = -10.0_f64;
    let dx = b;
    let dy_impact = -(sum_r * sum_r - b * b).sqrt();
    let travel_pre = (dy_impact - start_y).max(0.0);

    // Speed just before contact after sliding `travel_pre`
    let v_pre_sq = (v_striker_cm_s * v_striker_cm_s - 2.0 * mu_s * g * travel_pre).max(0.0);
    let v_pre = v_pre_sq.sqrt();

    // Unit normal from striker to coin at impact: (dx, -dy_impact) / sum_r
    let nx = dx / sum_r;
    let ny = -dy_impact / sum_r;
    let vn_pre = v_pre * ny; // striker moving along +y

    // Closed-form impulse transfer along contact normal
    let jn = (1.0 + e) * vn_pre / (1.0 / m1 + 1.0 / m2);
    let v2_after = jn / m2;
    let d2_slide = (v2_after * v2_after) / (2.0 * mu_c * g).max(1e-9);
    let analytical_dir = (nx, ny);

    let mut bodies = [PhysicsBody {
        index: 0,
        is_striker: false,
        color: None,
        active: false,
        pos: Vec2Fx::ZERO,
        vel: Vec2Fx::ZERO,
        radius: spec.coin_radius_cm,
        mass_g: spec.coin_mass_g,
    }; TOTAL_BODIES];
    bodies[0] = PhysicsBody {
        index: 0,
        is_striker: false,
        color: Some(PieceColor::White),
        active: true,
        pos: Vec2Fx::from_f64(b, 0.0),
        vel: Vec2Fx::ZERO,
        radius: spec.coin_radius_cm,
        mass_g: spec.coin_mass_g,
    };
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(0.0, start_y),
        vel: Vec2Fx::from_f64(0.0, v_striker_cm_s),
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };

    let tr = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
    let final_p = tr.outcome.final_positions[0].2.to_f64_pair();
    let disp_x = final_p.0 - b;
    let disp_y = final_p.1;
    let sim_slide = disp_x.hypot(disp_y);
    let cos_ang = if sim_slide > 1e-6 {
        ((disp_x * analytical_dir.0 + disp_y * analytical_dir.1) / sim_slide).clamp(-1.0, 1.0)
    } else {
        1.0
    };

    ExactTwoBodyVerification {
        impact_parameter_cm: b,
        analytical_coin_speed_cm_s: v2_after,
        analytical_coin_slide_cm: d2_slide,
        simulated_coin_slide_cm: sim_slide,
        slide_error_cm: (sim_slide - d2_slide).abs(),
        deflection_angle_error_deg: cos_ang.acos().to_degrees(),
    }
}
