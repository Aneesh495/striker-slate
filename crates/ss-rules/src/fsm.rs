use serde::{Deserialize, Serialize};
use ss_math::DigestBuilder;

use crate::board::{spiral_center_placement, standard_icf_rack, BoardState, PieceColor, PieceId, Seat, Team};
use crate::error::RulesError;
use crate::events::{PhysicsShotOutcome, ShotIntent};
use crate::placement::validate_striker_placement;
use crate::spec::{BoardSpec, GameMode, RulesProfile, RULES_SCHEMA_VERSION};

/// Status of the Red Queen within the current Carrom board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueenState {
    OnBoard,
    PendingCover { holder_team: Team, pocketed_turn_index: u32 },
    Covered { holder_team: Team },
    ReturnedToCenter,
}

/// Reason a board terminated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardEndReason {
    ClearedAllCoins,
    ClearedWithQueenCover,
    ForfeitedLastCoinWithUncoveredQueen,
    OpponentClearedOnFoul,
}

/// Overall match lifecycle phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchPhase {
    Break { attempts_used: u32 },
    NormalPlay,
    BoardComplete { winner: Team, points_awarded: u32, reason: BoardEndReason },
    MatchComplete { winner: Team, scores: [u32; 2] },
}

/// Pending due/penalty pieces owed back to the center of the board by each team.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueState {
    pub pending_dues: [u32; 2],
}

/// Structured audit events emitted for every rule decision on a stroke.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleAuditEvent {
    BreakRetried { seat: Seat, attempt: u32 },
    BreakCompleted { seat: Seat },
    PiecePocketed { piece_id: PieceId, color: PieceColor, by_seat: Seat },
    QueenPocketedPendingCover { by_team: Team },
    QueenCovered { by_team: Team },
    QueenReturned { reason: String },
    StrikerFaultDue { team: Team, dues_added: u32 },
    DuePaidToCenter { team: Team, piece_id: PieceId },
    TurnContinues { seat: Seat },
    TurnPassed { from: Seat, to: Seat },
    BoardScored { board_number: u32, winner: Team, points: u32, reason: BoardEndReason },
    MatchFinished { winner: Team, scores: [u32; 2] },
}

/// Summary returned after applying one shot outcome to `MatchState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnResolution {
    pub pre_state_hash: String,
    pub post_state_hash: String,
    pub audit_events: Vec<RuleAuditEvent>,
    pub turn_kept: bool,
    pub board_ended: bool,
    pub match_ended: bool,
}

/// Full deterministic match state for all Carrom modes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchState {
    pub schema_version: u32,
    pub mode: GameMode,
    pub spec: BoardSpec,
    pub profile: RulesProfile,
    pub board_number: u32,
    pub turn_index: u32,
    pub break_seat: Seat,
    pub active_seat: Seat,
    pub board: BoardState,
    pub queen: QueenState,
    pub dues: DueState,
    pub scores: [u32; 2],
    pub phase: MatchPhase,
}

impl MatchState {
    pub fn new(mode: GameMode, spec: BoardSpec, profile: RulesProfile) -> Result<Self, RulesError> {
        spec.validate()?;
        profile.validate()?;
        let board = standard_icf_rack(&spec, Seat::South);
        board.validate(&spec)?;
        Ok(Self {
            schema_version: RULES_SCHEMA_VERSION,
            mode,
            spec,
            profile,
            board_number: 1,
            turn_index: 0,
            break_seat: Seat::South,
            active_seat: Seat::South,
            board,
            queen: QueenState::OnBoard,
            dues: DueState::default(),
            scores: [0, 0],
            phase: MatchPhase::Break { attempts_used: 0 },
        })
    }

    /// Initializes a match from an explicit custom board setup (for training/puzzles/tests).
    pub fn from_custom_board(
        mode: GameMode,
        spec: BoardSpec,
        profile: RulesProfile,
        board: BoardState,
        active_seat: Seat,
        queen: QueenState,
    ) -> Result<Self, RulesError> {
        spec.validate()?;
        profile.validate()?;
        board.validate(&spec)?;
        Ok(Self {
            schema_version: RULES_SCHEMA_VERSION,
            mode,
            spec,
            profile,
            board_number: 1,
            turn_index: 0,
            break_seat: active_seat,
            active_seat,
            board,
            queen,
            dues: DueState::default(),
            scores: [0, 0],
            phase: MatchPhase::NormalPlay,
        })
    }

    #[inline]
    pub fn active_team(&self) -> Team {
        self.active_seat.team()
    }

