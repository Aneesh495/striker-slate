use serde::{Deserialize, Serialize};
use ss_math::{DigestBuilder, Fixed, NoiseSample, Vec2Fx};
use ss_rules::{
    baseline_world_pos, validate_striker_placement, BoardSpec, BoardState, ContactSummary,
    MatchState, PhysicsShotOutcome, PieceColor, PieceId, PocketedPieceEvent, RulesProfile,
    ShotIntent, StrikerPocketEvent, RULES_SCHEMA_VERSION,
};

use crate::error::PhysicsError;
use crate::friction::{advance_body_analytic, body_deceleration};
use crate::geometry::check_pocket_capture_now;
use crate::solver::{resolve_disk_contact_cluster, resolve_wall_impulse};
use crate::surface::{SurfaceField, SurfaceProfile, PHYSICS_SCHEMA_VERSION};
use crate::toi::{query_boundary_and_pocket_toi, query_disk_pair_toi, ToiCandidate, ToiEventKind};

/// Body index `0..19` correspond to `PieceId(0..19)` and index `19` is the striker.
pub const STRIKER_BODY_INDEX: usize = PieceId::TOTAL_PIECES;
pub const TOTAL_BODIES: usize = PieceId::TOTAL_PIECES + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicsBody {
    pub index: usize,
    pub is_striker: bool,
    pub color: Option<PieceColor>,
    pub active: bool,
    pub pos: Vec2Fx,
    pub vel: Vec2Fx,
    pub radius: Fixed,
    pub mass_g: Fixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicsConfig {
    pub schema_version: u32,
    pub surface: SurfaceProfile,
    pub max_sim_time_s: Fixed,
    pub max_toi_events: usize,
    pub subwindow_s: Fixed,
    pub record_trajectory_frames: bool,
    pub frame_sample_dt_s: Fixed,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            schema_version: PHYSICS_SCHEMA_VERSION,
            surface: SurfaceProfile::tournament_powdered(),
            max_sim_time_s: Fixed::from_f64(18.0),
            max_toi_events: 8_000,
            subwindow_s: Fixed::from_f64(0.015),
            record_trajectory_frames: false,
            frame_sample_dt_s: Fixed::from_f64(1.0 / 60.0),
        }
    }
}

impl PhysicsConfig {
    pub fn validate(&self) -> Result<(), PhysicsError> {
        if self.schema_version != PHYSICS_SCHEMA_VERSION {
            return Err(PhysicsError::UnsupportedSchemaVersion {
                expected: PHYSICS_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        self.surface.validate()?;
        if self.max_sim_time_s <= Fixed::ZERO || self.max_toi_events == 0 {
            return Err(PhysicsError::InvalidConfig {
                field: "max_sim_time_s",
                reason: "time and event budgets must be positive".to_string(),
            });
        }
        Ok(())
    }
}

/// Energy accounting across friction sliding and inelastic impacts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct EnergyLedger {
    pub initial_ke_ergs: f64,
    pub final_ke_ergs: f64,
    pub friction_work_ergs: f64,
    pub collision_dissipation_ergs: f64,
    pub residual_ergs: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SimStats {
    pub duration_s: f64,
    pub toi_events: u32,
    pub disk_collisions: u32,
    pub rail_collisions: u32,
    pub max_pairwise_overlap_cm: f64,
}

/// Sampled pose frame for interactive UI playback and shot-arc inspection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotTraceFrame {
    pub time_s: f64,
    pub positions: [(bool, f64, f64); TOTAL_BODIES],
}

/// Full trace of shot execution including frames, contacts, and energy balance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotTrace {
    pub outcome: PhysicsShotOutcome,
    pub energy: EnergyLedger,
    pub stats: SimStats,
    pub frames: Vec<ShotTraceFrame>,
}

/// Builds the 20-body simulation array (`19` carrommen + `1` striker) from board state and intent.
pub fn build_initial_bodies(
    board: &BoardState,
    spec: &BoardSpec,
    intent: &ShotIntent,
    noise: NoiseSample,
) -> [PhysicsBody; TOTAL_BODIES] {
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

    for (i, piece) in board.pieces.iter().enumerate() {
        bodies[i] = PhysicsBody {
            index: i,
            is_striker: false,
            color: Some(piece.color),
            active: piece.on_board,
            pos: piece.pos,
            vel: Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        };
    }

    let noisy_s = (intent.baseline_s_cm + Fixed::from_f64(noise.delta_x_cm))
        .clamp(-spec.baseline_half_len_cm, spec.baseline_half_len_cm);
    let striker_pos = baseline_world_pos(spec, intent.seat, noisy_s);
    let noisy_angle = Fixed::wrap_angle(intent.aim_angle_rad + Fixed::from_f64(noise.delta_angle_rad));
    let noisy_speed = (intent.power_speed_cm_s.to_f64() * (1.0 + noise.delta_power_frac))
        .clamp(5.0, 500.0);
    let striker_vel = Vec2Fx::from_polar(Fixed::from_f64(noisy_speed), noisy_angle);

    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: striker_pos,
        vel: striker_vel,
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };
    bodies
}

