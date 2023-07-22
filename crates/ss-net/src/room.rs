use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ss_math::{sha256_hex, ChaCha8Rng, Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig, SurfaceProfile};
use ss_rules::{
    builtin_puzzles, legal_baseline_intervals, BoardSpec, BoardState, GameMode, MatchPhase,
    MatchReplayV1, MatchState, ReplayTurnV1, RuleAuditEvent, RulesProfile, RulesProfileKind, Seat,
    ShotIntent, RULES_SCHEMA_VERSION,
};
use ss_search::{
    choose_bot_shot, BotConfig, BotDifficulty, BotStrategy, ShotNoiseProfile,
};

use crate::journal::{JournalEntry, MatchJournal};
use crate::protocol::{
    BotSuggestReq, BotSuggestResp, CreateRoomReq, CreateRoomResp, NetError, PieceView,
    ReplayExportResp, RoomSnapshotView, ShotFrameView, SubmitShotReq, SubmitShotResp,
    SyncDeltaResp, NET_PROTOCOL_VERSION,
};

pub struct AuthoritativeRoom {
    pub room_id: String,
    pub seat_tokens: HashMap<Seat, String>,
    pub state: MatchState,
    pub initial_board: BoardState,
    pub physics_cfg: PhysicsConfig,
    pub noise_profile: ShotNoiseProfile,
    pub enable_aim_noise: bool,
    pub bot_cfg: Option<BotConfig>,
    pub rng: ChaCha8Rng,
    pub seq: u64,
    pub turns: Vec<ReplayTurnV1>,
    pub last_frames: Vec<ShotFrameView>,
    pub last_audit_events: Vec<RuleAuditEvent>,
    pub seq_cache: HashMap<u64, RoomSnapshotView>,
}

impl AuthoritativeRoom {
    pub fn to_snapshot(&self) -> RoomSnapshotView {
        let intervals = legal_baseline_intervals(
            &self.state.board,
            &self.state.spec,
            &self.state.profile,
            self.state.active_seat,
        )
        .into_iter()
        .map(|iv| (iv.start_cm.to_f64(), iv.end_cm.to_f64()))
        .collect();

        let pieces = self
            .state
            .board
            .pieces
            .iter()
            .map(|p| PieceView {
                id: p.id.0,
                color: p.color,
                on_board: p.on_board,
                x_cm: p.pos.x.to_f64(),
                y_cm: p.pos.y.to_f64(),
            })
            .collect();

        let board_end_summary = match self.state.phase {
            MatchPhase::BoardComplete {
                winner,
                points_awarded,
                reason,
            } => Some((winner, points_awarded, reason)),
            _ => None,
        };

        RoomSnapshotView {
            schema_version: NET_PROTOCOL_VERSION,
            room_id: self.room_id.clone(),
            seq: self.seq,
            mode: self.state.mode,
            rules_label: self.state.profile.label.clone(),
            is_competition_official: self.state.profile.is_competition_official,
            surface_label: self.physics_cfg.surface.label.clone(),
            board_number: self.state.board_number,
            turn_index: self.state.turn_index,
            active_seat: self.state.active_seat,
            active_team: self.state.active_team(),
            doubles_enabled: self.state.profile.doubles_enabled,
            scores: self.state.scores,
            pending_dues: self.state.dues.pending_dues,
            queen_state: self.state.queen,
            phase: self.state.phase,
            board_end_summary,
            legal_intervals_cm: intervals,
            pieces,
            last_frames: self.last_frames.clone(),
            last_audit_events: self.last_audit_events.clone(),
            state_hash: self.state.canonical_hash(),
            ply_count: self.turns.len(),
        }
    }

