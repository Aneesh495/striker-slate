use serde::{Deserialize, Serialize};
use ss_math::DigestBuilder;

use crate::board::{BoardState, Seat};
use crate::error::RulesError;
use crate::events::{PhysicsShotOutcome, ShotIntent};
use crate::fsm::{MatchPhase, MatchState, QueenState, RuleAuditEvent};
use crate::spec::{BoardSpec, GameMode, RulesProfile, RULES_SCHEMA_VERSION};

/// Snapshot of board and rule state used for reconnects and negative-control checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardSnapshotV1 {
    pub schema_version: u32,
    pub match_state: MatchState,
    pub state_hash: String,
}

/// Single recorded ply inside a deterministic match replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayTurnV1 {
    pub ply: usize,
    pub intent: ShotIntent,
    pub outcome: PhysicsShotOutcome,
    pub pre_state_hash: String,
    pub post_state_hash: String,
    pub audit_events: Vec<RuleAuditEvent>,
}

/// Complete versioned Carrom match replay log with cryptographic state chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchReplayV1 {
    pub schema_version: u32,
    pub mode: GameMode,
    pub spec: BoardSpec,
    pub profile: RulesProfile,
    pub initial_board: BoardState,
    pub initial_seat: Seat,
    pub initial_queen: QueenState,
    pub initial_phase: MatchPhase,
    pub turns: Vec<ReplayTurnV1>,
    pub final_state_hash: String,
}

impl MatchReplayV1 {
    pub fn from_turns(
        mode: GameMode,
        spec: BoardSpec,
        profile: RulesProfile,
        initial_board: BoardState,
        turns: Vec<ReplayTurnV1>,
    ) -> Self {
        let final_state_hash = turns
            .last()
            .map(|t| t.post_state_hash.clone())
            .unwrap_or_else(|| initial_board.canonical_hash());
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            mode,
            spec,
            profile,
            initial_board,
            initial_seat: Seat::South,
            initial_queen: QueenState::OnBoard,
            initial_phase: MatchPhase::Break { attempts_used: 0 },
            turns,
            final_state_hash,
        }
    }

    pub fn from_initial_state(initial: &MatchState, turns: Vec<ReplayTurnV1>) -> Self {
        let final_state_hash = turns
            .last()
            .map(|t| t.post_state_hash.clone())
            .unwrap_or_else(|| initial.canonical_hash());
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            mode: initial.mode,
            spec: initial.spec.clone(),
            profile: initial.profile.clone(),
            initial_board: initial.board.clone(),
            initial_seat: initial.active_seat,
            initial_queen: initial.queen,
            initial_phase: initial.phase,
            turns,
            final_state_hash,
        }
    }

    /// Re-executes every ply against `MatchState` and verifies hashes and rule invariants.
    pub fn verify_chain(&self) -> Result<MatchState, RulesError> {
        if self.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        let mut state = MatchState::new(self.mode, self.spec.clone(), self.profile.clone())?;
        state.board = self.initial_board.clone();
        state.active_seat = self.initial_seat;
        state.break_seat = self.initial_seat;
        state.queen = self.initial_queen;
        state.phase = self.initial_phase;
        state.board.validate(&state.spec)?;

        for (idx, turn) in self.turns.iter().enumerate() {
            if turn.ply != idx {
                return Err(RulesError::ReplayVerificationFailed {
                    ply: idx,
                    reason: format!("expected ply {idx}, found {}", turn.ply),
                });
            }
            if matches!(state.phase, crate::fsm::MatchPhase::BoardComplete { .. }) {
                state.advance_to_next_board()?;
            }
            let current_hash = state.canonical_hash();
            if current_hash != turn.pre_state_hash {
                return Err(RulesError::ReplayVerificationFailed {
                    ply: idx,
                    reason: format!(
                        "pre_state_hash mismatch: expected {}, recorded {}",
                        current_hash, turn.pre_state_hash
                    ),
                });
            }
            let res = state.apply_shot_outcome(&turn.intent, &turn.outcome)?;
            if res.post_state_hash != turn.post_state_hash {
                return Err(RulesError::ReplayVerificationFailed {
                    ply: idx,
                    reason: format!(
                        "post_state_hash mismatch: expected {}, recorded {}",
                        res.post_state_hash, turn.post_state_hash
                    ),
                });
            }
            if res.audit_events != turn.audit_events {
                return Err(RulesError::ReplayVerificationFailed {
                    ply: idx,
                    reason: "rule audit events differ from deterministic recomputation".to_string(),
                });
            }
        }

        let actual_final = state.canonical_hash();
        if actual_final != self.final_state_hash {
            return Err(RulesError::ReplayVerificationFailed {
                ply: self.turns.len(),
                reason: format!(
                    "final_state_hash mismatch: expected {}, recorded {}",
                    actual_final, self.final_state_hash
                ),
            });
        }
        Ok(state)
    }

    pub fn replay_digest(&self) -> String {
        let mut db = DigestBuilder::new("ss-replay-v1");
        db.update_u64(self.schema_version as u64);
        db.update_str(&self.initial_board.canonical_hash());
        for t in &self.turns {
            db.update_u64(t.ply as u64);
            db.update_str(&t.pre_state_hash);
            db.update_str(&t.post_state_hash);
            db.update_str(&t.outcome.trace_hash);
        }
        db.update_str(&self.final_state_hash);
        db.finalize_hex()
    }
}