/// Simulates a complete Carrom stroke from initial striker launch until all disks come to rest.
pub fn simulate_shot(
    match_state: &MatchState,
    intent: &ShotIntent,
    config: &PhysicsConfig,
    noise: NoiseSample,
) -> Result<ShotTrace, PhysicsError> {
    simulate_shot_on_board(
        &match_state.board,
        &match_state.spec,
        &match_state.profile,
        intent,
        config,
        noise,
    )
}

/// Simulates a shot directly on a validated `(BoardState, BoardSpec, RulesProfile)`.
pub fn simulate_shot_on_board(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    intent: &ShotIntent,
    config: &PhysicsConfig,
    noise: NoiseSample,
) -> Result<ShotTrace, PhysicsError> {
    spec.validate()?;
    profile.validate()?;
    config.validate()?;
    board.validate(spec)?;
    intent.validate(spec, profile)?;

    let placement =
        validate_striker_placement(board, spec, profile, intent.seat, intent.baseline_s_cm)?;
    if !placement.legal {
        return Err(PhysicsError::RulesViolation(
            ss_rules::RulesError::IllegalPlacement {
                s_cm: intent.baseline_s_cm.to_f64(),
                reason: placement.reason.unwrap_or_else(|| "illegal striker".to_string()),
            },
        ));
    }

    let bodies = build_initial_bodies(board, spec, intent, noise);
    simulate_bodies_raw(bodies, spec, config)
}