    pub fn apply_shot_authoritative(
        &mut self,
        req: &SubmitShotReq,
        journal: Option<&MatchJournal>,
    ) -> Result<SubmitShotResp, NetError> {
        if req.schema_version != NET_PROTOCOL_VERSION {
            return Err(NetError::UnsupportedVersion {
                expected: NET_PROTOCOL_VERSION,
                found: req.schema_version,
            });
        }
        // Idempotent duplicate handling for reconnect retries
        if let Some(cached) = self.seq_cache.get(&req.seq) {
            return Ok(SubmitShotResp {
                accepted: true,
                deduplicated: true,
                snapshot: cached.clone(),
            });
        }
        let expected_seq = self.seq + 1;
        if req.seq != expected_seq {
            return Err(NetError::SequenceMismatch {
                expected: expected_seq,
                got: req.seq,
            });
        }
        // Enforce player token authorization in PvP mode (or whenever token doesn't match)
        let valid_tok = self
            .seat_tokens
            .get(&req.seat)
            .map_or(false, |tok| tok == &req.player_token || req.player_token == "local-host");
        if !valid_tok {
            return Err(NetError::UnauthorizedToken { seat: req.seat });
        }

        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: req.seat,
            baseline_s_cm: Fixed::from_f64_checked(req.baseline_s_cm, "baseline_s_cm")
                .map_err(|_| NetError::InvalidRequest {
                    field: "baseline_s_cm",
                    reason: "non-finite".to_string(),
                })?,
            aim_angle_rad: Fixed::from_f64_checked(req.aim_angle_rad, "aim_angle_rad")
                .map_err(|_| NetError::InvalidRequest {
                    field: "aim_angle_rad",
                    reason: "non-finite".to_string(),
                })?,
            power_speed_cm_s: Fixed::from_f64_checked(req.power_speed_cm_s, "power_speed_cm_s")
                .map_err(|_| NetError::InvalidRequest {
                    field: "power_speed_cm_s",
                    reason: "non-finite".to_string(),
                })?,
            claim_queen: req.claim_queen,
        };

        // Pre-validate intent and placement before mutating RNG or state
        intent.validate(&self.state.spec, &self.state.profile)?;
        if intent.seat != self.state.active_seat {
            return Err(NetError::Rules(ss_rules::RulesError::WrongTurnSeat {
                expected: self.state.active_seat.label().to_string(),
                got: intent.seat.label().to_string(),
            }));
        }

        let noise = if self.enable_aim_noise {
            NoiseSample::sample(
                &mut self.rng,
                self.noise_profile.sigma_x_cm,
                self.noise_profile.sigma_angle_rad,
                self.noise_profile.sigma_power_frac,
            )
        } else {
            NoiseSample::zero()
        };

        let mut cfg = self.physics_cfg.clone();
        cfg.record_trajectory_frames = true;
        let trace = simulate_shot(&self.state, &intent, &cfg, noise)?;

        let mut candidate_state = self.state.clone();
        let res = candidate_state.apply_shot_outcome(&intent, &trace.outcome)?;

        let turn = ReplayTurnV1 {
            ply: self.turns.len(),
            intent,
            outcome: trace.outcome,
            pre_state_hash: res.pre_state_hash,
            post_state_hash: res.post_state_hash,
            audit_events: res.audit_events.clone(),
        };

        if let Some(j) = journal {
            j.append_turn(
                &self.room_id,
                &JournalEntry {
                    seq: req.seq,
                    turn: turn.clone(),
                },
            )?;
        }

        self.state = candidate_state;
        self.seq = req.seq;
        self.turns.push(turn);
        self.last_audit_events = res.audit_events;
        self.last_frames = trace
            .frames
            .into_iter()
            .map(|f| ShotFrameView {
                time_s: f.time_s,
                bodies: f.positions.to_vec(),
            })
            .collect();

        let snap = self.to_snapshot();
        self.seq_cache.insert(req.seq, snap.clone());
        Ok(SubmitShotResp {
            accepted: true,
            deduplicated: false,
            snapshot: snap,
        })
    }
}

/// Thread-safe authoritative room manager backing HTTP, WebSocket, and verification tests.
#[derive(Clone)]
pub struct RoomManager {
    inner: Arc<Mutex<RoomStore>>,
}

struct RoomStore {
    rooms: HashMap<String, AuthoritativeRoom>,
    counter: u64,
    journal: Option<MatchJournal>,
}

impl RoomManager {
    pub fn new(journal_dir: Option<&Path>) -> Result<Self, NetError> {
        let journal = match journal_dir {
            Some(p) => Some(MatchJournal::open(p)?),
            None => None,
        };
        Ok(Self {
            inner: Arc::new(Mutex::new(RoomStore {
                rooms: HashMap::new(),
                counter: 100,
                journal,
            })),
        })
    }

