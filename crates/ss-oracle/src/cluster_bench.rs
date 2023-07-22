use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{standard_icf_rack, BoardSpec, PieceColor, Seat};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClusterTopologyKind {
    HexCrystalSeven,
    WedgeTriangleTen,
    CornerPocketPileupFive,
    WallPinchTriplet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterBenchmarkResult {
    pub topology: ClusterTopologyKind,
    pub speed_cm_s: f64,
    pub restitution: f64,
    pub total_coin_contacts: u32,
    pub total_rail_contacts: u32,
    pub engine_coin_spread_radius_cm: f64,
    pub oracle_coin_spread_radius_cm: f64,
    pub mean_coin_pos_delta_cm: f64,
    pub engine_pocketed_count: usize,
    pub oracle_pocketed_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterBenchmarkSuite {
    pub cases: Vec<ClusterBenchmarkResult>,
    pub max_pos_delta_cm: f64,
    pub mean_pos_delta_cm: f64,
}

/// Constructs tight simultaneous-contact disk clusters where tiny angular/TOI changes
/// trigger large multi-body cascades and compares PGS TOI against the f64 oracle.
pub fn run_cluster_cascade_benchmarks(spec: &BoardSpec) -> ClusterBenchmarkSuite {
    let topologies = [
        ClusterTopologyKind::HexCrystalSeven,
        ClusterTopologyKind::WedgeTriangleTen,
        ClusterTopologyKind::CornerPocketPileupFive,
        ClusterTopologyKind::WallPinchTriplet,
    ];
    let speeds = [240.0, 390.0];
    let restitutions = [0.78, 0.88];

    let mut cases = Vec::new();
    let mut sum_delta = 0.0;
    let mut max_delta = 0.0_f64;

    for &topo in &topologies {
        for &spd in &speeds {
            for &rest in &restitutions {
                let bodies = build_cluster_bodies(spec, topo, spd);
                let mut surf = SurfaceProfile::tournament_powdered();
                surf.restitution_disk = Fixed::from_f64(rest);
                let mut cfg = PhysicsConfig::default();
                cfg.surface = surf.clone();

                let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
                let ora = simulate_oracle_analytic(&bodies, spec, &surf, 10.0, 2.0e-4);

                let mut pos_err_sum = 0.0;
                let mut active_cmp = 0usize;
                for i in 0..19 {
                    let (_, on_board, s_pos) = sim.outcome.final_positions[i];
                    let ob = &ora.final_bodies[i];
                    if on_board && ob.active {
                        let d = ((s_pos.x.to_f64() - ob.x).powi(2)
                            + (s_pos.y.to_f64() - ob.y).powi(2))
                        .sqrt();
                        pos_err_sum += d;
                        active_cmp += 1;
                    }
                }
                let mean_err = pos_err_sum / active_cmp.max(1) as f64;
                let spread_eng = compute_coin_spread(
                    &sim.outcome.final_positions
                        .iter()
                        .filter(|(_, on_board, _)| *on_board)
                        .map(|(_, _, p)| (p.x.to_f64(), p.y.to_f64()))
                        .collect::<Vec<_>>(),
                );
                let spread_ora = compute_coin_spread(
                    &ora.final_bodies[..19]
                        .iter()
                        .filter(|b| b.active)
                        .map(|b| (b.x, b.y))
                        .collect::<Vec<_>>(),
                );

                sum_delta += mean_err;
                max_delta = max_delta.max(mean_err);

                cases.push(ClusterBenchmarkResult {
                    topology: topo,
                    speed_cm_s: spd,
                    restitution: rest,
                    total_coin_contacts: sim.outcome.contact_summary.total_coin_contacts,
                    total_rail_contacts: sim.outcome.contact_summary.total_rail_contacts,
                    engine_coin_spread_radius_cm: spread_eng,
                    oracle_coin_spread_radius_cm: spread_ora,
                    mean_coin_pos_delta_cm: mean_err,
                    engine_pocketed_count: sim.outcome.pocketed_pieces.len(),
                    oracle_pocketed_count: ora.pocketed_indices.len(),
                });
            }
        }
    }

    let n = cases.len().max(1) as f64;
    ClusterBenchmarkSuite {
        cases,
        max_pos_delta_cm: max_delta,
        mean_pos_delta_cm: sum_delta / n,
    }
}

fn build_cluster_bodies(
    spec: &BoardSpec,
    topo: ClusterTopologyKind,
    speed: f64,
) -> [PhysicsBody; TOTAL_BODIES] {
    let rack = standard_icf_rack(spec, Seat::South);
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

    let r = spec.coin_radius_cm.to_f64();
    let gap = 2.0 * r + 0.015;
    let pts: Vec<(f64, f64)> = match topo {
        ClusterTopologyKind::HexCrystalSeven => {
            let mut v = vec![(0.0, 0.0)];
            for k in 0..6 {
                let a = (k as f64) * std::f64::consts::PI / 3.0;
                v.push((gap * a.cos(), gap * a.sin()));
            }
            v
        }
        ClusterTopologyKind::WedgeTriangleTen => {
            let mut v = Vec::new();
            let row_dy = gap * 0.8660254;
            for row in 0..4 {
                for col in 0..=row {
                    let x = (col as f64 - row as f64 * 0.5) * gap;
                    let y = row as f64 * row_dy - 2.0;
                    v.push((x, y));
                }
            }
            v
        }
        ClusterTopologyKind::CornerPocketPileupFive => vec![
            (27.0, 27.0),
            (27.0 - gap, 27.0),
            (27.0, 27.0 - gap),
            (27.0 - gap * 1.15, 27.0 - gap * 1.15),
            (27.0 - 2.35 * gap, 27.0 - 0.55 * gap),
        ],
        ClusterTopologyKind::WallPinchTriplet => {
            let wall_x = spec.half_board_cm.to_f64() - r - 0.04;
            vec![
                (wall_x, 0.0),
                (wall_x - gap, 0.25),
                (wall_x - 2.0 * gap, -0.2),
            ]
        }
    };

    for (idx, &(x, y)) in pts.iter().enumerate() {
        bodies[idx] = PhysicsBody {
            index: idx,
            is_striker: false,
            color: Some(if idx == 0 {
                PieceColor::Queen
            } else if idx % 2 == 1 {
                PieceColor::White
            } else {
                PieceColor::Black
            }),
            active: true,
            pos: Vec2Fx::from_f64(x, y),
            vel: Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        };
    }

    let _ = rack;
    let (sx, sy, vx, vy) = match topo {
        ClusterTopologyKind::CornerPocketPileupFive => (0.0, -25.0, speed * 0.45, speed * 0.89),
        ClusterTopologyKind::WallPinchTriplet => (0.0, -25.0, speed * 0.78, speed * 0.625),
        _ => (0.0, -25.26, 0.05 * speed, speed),
    };
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(sx, sy),
        vel: Vec2Fx::from_f64(vx, vy),
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };
    bodies
}

fn compute_coin_spread(coords: &[(f64, f64)]) -> f64 {
    if coords.is_empty() {
        return 0.0;
    }
    let n = coords.len() as f64;
    let mx = coords.iter().map(|c| c.0).sum::<f64>() / n;
    let my = coords.iter().map(|c| c.1).sum::<f64>() / n;
    let mean_r2 = coords
        .iter()
        .map(|(x, y)| (x - mx).powi(2) + (y - my).powi(2))
        .sum::<f64>()
        / n;
    mean_r2.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cluster_cascade_suite_executes_all_topologies() {
        let spec = BoardSpec::icf_standard();
        let suite = run_cluster_cascade_benchmarks(&spec);
        assert_eq!(suite.cases.len(), 16);
        for c in &suite.cases {
            assert!(
                c.total_coin_contacts > 0 || c.engine_pocketed_count > 0,
                "case had no interaction: {:?}",
                c
            );
            let initial_coins: usize = match c.topology {
                ClusterTopologyKind::HexCrystalSeven => 7,
                ClusterTopologyKind::WedgeTriangleTen => 10,
                ClusterTopologyKind::CornerPocketPileupFive => 5,
                ClusterTopologyKind::WallPinchTriplet => 3,
            };
            let remaining = initial_coins.saturating_sub(c.engine_pocketed_count);
            assert!(
                c.engine_coin_spread_radius_cm > 0.0 || remaining <= 1,
                "unexpected zero spread with {remaining} remaining coins: {:?}",
                c
            );
        }
    }
}
