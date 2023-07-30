use serde::{Deserialize, Serialize};
use ss_math::Fixed;

use crate::board::{BoardState, PieceColor};
use crate::spec::{RulesProfile, RulesProfileKind, RULES_SCHEMA_VERSION};

/// Labeled non-official casual and coaching handicap configurations.
/// Always carries `is_competition_official = false` so rated/ICF games remain cleanly isolated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandicapProfileConfig {
    pub id: String,
    pub display_title: String,
    pub white_headstart_removed_coins: usize,
    pub black_headstart_removed_coins: usize,
    pub speed_cap_cm_s: f64,
    pub allow_queen_before_own: bool,
    pub shot_clock_secs: u32,
}

impl HandicapProfileConfig {
    pub fn quick_blitz_five_coins() -> Self {
        Self {
            id: "casual-blitz-5".to_string(),
            display_title: "Casual 5-Coin Blitz (Non-ICF)".to_string(),
            white_headstart_removed_coins: 4,
            black_headstart_removed_coins: 4,
            speed_cap_cm_s: 430.0,
            allow_queen_before_own: true,
            shot_clock_secs: 12,
        }
    }

    pub fn student_coaching_handicap(black_handicap_coins: usize) -> Self {
        Self {
            id: format!("coaching-handicap-{black_handicap_coins}"),
            display_title: format!("Coaching Drill (-{black_handicap_coins} Novice Pieces, Non-ICF)"),
            white_headstart_removed_coins: black_handicap_coins.min(5),
            black_headstart_removed_coins: 0,
            speed_cap_cm_s: 380.0,
            allow_queen_before_own: false,
            shot_clock_secs: 30,
        }
    }

    /// Converts into an explicitly labeled non-official `RulesProfile`.
    pub fn to_rules_profile(&self) -> RulesProfile {
        RulesProfile {
            schema_version: RULES_SCHEMA_VERSION,
            kind: RulesProfileKind::CasualFast,
            label: self.display_title.clone(),
            is_competition_official: false,
            queen_requires_prior_own_coin: !self.allow_queen_before_own,
            queen_bonus_points: 3,
            queen_score_cap: 22,
            target_match_points: 15,
            max_boards_per_match: 4,
            break_attempts_limit: 2,
            forgive_partial_base_circle_overlap: true,
            forfeit_board_if_last_coin_with_uncovered_queen: false,
            doubles_enabled: false,
            max_striker_speed_cm_s: Fixed::from_f64(self.speed_cap_cm_s.clamp(220.0, 520.0)),
            min_striker_speed_cm_s: Fixed::from_f64(18.0),
            shot_clock_secs: self.shot_clock_secs,
        }
    }

    /// Applies starting coin removals deterministically from outer ring inward.
    pub fn apply_to_board(&self, board: &mut BoardState) {
        let mut w_rem = self.white_headstart_removed_coins;
        for p in &mut board.pieces {
            if w_rem == 0 {
                break;
            }
            if p.on_board && p.color == PieceColor::White {
                p.on_board = false;
                w_rem -= 1;
            }
        }
        let mut b_rem = self.black_headstart_removed_coins;
        for p in &mut board.pieces {
            if b_rem == 0 {
                break;
            }
            if p.on_board && p.color == PieceColor::Black {
                p.on_board = false;
                b_rem -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{standard_icf_rack, Seat};
    use crate::spec::BoardSpec;

    #[test]
    fn casual_handicap_profiles_never_claim_icf_official_status() {
        let spec = BoardSpec::icf_standard();
        let cfg = HandicapProfileConfig::quick_blitz_five_coins();
        let prof = cfg.to_rules_profile();
        assert!(!prof.is_competition_official);
        let mut rack = standard_icf_rack(&spec, Seat::South);
        cfg.apply_to_board(&mut rack);
        assert_eq!(rack.count_on_board(PieceColor::White), 5);
        assert_eq!(rack.count_on_board(PieceColor::Black), 5);
    }
}
