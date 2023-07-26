use serde::{Deserialize, Serialize};

use crate::board::{PieceColor, PieceId, Seat, Team};
use crate::fsm::RuleAuditEvent;
use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InfractionKind {
    StrikerPocketDue,
    QueenUncoveredReturned,
    DuePieceRestored,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoulLedgerEntry {
    pub ply: usize,
    pub seat: Seat,
    pub team: Team,
    pub kind: InfractionKind,
    pub detail: String,
    pub restored_piece_id: Option<PieceId>,
    pub restored_color: Option<PieceColor>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchFoulLedger {
    pub entries: Vec<FoulLedgerEntry>,
    pub total_striker_dues_white: usize,
    pub total_striker_dues_black: usize,
    pub total_queen_returns: usize,
    pub total_dues_repaid: usize,
}

impl MatchFoulLedger {
    /// Extracts an ordered foul, due-repayment, and Queen-return audit ledger from a `MatchReplayV1`.
    pub fn from_replay(replay: &MatchReplayV1) -> Self {
        let mut ledger = Self::default();
        for turn in &replay.turns {
            let seat = turn.intent.seat;
            let team = seat.team();
            for ev in &turn.audit_events {
                match ev {
                    RuleAuditEvent::StrikerFaultDue { team: ft, dues_added } => {
                        match ft {
                            Team::White => ledger.total_striker_dues_white += *dues_added as usize,
                            Team::Black => ledger.total_striker_dues_black += *dues_added as usize,
                        }
                        ledger.entries.push(FoulLedgerEntry {
                            ply: turn.ply,
                            seat,
                            team: *ft,
                            kind: InfractionKind::StrikerPocketDue,
                            detail: format!("Striker pocketed; added {dues_added} due piece(s)"),
                            restored_piece_id: None,
                            restored_color: None,
                        });
                    }
                    RuleAuditEvent::DuePaidToCenter { team: pt, piece_id } => {
                        ledger.total_dues_repaid += 1;
                        let col = if piece_id.0 < 9 {
                            PieceColor::White
                        } else if piece_id.0 < 18 {
                            PieceColor::Black
                        } else {
                            PieceColor::Queen
                        };
                        ledger.entries.push(FoulLedgerEntry {
                            ply: turn.ply,
                            seat,
                            team: *pt,
                            kind: InfractionKind::DuePieceRestored,
                            detail: format!("Returned due piece {} to center circle", piece_id.0),
                            restored_piece_id: Some(*piece_id),
                            restored_color: Some(col),
                        });
                    }
                    RuleAuditEvent::QueenReturned { reason } => {
                        ledger.total_queen_returns += 1;
                        ledger.entries.push(FoulLedgerEntry {
                            ply: turn.ply,
                            seat,
                            team,
                            kind: InfractionKind::QueenUncoveredReturned,
                            detail: reason.clone(),
                            restored_piece_id: Some(PieceId(18)),
                            restored_color: Some(PieceColor::Queen),
                        });
                    }
                    _ => {}
                }
            }
        }
        ledger
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardState;
    use crate::events::{ContactSummary, PhysicsShotOutcome, ShotIntent};
    use crate::replay::ReplayTurnV1;
    use crate::spec::{BoardSpec, GameMode, RulesProfile, RULES_SCHEMA_VERSION};
    use ss_math::Fixed;

    #[test]
    fn foul_ledger_summarizes_striker_dues_and_queen_returns() {
        let spec = BoardSpec::icf_standard();
        let board = BoardState::empty_off_board();
        let intent = ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: Seat::South,
            baseline_s_cm: Fixed::ZERO,
            aim_angle_rad: Fixed::from_f64(1.57),
            power_speed_cm_s: Fixed::from_f64(120.0),
            claim_queen: false,
        };
        let dummy_outcome = PhysicsShotOutcome {
            schema_version: RULES_SCHEMA_VERSION,
            final_positions: std::array::from_fn(|i| (PieceId(i as u8), false, ss_math::Vec2Fx::ZERO)),
            pocketed_pieces: vec![],
            striker_pocketed: None,
            contact_summary: ContactSummary {
                first_coin_hit: None,
                total_coin_contacts: 0,
                total_rail_contacts: 0,
                max_speed_cm_s: Fixed::ZERO,
                pack_disturbed: false,
            },
            trace_hash: "00".to_string(),
        };
        let turn = ReplayTurnV1 {
            ply: 0,
            intent,
            outcome: dummy_outcome,
            pre_state_hash: "a".to_string(),
            post_state_hash: "b".to_string(),
            audit_events: vec![
                RuleAuditEvent::StrikerFaultDue {
                    team: Team::White,
                    dues_added: 1,
                },
                RuleAuditEvent::DuePaidToCenter {
                    team: Team::White,
                    piece_id: PieceId(0),
                },
                RuleAuditEvent::QueenReturned {
                    reason: "cover failed".to_string(),
                },
            ],
        };
        let replay = MatchReplayV1::from_turns(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
            board,
            vec![turn],
        );
        let ledger = MatchFoulLedger::from_replay(&replay);
        assert_eq!(ledger.total_striker_dues_white, 1);
        assert_eq!(ledger.total_dues_repaid, 1);
        assert_eq!(ledger.total_queen_returns, 1);
        assert_eq!(ledger.entries.len(), 3);
    }
}
