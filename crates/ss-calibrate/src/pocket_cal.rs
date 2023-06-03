use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{
    pocket_centers, simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile,
    STRIKER_BODY_INDEX, TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketEnvelopeSample {
    pub speed_cm_s: f64,
    pub lateral_offset_cm: f64,
    pub pocketed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketEnvelopeReport {
    pub surface_label: String,
    pub total_probes: usize,
    pub capture_rate: f64,
    pub samples: Vec<PocketEnvelopeSample>,
}

/// Maps the corner pocket capture envelope across entry speeds and lateral offsets
/// relative to the corner diagonal under a given `SurfaceProfile`.
pub fn sweep_pocket_capture_envelope(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
) -> PocketEnvelopeReport {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surface.clone();
    let pk = pocket_centers(spec)[0].to_f64_pair();
    let mut samples = Vec::new();
    let mut hits = 0_usize;

    for &spd in &[70.0_f64, 130.0, 210.0, 290.0] {
        for step in -6..=6 {
            let off = (step as f64) * 0.25;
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
            bodies[0].active = true;
            bodies[0].color = Some(PieceColor::White);
            // Launch coin along 45-degree diagonal toward TR pocket with lateral offset `off`
            let start_x = 24.0 - off * 0.7071;
            let start_y = 24.0 + off * 0.7071;
            bodies[0].pos = Vec2Fx::from_f64(start_x, start_y);
            let dx = (pk.0 - 24.0);
            let dy = (pk.1 - 24.0);
            let n = dx.hypot(dy).max(1e-6);
            bodies[0].vel = Vec2Fx::from_f64(spd * dx / n, spd * dy / n);
            bodies[STRIKER_BODY_INDEX].active = false;

            let pocketed = simulate_bodies_raw(bodies, spec, &cfg)
                .map_or(false, |tr| !tr.outcome.pocketed_pieces.is_empty());
            if pocketed {
                hits += 1;
            }
            samples.push(PocketEnvelopeSample {
                speed_cm_s: spd,
                lateral_offset_cm: off,
                pocketed,
            });
        }
    }

    let n = samples.len().max(1);
    PocketEnvelopeReport {
        surface_label: surface.label.clone(),
        total_probes: samples.len(),
        capture_rate: (hits as f64) / (n as f64),
        samples,
    }
}