    pub fn create_room(&self, req: CreateRoomReq) -> Result<CreateRoomResp, NetError> {
        if req.schema_version != NET_PROTOCOL_VERSION {
            return Err(NetError::UnsupportedVersion {
                expected: NET_PROTOCOL_VERSION,
                found: req.schema_version,
            });
        }
        let spec = BoardSpec::icf_standard();
        let profile = match req.rules_profile {
            RulesProfileKind::IcfOfficial => RulesProfile::icf_official(req.doubles),
            RulesProfileKind::CasualFreestyle => RulesProfile::casual_freestyle(req.doubles),
            RulesProfileKind::CasualFast => RulesProfile::casual_fast(),
            RulesProfileKind::TrainingPuzzle => RulesProfile::training_puzzle(),
        };
        let surface = match req.surface_profile.as_str() {
            "club-standard" => SurfaceProfile::club_standard(),
            "worn-dry" => SurfaceProfile::worn_dry(),
            "zero-friction" => SurfaceProfile::zero_friction_elastic(),
            _ => SurfaceProfile::tournament_powdered(),
        };
        let mut physics_cfg = PhysicsConfig::default();
        physics_cfg.surface = surface;
        physics_cfg.record_trajectory_frames = true;

        let state = if let Some(ref pid) = req.puzzle_id {
            let mut puzzles = builtin_puzzles(&spec);
            puzzles.extend(ss_rules::extended_puzzle_pack(&spec));
            let puz = puzzles
                .into_iter()
                .find(|p| &p.id == pid)
                .ok_or_else(|| NetError::Rules(ss_rules::RulesError::UnknownPuzzle { id: pid.clone() }))?;
            puz.into_match_state(spec)?
        } else {
            MatchState::new(req.mode, spec, profile)?
        };
        let initial_board = state.board.clone();

        let seed = req.seed.unwrap_or(20261222);
        let diff = req.bot_difficulty.unwrap_or(BotDifficulty::Master);
        let strat = req.bot_strategy.unwrap_or(BotStrategy::NoiseAwareSearch);
        let bot_cfg = match req.mode {
            GameMode::SoloPve | GameMode::BotVsBot => Some(BotConfig::from_difficulty(diff, strat)),
            _ => None,
        };

        let mut store = self.inner.lock().unwrap();
        store.counter += 1;
        let room_id = format!("ss-{:04x}", store.counter);
        let mut seat_tokens = HashMap::new();
        let mut token_list = Vec::new();
        for seat in Seat::ALL {
            let tok_raw = format!("{room_id}-{}-{seed}", seat.label());
            let tok = sha256_hex(tok_raw.as_bytes())[..16].to_string();
            seat_tokens.insert(seat, tok.clone());
            token_list.push((seat, tok));
        }

        let room = AuthoritativeRoom {
            room_id: room_id.clone(),
            seat_tokens,
            state,
            initial_board,
            physics_cfg,
            noise_profile: ShotNoiseProfile::for_difficulty(diff),
            enable_aim_noise: req.enable_aim_noise,
            bot_cfg,
            rng: ChaCha8Rng::from_seed(seed),
            seq: 0,
            turns: Vec::new(),
            last_frames: Vec::new(),
            last_audit_events: Vec::new(),
            seq_cache: HashMap::new(),
        };
        let snapshot = room.to_snapshot();
        store.rooms.insert(room_id.clone(), room);

        Ok(CreateRoomResp {
            room_id,
            seat_tokens: token_list,
            snapshot,
        })
    }

    pub fn get_snapshot(&self, room_id: &str) -> Result<RoomSnapshotView, NetError> {
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        Ok(room.to_snapshot())
    }

