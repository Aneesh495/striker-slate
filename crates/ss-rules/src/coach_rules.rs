use serde::{Deserialize, Serialize};

use crate::board::PieceColor;
use crate::fsm::{MatchState, QueenState, RuleAuditEvent, TurnResolution};

/// Rule-level tactical advisory emitted after evaluating a shot transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoachWarningKind {
    UncoveredQueenLastCoinTrap,
    MissedQueenCoverWindow,
    AccumulatedPendingDue,
    BreakAttemptExhausted,
    ScoreAboveQueenCap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoachAdvisory {
    pub kind: CoachWarningKind,
    pub severity: String,
    pub message: String,
}

/// Inspects pre/post `MatchState` and `TurnResolution` to surface ICF rule-level warnings
/// and strategic advisories for the training UI and CLI coach.
pub fn analyze_rule_advisories(
    before: &MatchState,
    after: &MatchState,
    res: &TurnResolution,
) -> Vec<CoachAdvisory> {
    let mut notes = Vec::new();
    let actor = before.active_team();
    let own_left = after.board.count_on_board(actor.piece_color());

    if own_left == 1
        && matches!(after.queen, QueenState::OnBoard | QueenState::ReturnedToCenter)
        && after.profile.forfeit_board_if_last_coin_with_uncovered_queen
    {
        notes.push(CoachAdvisory {
            kind: CoachWarningKind::UncoveredQueenLastCoinTrap,
            severity: "warning".to_string(),
            message: "Only 1 own coin remains while the Queen is still uncovered; pocket and cover the Queen before clearing your final coin or risk forfeiting the board.".to_string(),
        });
    }

    for ev in &res.audit_events {
        match ev {
            RuleAuditEvent::QueenReturned { .. } => {
                notes.push(CoachAdvisory {
                    kind: CoachWarningKind::MissedQueenCoverWindow,
                    severity: "alert".to_string(),
                    message: "Queen returned to center because cover failed or striker fouled.".to_string(),
                });
            }
            RuleAuditEvent::StrikerFaultDue { .. } => {
                if after.dues.pending_dues[actor.index()] > 0 {
                    notes.push(CoachAdvisory {
                        kind: CoachWarningKind::AccumulatedPendingDue,
                        severity: "alert".to_string(),
                        message: "Striker due recorded and queued until an own piece is available to return to center.".to_string(),
                    });
                }
            }
            _ => {}
        }
    }

    if after.scores[actor.index()] >= after.profile.queen_score_cap
        && matches!(after.queen, QueenState::OnBoard)
        && after.profile.is_competition_official
    {
        notes.push(CoachAdvisory {
            kind: CoachWarningKind::ScoreAboveQueenCap,
            severity: "info".to_string(),
            message: format!(
                "Team score ({}) reached the {} pt ICF Queen cap; Queen carries 0 bonus points for this team.",
                after.scores[actor.index()],
                after.profile.queen_score_cap
            ),
        });
    }

    let _ = PieceColor::Queen;
    notes
}