/// Runs the continuous TOI simulator directly on an arbitrary initial 20-body configuration.
/// Exposed for `ss-oracle` comparisons and calibration benchmarks.
pub fn simulate_bodies_raw(
    mut bodies: [PhysicsBody; TOTAL_BODIES],
    spec: &BoardSpec,
    config: &PhysicsConfig,
) -> Result<ShotTrace, PhysicsError> {
    config.validate()?;
    let field = SurfaceField::new(config.surface.clone());
    let stop_thresh = config.surface.stop_speed_threshold_cm_s;

    let initial_ke = total_kinetic_energy(&bodies);
    let mut friction_work = 0.0_f64;
    let mut collision_dissipation = 0.0_f64;

    let mut t_now = Fixed::ZERO;
    let mut event_count = 0_usize;
    let mut disk_collisions = 0_u32;
    let mut rail_collisions = 0_u32;
    let mut first_coin_hit: Option<PieceId> = None;
    let mut pack_disturbed = false;
    let mut max_speed = 0.0_f64;
    let mut max_overlap = 0.0_f64;

    let mut pocketed_pieces: Vec<PocketedPieceEvent> = Vec::new();
    let mut striker_pocketed: Option<StrikerPocketEvent> = None;

    let mut frames = Vec::new();
    let mut next_frame_t = 0.0_f64;
    let frame_dt = config.frame_sample_dt_s.to_f64().max(1e-3);
    if config.record_trajectory_frames {
        frames.push(capture_frame(0.0, &bodies));
        next_frame_t = frame_dt;
    }

    // Immediate pocket check at t=0
    for b in &mut bodies {
        if b.active {
            let spd = b.vel.norm().to_f64();
            max_speed = max_speed.max(spd);
            if let Some(p_idx) = check_pocket_capture_now(spec, b.pos, b.radius) {
                b.active = false;
                b.vel = Vec2Fx::ZERO;
                if b.is_striker {
                    striker_pocketed = Some(StrikerPocketEvent {
                        pocket_index: p_idx,
                        time_s: t_now,
                    });
                } else if let Some(color) = b.color {
                    pocketed_pieces.push(PocketedPieceEvent {
                        piece_id: PieceId(b.index as u8),
                        color,
                        pocket_index: p_idx,
                        time_s: t_now,
                    });
                }
            }
        }
    }

    while t_now < config.max_sim_time_s {
        // Compute accelerations and earliest stopping time across all moving bodies
        let mut accels = [Vec2Fx::ZERO; TOTAL_BODIES];
        let mut any_moving = false;
        let mut window = config.subwindow_s.min(config.max_sim_time_s - t_now);

        for i in 0..TOTAL_BODIES {
            if !bodies[i].active || bodies[i].vel == Vec2Fx::ZERO {
                continue;
            }
            let spd = bodies[i].vel.norm();
            if spd < stop_thresh {
                bodies[i].vel = Vec2Fx::ZERO;
                continue;
            }
            any_moving = true;
            max_speed = max_speed.max(spd.to_f64());
            let decel = field.deceleration_at(bodies[i].pos, bodies[i].is_striker);
            let (acc, t_stop) = body_deceleration(bodies[i].vel, decel);
            accels[i] = acc;
            if t_stop > Fixed::EPSILON && t_stop < window {
                window = t_stop;
            }
        }

        if !any_moving {
            break;
        }
        if window < Fixed::from_f64(1e-6) {
            window = Fixed::from_f64(1e-6);
        }

        // Find earliest continuous TOI event in [0, window]
        let mut earliest: Option<ToiCandidate> = None;
        let mut consider = |cand: ToiCandidate| {
            if earliest.map_or(true, |e| cand.t < e.t) {
                earliest = Some(cand);
            }
        };

        for i in 0..TOTAL_BODIES {
            if !bodies[i].active {
                continue;
            }
            if bodies[i].vel != Vec2Fx::ZERO {
                if let Some(cand) = query_boundary_and_pocket_toi(
                    spec,
                    i,
                    bodies[i].pos,
                    bodies[i].vel,
                    accels[i],
                    bodies[i].radius,
                    window,
                ) {
                    consider(cand);
                }
            }
            for j in (i + 1)..TOTAL_BODIES {
                if !bodies[j].active {
                    continue;
                }
                if let Some(cand) = query_disk_pair_toi(
                    i,
                    bodies[i].pos,
                    bodies[i].vel,
                    accels[i],
                    bodies[i].radius,
                    j,
                    bodies[j].pos,
                    bodies[j].vel,
                    accels[j],
                    bodies[j].radius,
                    window,
                ) {
                    consider(cand);
                }
            }
        }

        let dt = earliest.map_or(window, |e| e.t.clamp(Fixed::ZERO, window));

        // Sample intermediate frames if trajectory recording is enabled
        if config.record_trajectory_frames && dt > Fixed::ZERO {
            let t0 = t_now.to_f64();
            let t1 = (t_now + dt).to_f64();
            while next_frame_t <= t1 + 1e-9 {
                let sub_dt = Fixed::from_f64((next_frame_t - t0).max(0.0));
                let mut temp = bodies;
                for i in 0..TOTAL_BODIES {
                    if temp[i].active && temp[i].vel != Vec2Fx::ZERO {
                        let (np, nv, _) = advance_body_analytic(
                            temp[i].pos,
                            temp[i].vel,
                            accels[i],
                            temp[i].mass_g,
                            sub_dt,
                            stop_thresh,
                        );
                        temp[i].pos = np;
                        temp[i].vel = nv;
                    }
                }
                frames.push(capture_frame(next_frame_t, &temp));
                next_frame_t += frame_dt;
            }
        }

        // Advance all active moving bodies to t_now + dt
        if dt > Fixed::ZERO {
            for i in 0..TOTAL_BODIES {
                if bodies[i].active && bodies[i].vel != Vec2Fx::ZERO {
                    let (np, nv, work) = advance_body_analytic(
                        bodies[i].pos,
                        bodies[i].vel,
                        accels[i],
                        bodies[i].mass_g,
                        dt,
                        stop_thresh,
                    );
                    bodies[i].pos = np;
                    bodies[i].vel = nv;
                    friction_work += work;
                }
            }
            t_now += dt;
        }

        max_overlap = max_overlap.max(measure_max_overlap(&bodies));

        // Resolve the earliest TOI event if one occurred
        if let Some(ev) = earliest {
            event_count += 1;
            if event_count > config.max_toi_events {
                return Err(PhysicsError::EventBudgetExceeded {
                    max_events: config.max_toi_events,
                });
            }

            match ev.kind {
                ToiEventKind::DiskDisk { a, b } => {
                    pack_disturbed = true;
                    if first_coin_hit.is_none() {
                        if bodies[a].is_striker && !bodies[b].is_striker {
                            first_coin_hit = Some(PieceId(b as u8));
                        } else if bodies[b].is_striker && !bodies[a].is_striker {
                            first_coin_hit = Some(PieceId(a as u8));
                        }
                    }
                    let (cluster_contacts, diss) =
                        resolve_disk_contact_cluster(&mut bodies, a, b, &config.surface);
                    disk_collisions += cluster_contacts.max(1);
                    collision_dissipation += diss;
                    // Micro-step if dt == 0 to break degenerate simultaneous ties
                    if dt == Fixed::ZERO {
                        let tiny = Fixed::from_f64(1e-5);
                        for idx in [a, b] {
                            if bodies[idx].active && bodies[idx].vel != Vec2Fx::ZERO {
                                bodies[idx].pos += bodies[idx].vel * tiny;
                            }
                        }
                        t_now += tiny;
                    }
                }
                ToiEventKind::Wall { body, hit } => {
                    rail_collisions += 1;
                    let diss =
                        resolve_wall_impulse(&mut bodies[body], spec, &config.surface, hit);
                    collision_dissipation += diss;
                    if dt == Fixed::ZERO && bodies[body].active && bodies[body].vel != Vec2Fx::ZERO {
                        let tiny = Fixed::from_f64(1e-5);
                        bodies[body].pos += bodies[body].vel * tiny;
                        t_now += tiny;
                    }
                }
                ToiEventKind::PocketCapture { body, pocket_index } => {
                    let b = &mut bodies[body];
                    if b.active {
                        let m = b.mass_g.to_f64();
                        let v = b.vel.to_f64_pair();
                        collision_dissipation += 0.5 * m * (v.0 * v.0 + v.1 * v.1);
                        b.active = false;
                        b.vel = Vec2Fx::ZERO;
                        if b.is_striker {
                            striker_pocketed = Some(StrikerPocketEvent {
                                pocket_index,
                                time_s: t_now,
                            });
                        } else if let Some(color) = b.color {
                            pack_disturbed = true;
                            pocketed_pieces.push(PocketedPieceEvent {
                                piece_id: PieceId(b.index as u8),
                                color,
                                pocket_index,
                                time_s: t_now,
                            });
                        }
                    }
                }
            }
        }
    }

    if config.record_trajectory_frames {
        frames.push(capture_frame(t_now.to_f64(), &bodies));
    }

    let final_ke = total_kinetic_energy(&bodies);
    let residual = initial_ke - final_ke - friction_work - collision_dissipation;

    let mut final_positions = [(PieceId(0), false, Vec2Fx::ZERO); PieceId::TOTAL_PIECES];
    let mut db = DigestBuilder::new("ss-physics-trace-v1");
    for i in 0..PieceId::TOTAL_PIECES {
        let b = &bodies[i];
        let pid = PieceId(i as u8);
        final_positions[i] = (pid, b.active, b.pos);
        db.update_u64(i as u64);
        db.update_bool(b.active);
        db.update_vec2(b.pos);
    }
    db.update_u64(pocketed_pieces.len() as u64);
    db.update_bool(striker_pocketed.is_some());
    db.update_u64(disk_collisions as u64);
    db.update_u64(rail_collisions as u64);

    let outcome = PhysicsShotOutcome {
        schema_version: RULES_SCHEMA_VERSION,
        final_positions,
        pocketed_pieces,
        striker_pocketed,
        contact_summary: ContactSummary {
            first_coin_hit,
            total_coin_contacts: disk_collisions,
            total_rail_contacts: rail_collisions,
            max_speed_cm_s: Fixed::from_f64(max_speed),
            pack_disturbed,
        },
        trace_hash: db.finalize_hex(),
    };

    Ok(ShotTrace {
        outcome,
        energy: EnergyLedger {
            initial_ke_ergs: initial_ke,
            final_ke_ergs: final_ke,
            friction_work_ergs: friction_work,
            collision_dissipation_ergs: collision_dissipation,
            residual_ergs: residual,
        },
        stats: SimStats {
            duration_s: t_now.to_f64(),
            toi_events: event_count as u32,
            disk_collisions,
            rail_collisions,
            max_pairwise_overlap_cm: max_overlap,
        },
        frames,
    })
}

