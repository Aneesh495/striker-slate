use serde::{Deserialize, Serialize};

use crate::board::{PieceColor, Seat, Team};
use crate::fsm::{BoardEndReason, RuleAuditEvent};
use crate::replay::MatchReplayV1;

/// Detailed scorecard for a single completed Carrom board within a match.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardScorecard {
    pub board_number: u32,
    pub winner: Team,
    pub points_awarded: u32,
    pub reason: BoardEndReason,
    pub plies_played: usize,
    pub white_shots: usize,
    pub black_shots: usize,
    pub white_pocketed: usize,
    pub black_pocketed: usize,
    pub white_fouls: usize,
    pub black_fouls: usize,
}

/// Aggregated match analytics computed strictly from a verified `MatchReplayV1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchAnalyticsSummary {
    pub total_plies: usize,
    pub white_shot_accuracy: f64,
    pub black_shot_accuracy: f64,
    pub white_dues: usize,
    pub black_dues: usize,
    pub queen_cover_events: usize,
    pub queen_return_events: usize,
    pub board_scorecards: Vec<BoardScorecard>,
}

pub fn summarize_replay_analytics(replay: &MatchReplayV1) -> MatchAnalyticsSummary {
    let mut white_shots = 0_usize;
    let mut white_hits = 0_usize;
    let mut black_shots = 0_usize;
    let mut black_hits = 0_usize;
    let mut white_dues = 0_usize;
    let mut black_dues = 0_usize;
    let mut queen_covers = 0_usize;
    let mut queen_returns = 0_usize;
    let mut cards = Vec::new();

    let mut cur_plies = 0_usize;
    let mut bw_s = 0_usize;
    let mut bb_s = 0_usize;
    let mut bw_p = 0_usize;
    let mut bb_p = 0_usize;
    let mut bw_f = 0_usize;
    let mut bb_f = 0_usize;

    for turn in &replay.turns {
        cur_plies += 1;
        let team = turn.intent.seat.team();
        let pocketed_own = turn
            .outcome
            .pocketed_pieces
            .iter()
            .filter(|p| p.color == team.piece_color() || p.color == PieceColor::Queen)
            .count();
        let fouled = turn.outcome.striker_pocketed.is_some();

        match team {
            Team::White => {
                white_shots += 1;
                bw_s += 1;
                if pocketed_own > 0 && !fouled {
                    white_hits += 1;
                }
                bw_p += pocketed_own;
                if fouled {
                    white_dues += 1;
                    bw_f += 1;
                }
            }
            Team::Black => {
                black_shots += 1;
                bb_s += 1;
                if pocketed_own > 0 && !fouled {
                    black_hits += 1;
                }
                bb_p += pocketed_own;
                if fouled {
                    black_dues += 1;
                    bb_f += 1;
                }
            }
        }

        for ev in &turn.audit_events {
            match ev {
                RuleAuditEvent::QueenCovered { .. } => queen_covers += 1,
                RuleAuditEvent::QueenReturned { .. } => queen_returns += 1,
                RuleAuditEvent::BoardScored {
                    board_number,
                    winner,
                    points,
                    reason,
                } => {
                    cards.push(BoardScorecard {
                        board_number: *board_number,
                        winner: *winner,
                        points_awarded: *points,
                        reason: *reason,
                        plies_played: cur_plies,
                        white_shots: bw_s,
                        black_shots: bb_s,
                        white_pocketed: bw_p,
                        black_pocketed: bb_p,
                        white_fouls: bw_f,
                        black_fouls: bb_f,
                    });
                    cur_plies = 0;
                    bw_s = 0;
                    bb_s = 0;
                    bw_p = 0;
                    bb_p = 0;
                    bw_f = 0;
                    bb_f = 0;
                }
                _ => {}
            }
        }
    }

    let _ = Seat::South;
    MatchAnalyticsSummary {
        total_plies: replay.turns.len(),
        white_shot_accuracy: if white_shots > 0 {
            (white_hits as f64) / (white_shots as f64)
        } else {
            0.0
        },
        black_shot_accuracy: if black_shots > 0 {
            (black_hits as f64) / (black_shots as f64)
        } else {
            0.0
        },
        white_dues,
        black_dues,
        queen_cover_events: queen_covers,
        queen_return_events: queen_returns,
        board_scorecards: cards,
    }
}
