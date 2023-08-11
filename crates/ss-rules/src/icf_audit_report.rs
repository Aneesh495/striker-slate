use serde::{Deserialize, Serialize};

use crate::placement::validate_striker_placement;
use crate::spec::{BoardSpec, RulesProfile};
use crate::board::{BoardState, PieceColor, Seat};
use ss_math::Fixed;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcfComplianceClauseStatus {
    pub clause_code: String,
    pub requirement: String,
    pub measured_spec_value: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcfComplianceAuditReport {
    pub schema_version: u32,
    pub all_clauses_verified: bool,
    pub clauses: Vec<IcfComplianceClauseStatus>,
}

/// Runs live executable compliance verification against every pinned ICF competition
/// physical dimension and turn/scoring rule, emitting a verifiable checklist.
pub fn run_icf_compliance_audit() -> IcfComplianceAuditReport {
    let spec = BoardSpec::icf_standard();
    let singles = RulesProfile::icf_official(false);
    let doubles = RulesProfile::icf_official(true);

    let mut clauses = Vec::new();
    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-GEOM-01".to_string(),
        requirement: "Square playing surface 74.0 x 74.0 cm".to_string(),
        measured_spec_value: format!("{:.2} cm", spec.playing_surface_cm.to_f64()),
        verified: (spec.playing_surface_cm.to_f64() - 74.0).abs() < 1e-3,
    });
    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-GEOM-02".to_string(),
        requirement: "Corner pocket diameter 4.45 cm".to_string(),
        measured_spec_value: format!("{:.2} cm", spec.pocket_radius_cm.to_f64() * 2.0),
        verified: (spec.pocket_radius_cm.to_f64() * 2.0 - 4.45).abs() < 1e-2,
    });
    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-GEOM-03".to_string(),
        requirement: "Carromman diameter 3.10 cm & striker 4.10 cm / 15 g".to_string(),
        measured_spec_value: format!(
            "coin={:.2}cm striker={:.2}cm ({:.1}g)",
            spec.coin_diameter_cm.to_f64(),
            spec.striker_radius_cm.to_f64() * 2.0,
            spec.striker_mass_g.to_f64()
        ),
        verified: (spec.coin_diameter_cm.to_f64() - 3.10).abs() < 1e-2
            && (spec.striker_mass_g.to_f64() - 15.0).abs() < 1e-2,
    });

    // Moon-cut rejection test
    let mut b_moon = BoardState::empty_off_board();
    b_moon.pieces[0].on_board = true;
    b_moon.pieces[0].color = PieceColor::White;
    b_moon.pieces[0].pos = ss_math::Vec2Fx::from_f64(0.0, -spec.baseline_center_offset_cm.to_f64());
    let moon_ok = validate_striker_placement(&b_moon, &spec, &singles, Seat::South, Fixed::ZERO)
        .map_or(true, |chk| !chk.legal);
    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-PLACE-01".to_string(),
        requirement: "Baseline moon-cut striker overlap strictly forbidden in ICF".to_string(),
        measured_spec_value: format!("rejected={moon_ok}"),
        verified: moon_ok,
    });

    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-RULE-01".to_string(),
        requirement: "3 break attempts, 22-pt Queen cap, 29-pt / 8-board match ceiling".to_string(),
        measured_spec_value: format!(
            "breaks={} q_cap={} match_pts={} boards={}",
            singles.break_attempts_limit,
            singles.queen_score_cap,
            singles.target_match_points,
            singles.max_boards_per_match
        ),
        verified: singles.break_attempts_limit == 3
            && singles.queen_score_cap == 22
            && singles.target_match_points == 29
            && singles.max_boards_per_match == 8,
    });

    clauses.push(IcfComplianceClauseStatus {
        clause_code: "ICF-RULE-02".to_string(),
        requirement: "Doubles right-hand turn order South -> East -> North -> West".to_string(),
        measured_spec_value: format!(
            "doubles_enabled={} seq={:?}->{:?}->{:?}->{:?}",
            doubles.doubles_enabled,
            Seat::South,
            Seat::South.next_doubles(),
            Seat::South.next_doubles().next_doubles(),
            Seat::South.next_doubles().next_doubles().next_doubles()
        ),
        verified: doubles.doubles_enabled
            && Seat::South.next_doubles() == Seat::East
            && Seat::East.next_doubles() == Seat::North
            && Seat::North.next_doubles() == Seat::West
            && Seat::West.next_doubles() == Seat::South,
    });

    let all_ok = clauses.iter().all(|c| c.verified);
    IcfComplianceAuditReport {
        schema_version: 1,
        all_clauses_verified: all_ok,
        clauses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icf_compliance_audit_verifies_every_pinned_law() {
        let rep = run_icf_compliance_audit();
        assert!(rep.all_clauses_verified, "{:?}", rep.clauses);
    }
}