fn total_kinetic_energy(bodies: &[PhysicsBody; TOTAL_BODIES]) -> f64 {
    bodies
        .iter()
        .filter(|b| b.active)
        .map(|b| {
            let v = b.vel.to_f64_pair();
            0.5 * b.mass_g.to_f64() * (v.0 * v.0 + v.1 * v.1)
        })
        .sum()
}

fn measure_max_overlap(bodies: &[PhysicsBody; TOTAL_BODIES]) -> f64 {
    let mut max_ov = 0.0_f64;
    for i in 0..TOTAL_BODIES {
        if !bodies[i].active {
            continue;
        }
        let pi = bodies[i].pos.to_f64_pair();
        let ri = bodies[i].radius.to_f64();
        for j in (i + 1)..TOTAL_BODIES {
            if !bodies[j].active {
                continue;
            }
            let pj = bodies[j].pos.to_f64_pair();
            let rj = bodies[j].radius.to_f64();
            let dx = pj.0 - pi.0;
            let dy = pj.1 - pi.1;
            let dist = (dx * dx + dy * dy).sqrt();
            let ov = (ri + rj) - dist;
            if ov > max_ov {
                max_ov = ov;
            }
        }
    }
    max_ov
}

fn capture_frame(time_s: f64, bodies: &[PhysicsBody; TOTAL_BODIES]) -> ShotTraceFrame {
    let positions = core::array::from_fn(|i| {
        let b = &bodies[i];
        let (x, y) = b.pos.to_f64_pair();
        (b.active, x, y)
    });
    ShotTraceFrame { time_s, positions }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{GameMode, Seat};

    #[test]
    fn break_shot_scatters_rack_and_preserves_energy_balance() {
        let spec = BoardSpec::icf_standard();
        let profile = RulesProfile::icf_official(false);
        let match_state = MatchState::new(GameMode::LocalHotSeat, spec, profile).unwrap();
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::FRAC_PI_2,
            power_speed_cm_s: Fixed::from_f64(260.0),
            claim_queen: false,
        };
        let mut cfg = PhysicsConfig::default();
        cfg.record_trajectory_frames = true;
        let trace = simulate_shot(&match_state, &intent, &cfg, NoiseSample::zero()).unwrap();
        assert!(trace.outcome.contact_summary.pack_disturbed);
        assert!(trace.outcome.contact_summary.total_coin_contacts >= 6);
        assert!(trace.energy.residual_ergs.abs() < 1e-4, "energy residual: {}", trace.energy.residual_ergs);
        assert!(trace.stats.max_pairwise_overlap_cm < 0.02);
        assert!(!trace.frames.is_empty());
    }

    #[test]
    fn striker_reaches_icf_three_and_half_runs_on_tournament_powder() {
        // Test ICF rebound standard: 15g striker at max force (~380 cm/s) from baseline makes >= 3.5 board lengths (~260+ cm)
        let spec = BoardSpec::icf_standard();
        let profile = RulesProfile::icf_official(false);
        let empty = BoardState::empty_off_board();
        let m = MatchState::from_custom_board(
            GameMode::TrainingPuzzle,
            spec,
            profile,
            empty,
            Seat::South,
            ss_rules::QueenState::OnBoard,
        )
        .unwrap();
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::FRAC_PI_2,
            power_speed_cm_s: Fixed::from_f64(380.0),
            claim_queen: false,
        };
        let cfg = PhysicsConfig::default();
        let trace = simulate_shot(&m, &intent, &cfg, NoiseSample::zero()).unwrap();
        assert!(trace.outcome.contact_summary.total_rail_contacts >= 4);
    }
}
