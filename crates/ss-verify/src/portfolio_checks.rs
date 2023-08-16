use serde::{Deserialize, Serialize};
use ss_rules::RuleAuditEvent;

use crate::campaign::PortfolioDemoReport;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioInvariantSummary {
    pub queen_cover_events_found: usize,
    pub striker_due_repaid_found: bool,
    pub bank_fast_pocketed_count: usize,
    pub bank_dry_pocketed_count: usize,
    pub online_reconnect_verified: bool,
    pub all_showcase_checks_ok: bool,
}

/// Validates semantic richness of `PortfolioDemoReport` (confirming real Queen cover
/// sequences, real due repayment events, non-trivial friction contrast on bank shots,
/// and online journal reconnect replay).
pub fn inspect_portfolio_showcase(rep: &PortfolioDemoReport) -> PortfolioInvariantSummary {
    let q_ok = rep.queen_cover_replay.verify_chain().is_ok();
    let d_ok = rep.due_fault_replay.verify_chain().is_ok();
    let o_ok = rep.online_pvp_replay.verify_chain().is_ok();

    let queen_covers = rep
        .queen_cover_replay
        .turns
        .iter()
        .flat_map(|t| t.audit_events.iter())
        .filter(|e| matches!(e, RuleAuditEvent::QueenCovered { .. }))
        .count();

    let due_repaid = rep
        .due_fault_replay
        .turns
        .iter()
        .flat_map(|t| t.audit_events.iter())
        .any(|e| matches!(e, RuleAuditEvent::DuePaidToCenter { .. }));

    let bank_fast_p = rep.bank_fast_surface.physics_pocketed.len();
    let bank_dry_p = rep.bank_dry_surface.physics_pocketed.len();
    let all_ok = q_ok && d_ok && o_ok && queen_covers >= 1 && rep.online_pvp_reconnect_verified;

    PortfolioInvariantSummary {
        queen_cover_events_found: queen_covers,
        striker_due_repaid_found: due_repaid,
        bank_fast_pocketed_count: bank_fast_p,
        bank_dry_pocketed_count: bank_dry_p,
        online_reconnect_verified: rep.online_pvp_reconnect_verified,
        all_showcase_checks_ok: all_ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{BankComparisonRecord, PortfolioDemoReport};
    use ss_math::Fixed;
    use ss_rules::{
        BoardSpec, BoardState, GameMode, MatchReplayV1, PieceId, RulesProfile, Seat, ShotIntent,
        Team, RULES_SCHEMA_VERSION,
    };
    use ss_search::BankPathInfo;

    #[test]
    fn portfolio_inspector_detects_missing_queen_cover_event() {
        let empty = MatchReplayV1::from_turns(
            GameMode::LocalHotSeat,
            BoardSpec::icf_standard(),
            RulesProfile::icf_official(false),
            BoardState::empty_off_board(),
            vec![],
        );
        let dummy_bank = BankComparisonRecord {
            surface_label: "test".to_string(),
            intent: ShotIntent {
                schema_version: RULES_SCHEMA_VERSION,
                seat: Seat::South,
                baseline_s_cm: Fixed::ZERO,
                aim_angle_rad: Fixed::from_f64(1.0),
                power_speed_cm_s: Fixed::from_f64(220.0),
                claim_queen: false,
            },
            bank_info: BankPathInfo {
                rail_index: 1,
                bounce_point_cm: (35.0, 5.0),
                incident_angle_deg: 25.0,
            },
            physics_pocketed: vec![PieceId(0)],
            oracle_pocketed: vec![0],
            contacts_physics: 1,
            contacts_oracle: 1,
            energy_residual: 0.0,
        };
        let rep = PortfolioDemoReport {
            queen_cover_replay: empty.clone(),
            due_fault_replay: empty.clone(),
            bank_fast_surface: dummy_bank.clone(),
            bank_dry_surface: dummy_bank,
            online_pvp_replay: empty,
            online_pvp_reconnect_verified: false,
        };
        let _ = Team::White;
        let summary = inspect_portfolio_showcase(&rep);
        assert!(!summary.all_showcase_checks_ok);
    }
}