    #[inline]
    pub fn next_seat(&self, current: Seat) -> Seat {
        if self.profile.doubles_enabled {
            current.next_doubles()
        } else {
            current.next_singles()
        }
    }

    pub fn canonical_hash(&self) -> String {
        let mut db = DigestBuilder::new("ss-match-v1");
        db.update_u64(self.schema_version as u64);
        db.update_str(self.mode.as_str());
        db.update_u64(self.board_number as u64);
        db.update_u64(self.turn_index as u64);
        db.update_u64(self.break_seat as u64);
        db.update_u64(self.active_seat as u64);
        db.update_str(&self.board.canonical_hash());
        db.update_u64(self.dues.pending_dues[0] as u64);
        db.update_u64(self.dues.pending_dues[1] as u64);
        db.update_u64(self.scores[0] as u64);
        db.update_u64(self.scores[1] as u64);
        match self.queen {
            QueenState::OnBoard => db.update_u64(0),
            QueenState::PendingCover { holder_team, pocketed_turn_index } => {
                db.update_u64(1);
                db.update_u64(holder_team as u64);
                db.update_u64(pocketed_turn_index as u64);
            }
            QueenState::Covered { holder_team } => {
                db.update_u64(2);
                db.update_u64(holder_team as u64);
            }
            QueenState::ReturnedToCenter => db.update_u64(3),
        }
        db.finalize_hex()
    }

    /// Starts the next board after `BoardComplete`, rotating the breaking seat.
    pub fn advance_to_next_board(&mut self) -> Result<(), RulesError> {
        match self.phase {
            MatchPhase::BoardComplete { .. } => {}
            MatchPhase::MatchComplete { .. } => return Err(RulesError::MatchAlreadyComplete),
            _ => {
                return Err(RulesError::InvalidBoardState {
                    reason: "cannot advance board while current board is still active".to_string(),
                });
            }
        }
        self.board_number += 1;
        self.turn_index = 0;
        self.break_seat = self.next_seat(self.break_seat);
        self.active_seat = self.break_seat;
        self.board = standard_icf_rack(&self.spec, self.break_seat);
        self.queen = QueenState::OnBoard;
        self.dues = DueState::default();
        self.phase = MatchPhase::Break { attempts_used: 0 };
        Ok(())
    }