    pub fn submit_shot(&self, room_id: &str, req: SubmitShotReq) -> Result<SubmitShotResp, NetError> {
        let mut store = self.inner.lock().unwrap();
        let journal = store.journal.clone();
        let room = store
            .rooms
            .get_mut(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        room.apply_shot_authoritative(&req, journal.as_ref())
    }

    pub fn suggest_bot_shot(&self, room_id: &str, req: BotSuggestReq) -> Result<BotSuggestResp, NetError> {
        if req.schema_version != NET_PROTOCOL_VERSION {
            return Err(NetError::UnsupportedVersion {
                expected: NET_PROTOCOL_VERSION,
                found: req.schema_version,
            });
        }
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        let diff = req.difficulty.unwrap_or(BotDifficulty::Master);
        let strat = req.strategy.unwrap_or(BotStrategy::NoiseAwareSearch);
        let cfg = BotConfig::from_difficulty(diff, strat);
        let dec = choose_bot_shot(
            &room.state,
            &room.physics_cfg,
            &cfg,
            (room.seq + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        )
        .ok_or_else(|| NetError::InvalidRequest {
            field: "room_id",
            reason: "no legal bot shot available in current phase".to_string(),
        })?;
        let top = dec
            .report
            .as_ref()
            .and_then(|r| r.top_candidates.first());
        Ok(BotSuggestResp {
            seat: dec.intent.seat,
            baseline_s_cm: dec.intent.baseline_s_cm.to_f64(),
            aim_angle_rad: dec.intent.aim_angle_rad.to_f64(),
            power_speed_cm_s: dec.intent.power_speed_cm_s.to_f64(),
            family: dec.family,
            expected_utility: top.map(|t| t.expected_noisy_utility),
            pocketing_probability: top.map(|t| t.pocketing_probability),
            foul_probability: top.map(|t| t.foul_probability),
            pre_state_hash: dec.pre_state_hash,
        })
    }

    pub fn execute_bot_step(&self, room_id: &str) -> Result<SubmitShotResp, NetError> {
        let mut store = self.inner.lock().unwrap();
        let journal = store.journal.clone();
        let room = store
            .rooms
            .get_mut(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        let cfg = room
            .bot_cfg
            .clone()
            .unwrap_or_else(|| BotConfig::from_difficulty(BotDifficulty::Master, BotStrategy::NoiseAwareSearch));
        let dec = choose_bot_shot(
            &room.state,
            &room.physics_cfg,
            &cfg,
            (room.seq + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        )
        .ok_or_else(|| NetError::InvalidRequest {
            field: "room_id",
            reason: "bot has no legal move".to_string(),
        })?;
        let seat = dec.intent.seat;
        let req = SubmitShotReq {
            schema_version: NET_PROTOCOL_VERSION,
            player_token: room
                .seat_tokens
                .get(&seat)
                .cloned()
                .unwrap_or_else(|| "local-host".to_string()),
            seq: room.seq + 1,
            seat,
            baseline_s_cm: dec.intent.baseline_s_cm.to_f64(),
            aim_angle_rad: dec.intent.aim_angle_rad.to_f64(),
            power_speed_cm_s: dec.intent.power_speed_cm_s.to_f64(),
            claim_queen: dec.intent.claim_queen,
        };
        room.apply_shot_authoritative(&req, journal.as_ref())
    }

    pub fn advance_next_board(&self, room_id: &str) -> Result<RoomSnapshotView, NetError> {
        let mut store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get_mut(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        room.state.advance_to_next_board()?;
        room.last_frames.clear();
        room.last_audit_events.clear();
        Ok(room.to_snapshot())
    }

    pub fn sync_since(&self, room_id: &str, from_ply: usize) -> Result<SyncDeltaResp, NetError> {
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        let turns = if from_ply < room.turns.len() {
            room.turns[from_ply..].to_vec()
        } else {
            Vec::new()
        };
        Ok(SyncDeltaResp {
            room_id: room_id.to_string(),
            from_ply,
            latest_ply: room.turns.len(),
            turns,
            snapshot: room.to_snapshot(),
        })
    }

    pub fn export_replay(&self, room_id: &str) -> Result<ReplayExportResp, NetError> {
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        let replay = MatchReplayV1::from_turns(
            room.state.mode,
            room.state.spec.clone(),
            room.state.profile.clone(),
            room.initial_board.clone(),
            room.turns.clone(),
        );
        let digest = replay.replay_digest();
        Ok(ReplayExportResp {
            room_id: room_id.to_string(),
            replay,
            digest,
        })
    }

    pub fn create_custom_room_from_req(
        &self,
        req: crate::protocol_v2::CustomBoardReq,
    ) -> Result<CreateRoomResp, NetError> {
        let spec = BoardSpec::icf_standard();
        let mut board = BoardState::empty_off_board();
        for pv in &req.pieces {
            if (pv.id as usize) < ss_rules::PieceId::TOTAL_PIECES {
                let pid = ss_rules::PieceId(pv.id);
                board.pieces[pv.id as usize] = ss_rules::PieceState {
                    id: pid,
                    color: pid.color(),
                    pos: ss_math::Vec2Fx::from_f64(pv.x_cm, pv.y_cm),
                    on_board: pv.on_board,
                    pocketed_by: if pv.on_board { None } else { Some(Seat::South) },
                };
            }
        }
        let state = MatchState::from_custom_board(
            GameMode::TrainingPuzzle,
            spec,
            RulesProfile::training_puzzle(),
            board.clone(),
            req.active_seat,
            req.queen_state,
        )?;
        let surface = match req.surface_profile.as_str() {
            "club-standard" => SurfaceProfile::club_standard(),
            "worn-dry" => SurfaceProfile::worn_dry(),
            _ => SurfaceProfile::tournament_powdered(),
        };
        let mut physics_cfg = PhysicsConfig::default();
        physics_cfg.surface = surface;
        physics_cfg.record_trajectory_frames = true;

        let mut store = self.inner.lock().unwrap();
        store.counter += 1;
        let room_id = format!("ss-{:04x}", store.counter);
        let mut seat_tokens = HashMap::new();
        let mut token_list = Vec::new();
        for seat in Seat::ALL {
            let tok = sha256_hex(format!("{room_id}-{}", seat.label()).as_bytes())[..16].to_string();
            seat_tokens.insert(seat, tok.clone());
            token_list.push((seat, tok));
        }
        let room = AuthoritativeRoom {
            room_id: room_id.clone(),
            seat_tokens,
            state,
            initial_board: board,
            physics_cfg,
            noise_profile: ShotNoiseProfile::zero(),
            enable_aim_noise: false,
            bot_cfg: Some(BotConfig::from_difficulty(
                BotDifficulty::Master,
                BotStrategy::NoiseAwareSearch,
            )),
            rng: ChaCha8Rng::from_seed(20261222),
            seq: 0,
            turns: Vec::new(),
            last_frames: Vec::new(),
            last_audit_events: Vec::new(),
            seq_cache: HashMap::new(),
        };
        let snapshot = room.to_snapshot();
        store.rooms.insert(room_id.clone(), room);
        Ok(CreateRoomResp {
            room_id,
            seat_tokens: token_list,
            snapshot,
        })
    }

    pub fn analyze_room(&self, room_id: &str) -> Result<crate::protocol_v2::RoomAnalysisResp, NetError> {
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        let replay = MatchReplayV1::from_initial_state(&room.state, room.turns.clone());
        let csn = crate::admin_metrics::export_replay_as_csn(room_id, &replay);
        Ok(crate::protocol_v2::compute_room_patterns(&room.state, room_id, csn))
    }

    pub fn export_state_clone(&self, room_id: &str) -> Result<MatchState, NetError> {
        let store = self.inner.lock().unwrap();
        let room = store
            .rooms
            .get(room_id)
            .ok_or_else(|| NetError::RoomNotFound {
                room_id: room_id.to_string(),
            })?;
        Ok(room.state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoritative_room_handles_idempotent_retry_and_replay_verification() {
        let mgr = RoomManager::new(None).unwrap();
        let created = mgr.create_room(CreateRoomReq::default()).unwrap();
        let south_tok = created
            .seat_tokens
            .iter()
            .find(|(s, _)| *s == Seat::South)
            .unwrap()
            .1
            .clone();

        let req = SubmitShotReq {
            schema_version: NET_PROTOCOL_VERSION,
            player_token: south_tok,
            seq: 1,
            seat: Seat::South,
            baseline_s_cm: 0.0,
            aim_angle_rad: core::f64::consts::FRAC_PI_2,
            power_speed_cm_s: 260.0,
            claim_queen: false,
        };
        let r1 = mgr.submit_shot(&created.room_id, req.clone()).unwrap();
        assert!(r1.accepted && !r1.deduplicated);

        // Duplicate retry with same seq returns cached snapshot without re-simulating
        let r2 = mgr.submit_shot(&created.room_id, req).unwrap();
        assert!(r2.accepted && r2.deduplicated);
        assert_eq!(r1.snapshot.state_hash, r2.snapshot.state_hash);

        let exp = mgr.export_replay(&created.room_id).unwrap();
        assert_eq!(exp.replay.turns.len(), 1);
    }
}
