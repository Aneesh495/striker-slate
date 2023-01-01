use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Fixed, Vec2Fx};
use ss_physics::{PhysicsBody, SurfaceProfile, STRIKER_BODY_INDEX, TOTAL_BODIES};
use ss_rules::{standard_icf_rack, BoardSpec, PieceColor, Seat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScenarioRegime {
    HeadOnTwoBody,
    GrazingCutEdge,
    SimultaneousCluster,
    FullBreakRack,
    RapidRepeatedBounces,
    PocketJawGrazing,
    QueenCoverCarom,
    FrictionProfileSweep,
}

impl ScenarioRegime {
    pub const ALL: [ScenarioRegime; 8] = [
        ScenarioRegime::HeadOnTwoBody,
        ScenarioRegime::GrazingCutEdge,
        ScenarioRegime::SimultaneousCluster,
        ScenarioRegime::FullBreakRack,
        ScenarioRegime::RapidRepeatedBounces,
        ScenarioRegime::PocketJawGrazing,
        ScenarioRegime::QueenCoverCarom,
        ScenarioRegime::FrictionProfileSweep,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::HeadOnTwoBody => "head-on-two-body",
            Self::GrazingCutEdge => "grazing-cut-edge",
            Self::SimultaneousCluster => "simultaneous-cluster",
            Self::FullBreakRack => "full-break-rack",
            Self::RapidRepeatedBounces => "rapid-repeated-bounces",
            Self::PocketJawGrazing => "pocket-jaw-grazing",
            Self::QueenCoverCarom => "queen-cover-carom",
            Self::FrictionProfileSweep => "friction-profile-sweep",
        }
    }
}

#[derive(Debug, Clone)]
pub struct OracleScenario {
    pub id: usize,
    pub regime: ScenarioRegime,
    pub bodies: [PhysicsBody; TOTAL_BODIES],
    pub surface: SurfaceProfile,
}

fn empty_bodies(spec: &BoardSpec) -> [PhysicsBody; TOTAL_BODIES] {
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
    for (i, b) in bodies.iter_mut().enumerate().take(19) {
        b.index = i;
        b.color = Some(if i < 9 {
            PieceColor::White
        } else if i < 18 {
            PieceColor::Black
        } else {
            PieceColor::Queen
        });
    }
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(0.0, -spec.baseline_center_offset_cm.to_f64()),
        vel: Vec2Fx::ZERO,
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };
    bodies
}