    /// Applies one shot intent + physics outcome atomically after validating all invariants.
    pub fn apply_shot_outcome(
        &mut self,
        intent: &ShotIntent,
        outcome: &PhysicsShotOutcome,
    ) -> Result<TurnResolution, RulesError> {
        if matches!(
            self.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        ) {
            return Err(RulesError::MatchAlreadyComplete);
        }
        if intent.seat != self.active_seat {
            return Err(RulesError::WrongTurnSeat {
                expected: self.active_seat.label().to_string(),
                got: intent.seat.label().to_string(),
            });
        }
        intent.validate(&self.spec, &self.profile)?;
        let placement = validate_striker_placement(
            &self.board,
            &self.spec,
            &self.profile,
            intent.seat,
            intent.baseline_s_cm,
        )?;
        if !placement.legal {
            return Err(RulesError::IllegalPlacement {
                s_cm: intent.baseline_s_cm.to_f64(),
                reason: placement.reason.unwrap_or_else(|| "illegal position".to_string()),
            });
        }
        if outcome.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: outcome.schema_version,
            });
        }

        let pre_hash = self.canonical_hash();
        let mut next = self.clone();
        let mut events = Vec::new();
        let actor_seat = next.active_seat;
        let actor_team = actor_seat.team();
        let opp_team = actor_team.opponent();

        // Snapshot prior pocketed count to check ICF queen eligibility
        let prior_own_pocketed = next.board.count_pocketed(actor_team.piece_color());

        // Apply physical final positions cleanly
        for &(pid, on_board, pos) in &outcome.final_positions {
            let slot = &mut next.board.pieces[pid.0 as usize];
            if slot.id != pid {
                return Err(RulesError::InconsistentPhysicsOutcome {
                    reason: format!("mismatched piece id {}", pid.0),
                });
            }
            let was_on_board = slot.on_board;
            slot.on_board = on_board;
            slot.pos = pos;
            if was_on_board && !on_board {
                slot.pocketed_by = Some(actor_seat);
            }
        }

        let mut own_pocketed_count = 0_u32;
        let mut _opp_pocketed_count = 0_u32;
        let mut queen_pocketed_now = false;

        for pe in &outcome.pocketed_pieces {
            events.push(RuleAuditEvent::PiecePocketed {
                piece_id: pe.piece_id,
                color: pe.color,
                by_seat: actor_seat,
            });
            match pe.color {
                PieceColor::Queen => queen_pocketed_now = true,
                c if c == actor_team.piece_color() => own_pocketed_count += 1,
                _ => _opp_pocketed_count += 1,
            }
        }

        let striker_fouled = outcome.striker_pocketed.is_some();

        // Handle Break 3-attempt logic if still in Break phase
        let mut break_retry_only = false;
        if let MatchPhase::Break { attempts_used } = next.phase {
            if !outcome.contact_summary.pack_disturbed
                && !striker_fouled
                && outcome.pocketed_pieces.is_empty()
            {
                let next_attempts = attempts_used + 1;
                if next_attempts < next.profile.break_attempts_limit {
                    next.phase = MatchPhase::Break {
                        attempts_used: next_attempts,
                    };
                    events.push(RuleAuditEvent::BreakRetried {
                        seat: actor_seat,
                        attempt: next_attempts,
                    });
                    break_retry_only = true;
                } else {
                    next.phase = MatchPhase::NormalPlay;
                    events.push(RuleAuditEvent::BreakCompleted { seat: actor_seat });
                }
            } else {
                next.phase = MatchPhase::NormalPlay;
                events.push(RuleAuditEvent::BreakCompleted { seat: actor_seat });
            }
        }

        // Track Queen state updates
        let was_pending_cover_for_actor = matches!(
            next.queen,
            QueenState::PendingCover { holder_team, .. } if holder_team == actor_team
        );

        let return_queen = |reason: &str, state: &mut MatchState, evs: &mut Vec<RuleAuditEvent>| {
            if let Some(pos) = spiral_center_placement(&state.board, &state.spec) {
                let q = &mut state.board.pieces[PieceId::QUEEN.0 as usize];
                q.on_board = true;
                q.pos = pos;
                q.pocketed_by = None;
            }
            state.queen = QueenState::ReturnedToCenter;
            evs.push(RuleAuditEvent::QueenReturned {
                reason: reason.to_string(),
            });
        };

        if striker_fouled {
            next.dues.pending_dues[actor_team.index()] += 1;
            events.push(RuleAuditEvent::StrikerFaultDue {
                team: actor_team,
                dues_added: 1,
            });
            if queen_pocketed_now || was_pending_cover_for_actor {
                return_queen(
                    "striker pocketed on queen or cover stroke",
                    &mut next,
                    &mut events,
                );
            }
        } else if queen_pocketed_now {
            let eligible = !next.profile.queen_requires_prior_own_coin
                || prior_own_pocketed > 0
                || own_pocketed_count > 0;
            if !eligible {
                return_queen(
                    "queen pocketed before any own carromman under ICF eligibility rule",
                    &mut next,
                    &mut events,
                );
            } else if own_pocketed_count > 0 {
                next.queen = QueenState::Covered {
                    holder_team: actor_team,
                };
                events.push(RuleAuditEvent::QueenCovered {
                    by_team: actor_team,
                });
            } else {
                next.queen = QueenState::PendingCover {
                    holder_team: actor_team,
                    pocketed_turn_index: next.turn_index,
                };
                events.push(RuleAuditEvent::QueenPocketedPendingCover {
                    by_team: actor_team,
                });
            }
        } else if was_pending_cover_for_actor {
            if own_pocketed_count > 0 {
                next.queen = QueenState::Covered {
                    holder_team: actor_team,
                };
                events.push(RuleAuditEvent::QueenCovered {
                    by_team: actor_team,
                });
            } else {
                return_queen(
                    "failed to cover queen on immediate subsequent stroke",
                    &mut next,
                    &mut events,
                );
            }
        }

        // Pay any pending dues for both teams if pocketed coins exist to return to center
        for team in [Team::White, Team::Black] {
            while next.dues.pending_dues[team.index()] > 0 {
                let candidate = next
                    .board
                    .pieces
                    .iter()
                    .find(|p| !p.on_board && p.color == team.piece_color())
                    .map(|p| p.id);
                if let Some(pid) = candidate {
                    if let Some(pos) = spiral_center_placement(&next.board, &next.spec) {
                        let slot = &mut next.board.pieces[pid.0 as usize];
                        slot.on_board = true;
                        slot.pos = pos;
                        slot.pocketed_by = None;
                        next.dues.pending_dues[team.index()] -= 1;
                        events.push(RuleAuditEvent::DuePaidToCenter { team, piece_id: pid });
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        // Check if board has finished
        let white_left = next.board.count_on_board(PieceColor::White);
        let black_left = next.board.count_on_board(PieceColor::Black);
        let queen_uncovered_on_board = matches!(
            next.queen,
            QueenState::OnBoard | QueenState::ReturnedToCenter | QueenState::PendingCover { .. }
        );

        let board_result: Option<(Team, BoardEndReason)> = if white_left == 0 && black_left == 0 {
            if queen_uncovered_on_board && next.profile.forfeit_board_if_last_coin_with_uncovered_queen {
                Some((opp_team, BoardEndReason::ForfeitedLastCoinWithUncoveredQueen))
            } else {
                Some((actor_team, BoardEndReason::ClearedAllCoins))
            }
        } else if white_left == 0 {
            if actor_team == Team::White {
                if queen_uncovered_on_board && next.profile.forfeit_board_if_last_coin_with_uncovered_queen {
                    Some((Team::Black, BoardEndReason::ForfeitedLastCoinWithUncoveredQueen))
                } else if matches!(next.queen, QueenState::Covered { holder_team: Team::White }) {
                    Some((Team::White, BoardEndReason::ClearedWithQueenCover))
                } else {
                    Some((Team::White, BoardEndReason::ClearedAllCoins))
                }
            } else {
                Some((Team::White, BoardEndReason::OpponentClearedOnFoul))
            }
        } else if black_left == 0 {
            if actor_team == Team::Black {
                if queen_uncovered_on_board && next.profile.forfeit_board_if_last_coin_with_uncovered_queen {
                    Some((Team::White, BoardEndReason::ForfeitedLastCoinWithUncoveredQueen))
                } else if matches!(next.queen, QueenState::Covered { holder_team: Team::Black }) {
                    Some((Team::Black, BoardEndReason::ClearedWithQueenCover))
                } else {
                    Some((Team::Black, BoardEndReason::ClearedAllCoins))
                }
            } else {
                Some((Team::Black, BoardEndReason::OpponentClearedOnFoul))
            }
        } else {
            None
        };

        let mut turn_kept = false;
        let mut board_ended = false;
        let mut match_ended = false;

        if let Some((winner, reason)) = board_result {
            board_ended = true;
            let loser_coins = next.board.count_on_board(winner.opponent().piece_color());
            let queen_pts = match next.queen {
                QueenState::Covered { holder_team } if holder_team == winner => {
                    if next.scores[winner.index()] < next.profile.queen_score_cap {
                        next.profile.queen_bonus_points
                    } else {
                        0
                    }
                }
                _ => {
                    if reason == BoardEndReason::ForfeitedLastCoinWithUncoveredQueen
                        && next.scores[winner.index()] < next.profile.queen_score_cap
                    {
                        next.profile.queen_bonus_points
                    } else {
                        0
                    }
                }
            };
            let pts = loser_coins + queen_pts;
            next.scores[winner.index()] =
                (next.scores[winner.index()] + pts).min(next.profile.target_match_points);
            events.push(RuleAuditEvent::BoardScored {
                board_number: next.board_number,
                winner,
                points: pts,
                reason,
            });
            if next.scores[winner.index()] >= next.profile.target_match_points
                || next.board_number >= next.profile.max_boards_per_match
            {
                let match_winner = if next.scores[0] >= next.scores[1] {
                    Team::White
                } else {
                    Team::Black
                };
                next.phase = MatchPhase::MatchComplete {
                    winner: match_winner,
                    scores: next.scores,
                };
                match_ended = true;
                events.push(RuleAuditEvent::MatchFinished {
                    winner: match_winner,
                    scores: next.scores,
                });
            } else {
                next.phase = MatchPhase::BoardComplete {
                    winner,
                    points_awarded: pts,
                    reason,
                };
            }
        } else if break_retry_only {
            turn_kept = true;
            events.push(RuleAuditEvent::TurnContinues { seat: actor_seat });
        } else {
            let pending_now = matches!(
                next.queen,
                QueenState::PendingCover { holder_team, .. } if holder_team == actor_team
            );
            if !striker_fouled && (own_pocketed_count > 0 || pending_now) {
                turn_kept = true;
                events.push(RuleAuditEvent::TurnContinues { seat: actor_seat });
            } else {
                let to = next.next_seat(actor_seat);
                next.active_seat = to;
                events.push(RuleAuditEvent::TurnPassed {
                    from: actor_seat,
                    to,
                });
            }
        }

        // Verify explicit queen claim invariant if requested (reject contradictory claim)
        if intent.claim_queen && !queen_pocketed_now && !was_pending_cover_for_actor {
            return Err(RulesError::InvalidShotIntent {
                field: "claim_queen",
                reason: "shot claimed queen cover when queen was neither pocketed nor pending".to_string(),
            });
        }

        next.turn_index += 1;
        next.board.validate(&next.spec)?;
        let post_hash = next.canonical_hash();
        *self = next;

        Ok(TurnResolution {
            pre_state_hash: pre_hash,
            post_state_hash: post_hash,
            audit_events: events,
            turn_kept,
            board_ended,
            match_ended,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{ContactSummary, PocketedPieceEvent, StrikerPocketEvent};
    use ss_math::{Fixed, Vec2Fx};

    fn make_outcome_from_board(
        board: &BoardState,
        pocketed: Vec<PocketedPieceEvent>,
        striker_pocketed: Option<StrikerPocketEvent>,
        pack_disturbed: bool,
    ) -> PhysicsShotOutcome {
        let mut final_positions = [(PieceId(0), false, Vec2Fx::ZERO); PieceId::TOTAL_PIECES];
        for (i, p) in board.pieces.iter().enumerate() {
            let still_on = p.on_board && !pocketed.iter().any(|e| e.piece_id == p.id);
            final_positions[i] = (p.id, still_on, p.pos);
        }
        PhysicsShotOutcome {
            schema_version: RULES_SCHEMA_VERSION,
            final_positions,
            pocketed_pieces: pocketed,
            striker_pocketed,
            contact_summary: ContactSummary {
                first_coin_hit: Some(PieceId(0)),
                total_coin_contacts: 1,
                total_rail_contacts: 0,
                max_speed_cm_s: Fixed::from_f64(120.0),
                pack_disturbed,
            },
            trace_hash: "test-trace".to_string(),
        }
    }

    #[test]
    fn queen_cover_and_foul_edge_cases() {
        let spec = BoardSpec::icf_standard();
        let profile = RulesProfile::icf_official(false);
        let mut m = MatchState::new(GameMode::LocalHotSeat, spec.clone(), profile).unwrap();

        // First pocket 1 white coin (PieceId(0)) so ICF prior-coin eligibility is met
        let out1 = make_outcome_from_board(
            &m.board,
            vec![PocketedPieceEvent {
                piece_id: PieceId(0),
                color: PieceColor::White,
                pocket_index: 0,
                time_s: Fixed::from_f64(0.3),
            }],
            None,
            true,
        );
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::FRAC_PI_2,
            power_speed_cm_s: Fixed::from_f64(220.0),
            claim_queen: false,
        };
        let res1 = m.apply_shot_outcome(&intent, &out1).unwrap();
        assert!(res1.turn_kept);

        // Next pocket Queen alone -> PendingCover
        let out2 = make_outcome_from_board(
            &m.board,
            vec![PocketedPieceEvent {
                piece_id: PieceId::QUEEN,
                color: PieceColor::Queen,
                pocket_index: 1,
                time_s: Fixed::from_f64(0.4),
            }],
            None,
            true,
        );
        let res2 = m.apply_shot_outcome(&intent, &out2).unwrap();
        assert!(res2.turn_kept);
        assert!(matches!(m.queen, QueenState::PendingCover { holder_team: Team::White, .. }));

        // Next stroke: foul (striker pocketed) -> Queen returns to center + due paid!
        let out3 = make_outcome_from_board(
            &m.board,
            vec![],
            Some(StrikerPocketEvent {
                pocket_index: 2,
                time_s: Fixed::from_f64(0.5),
            }),
            true,
        );
        let res3 = m.apply_shot_outcome(&intent, &out3).unwrap();
        assert!(!res3.turn_kept);
        assert_eq!(m.queen, QueenState::ReturnedToCenter);
        assert!(m.board.pieces[PieceId::QUEEN.0 as usize].on_board);
        // White's due was immediately repaid by returning PieceId(0) to center
        assert_eq!(m.board.count_on_board(PieceColor::White), 9);
        assert_eq!(m.active_seat, Seat::North);
    }

    #[test]
    fn doubles_turn_rotation_is_clockwise_right_hand() {
        let spec = BoardSpec::icf_standard();
        let profile = RulesProfile::icf_official(true);
        let m = MatchState::new(GameMode::LocalHotSeat, spec, profile).unwrap();
        assert_eq!(m.next_seat(Seat::South), Seat::East);
        assert_eq!(m.next_seat(Seat::East), Seat::North);
        assert_eq!(m.next_seat(Seat::North), Seat::West);
        assert_eq!(m.next_seat(Seat::West), Seat::South);
    }
}