/// Generates `total_count` deterministic physical Carrom test scenarios evenly across
/// all 8 collision and friction regimes.
pub fn generate_scenarios(
    spec: &BoardSpec,
    total_count: usize,
    seed: u64,
) -> Vec<OracleScenario> {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let mut out = Vec::with_capacity(total_count);
    let base_rack = standard_icf_rack(spec, Seat::South);

    for id in 0..total_count {
        let regime = ScenarioRegime::ALL[id % ScenarioRegime::ALL.len()];
        let mut bodies = empty_bodies(spec);
        let mut surface = SurfaceProfile::tournament_powdered();

        match regime {
            ScenarioRegime::HeadOnTwoBody => {
                let x = (rng.next_f64() - 0.5) * 32.0;
                let y_coin = (rng.next_f64() - 0.2) * 20.0;
                let speed = 80.0 + rng.next_f64() * 240.0;
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64(x, y_coin);
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(x, -25.26);
                bodies[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(0.0, speed);
            }
            ScenarioRegime::GrazingCutEdge => {
                let sum_r = spec.striker_radius_cm.to_f64() + spec.coin_radius_cm.to_f64();
                let target_x = (rng.next_f64() - 0.5) * 26.0;
                let target_y = rng.next_f64() * 18.0;
                let impact_frac = 0.85 + rng.next_f64() * 0.149; // close to tangent edge
                let sign = if rng.next_f64() > 0.5 { 1.0 } else { -1.0 };
                let sx = (target_x + sign * sum_r * impact_frac).clamp(-22.0, 22.0);
                let sy = -25.26;
                let speed = 110.0 + rng.next_f64() * 200.0;
                let dx = (target_x + sign * sum_r * impact_frac) - sx;
                let dy = target_y - sy;
                let n = dx.hypot(dy).max(1e-6);
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64(target_x, target_y);
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / n, speed * dy / n);
            }
            ScenarioRegime::SimultaneousCluster => {
                // Tight triangle/diamond of 4..7 touching coins struck cleanly
                let d = spec.coin_diameter_cm.to_f64() + 0.015;
                let cx = (rng.next_f64() - 0.5) * 14.0;
                let cy = (rng.next_f64() - 0.5) * 14.0;
                let offsets = [
                    (0.0, 0.0),
                    (d, 0.0),
                    (0.5 * d, 0.8660254 * d),
                    (-0.5 * d, 0.8660254 * d),
                    (-d, 0.0),
                ];
                for (k, &(ox, oy)) in offsets.iter().enumerate() {
                    bodies[k].active = true;
                    bodies[k].pos = Vec2Fx::from_f64(cx + ox, cy + oy);
                }
                let sx = (cx + (rng.next_f64() - 0.5) * 6.0).clamp(-22.0, 22.0);
                let sy = -25.26;
                let dx = cx - sx;
                let dy = cy - sy;
                let n = dx.hypot(dy).max(1e-6);
                let speed = 150.0 + rng.next_f64() * 200.0;
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / n, speed * dy / n);
            }
            ScenarioRegime::FullBreakRack => {
                for (i, p) in base_rack.pieces.iter().enumerate() {
                    bodies[i].active = true;
                    bodies[i].pos = p.pos;
                }
                let sx = (rng.next_f64() - 0.5) * 14.0;
                let sy = -25.26;
                let aim_x = (rng.next_f64() - 0.5) * 4.5;
                let dx = aim_x - sx;
                let dy = 0.0 - sy;
                let n = dx.hypot(dy);
                let speed = 220.0 + rng.next_f64() * 160.0;
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / n, speed * dy / n);
            }
            ScenarioRegime::RapidRepeatedBounces => {
                // Fast diagonal striker bouncing across multiple rails
                let sx = (rng.next_f64() - 0.5) * 30.0;
                let sy = -25.26;
                let angle = 0.35 + rng.next_f64() * 2.45;
                let speed = 280.0 + rng.next_f64() * 140.0;
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64((rng.next_f64() - 0.5) * 20.0, 10.0);
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * angle.cos(), speed * angle.sin());
            }
            ScenarioRegime::PocketJawGrazing => {
                // Coin near corner pocket struck with variable cut angle
                let corner_sign_x = if rng.next_f64() > 0.5 { 1.0 } else { -1.0 };
                let cx = corner_sign_x * (25.0 + rng.next_f64() * 6.5);
                let cy = 24.0 + rng.next_f64() * 7.0;
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64(cx, cy);
                let sx = (corner_sign_x * (8.0 + rng.next_f64() * 12.0)).clamp(-22.0, 22.0);
                let sy = -25.26;
                let pocket_x = corner_sign_x * spec.pocket_center_offset_cm.to_f64();
                let pocket_y = spec.pocket_center_offset_cm.to_f64();
                let px_dir = cx - pocket_x;
                let py_dir = cy - pocket_y;
                let pn = px_dir.hypot(py_dir).max(1e-6);
                let sum_r = spec.striker_radius_cm.to_f64() + spec.coin_radius_cm.to_f64();
                let ghost_x = cx + (px_dir / pn) * sum_r + (rng.next_f64() - 0.5) * 0.6;
                let ghost_y = cy + (py_dir / pn) * sum_r;
                let dx = ghost_x - sx;
                let dy = ghost_y - sy;
                let dn = dx.hypot(dy).max(1e-6);
                let speed = 130.0 + rng.next_f64() * 140.0;
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / dn, speed * dy / dn);
            }
            ScenarioRegime::QueenCoverCarom => {
                // Queen + White coin carom setup
                bodies[18].active = true;
                bodies[18].pos = Vec2Fx::from_f64(
                    12.0 + rng.next_f64() * 8.0,
                    12.0 + rng.next_f64() * 8.0,
                );
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64(
                    bodies[18].pos.x.to_f64() + 4.5 + rng.next_f64() * 3.5,
                    bodies[18].pos.y.to_f64() + 3.5 + rng.next_f64() * 3.5,
                );
                let sx = -10.0 + rng.next_f64() * 18.0;
                let sy = -25.26;
                let dx = bodies[18].pos.x.to_f64() - sx + (rng.next_f64() - 0.5) * 1.4;
                let dy = bodies[18].pos.y.to_f64() - sy;
                let dn = dx.hypot(dy).max(1e-6);
                let speed = 160.0 + rng.next_f64() * 150.0;
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / dn, speed * dy / dn);
            }
            ScenarioRegime::FrictionProfileSweep => {
                surface = match id % 3 {
                    0 => SurfaceProfile::tournament_powdered(),
                    1 => SurfaceProfile::club_standard(),
                    _ => SurfaceProfile::worn_dry(),
                };
                bodies[0].active = true;
                bodies[0].pos = Vec2Fx::from_f64((rng.next_f64() - 0.5) * 20.0, 4.0);
                bodies[9].active = true;
                bodies[9].pos = Vec2Fx::from_f64(
                    bodies[0].pos.x.to_f64() + 5.0,
                    bodies[0].pos.y.to_f64() + 6.0,
                );
                let sx = (rng.next_f64() - 0.5) * 18.0;
                let sy = -25.26;
                let dx = bodies[0].pos.x.to_f64() - sx;
                let dy = bodies[0].pos.y.to_f64() - sy;
                let dn = dx.hypot(dy).max(1e-6);
                let speed = 100.0 + rng.next_f64() * 200.0;
                bodies[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(sx, sy);
                bodies[STRIKER_BODY_INDEX].vel =
                    Vec2Fx::from_f64(speed * dx / dn, speed * dy / dn);
            }
        }
        let _ = Fixed::ZERO;
        out.push(OracleScenario {
            id,
            regime,
            bodies,
            surface,
        });
    }
    out
}
