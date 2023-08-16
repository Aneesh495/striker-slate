use serde::{Deserialize, Serialize};

use crate::board::{Seat, Team};
use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoublesPartnershipStats {
    pub team: Team,
    pub seat_a: Seat,
    pub seat_b: Seat,
    pub shots_by_a: usize,
    pub shots_by_b: usize,
    pub pockets_by_a: usize,
    pub pockets_by_b: usize,
    pub rotation_violations: usize,
}

/// Audits an ICF Doubles replay verifying strict partner seating (`South`/`North` = White,
/// `East`/`West` = Black), right-hand non-pocketing rotation order, and partner contributions.
pub fn audit_doubles_partnership_replay(replay: &MatchReplayV1) -> [DoublesPartnershipStats; 2] {
    let mut white = DoublesPartnershipStats {
        team: Team::White,
        seat_a: Seat::South,
        seat_b: Seat::North,
        shots_by_a: 0,
        shots_by_b: 0,
        pockets_by_a: 0,
        pockets_by_b: 0,
        rotation_violations: 0,
    };
    let mut black = DoublesPartnershipStats {
        team: Team::Black,
        seat_a: Seat::East,
        seat_b: Seat::West,
        shots_by_a: 0,
        shots_by_b: 0,
        pockets_by_a: 0,
        pockets_by_b: 0,
        rotation_violations: 0,
    };

    for (idx, turn) in replay.turns.iter().enumerate() {
        let seat = turn.intent.seat;
        let own_pots = turn
            .outcome
            .pocketed_pieces
            .iter()
            .filter(|p| p.color == seat.team().piece_color())
            .count();

        match seat {
            Seat::South => {
                white.shots_by_a += 1;
                white.pockets_by_a += own_pots;
            }
            Seat::North => {
                white.shots_by_b += 1;
                white.pockets_by_b += own_pots;
            }
            Seat::East => {
                black.shots_by_a += 1;
                black.pockets_by_a += own_pots;
            }
            Seat::West => {
                black.shots_by_b += 1;
                black.pockets_by_b += own_pots;
            }
        }

        // Verify transitions between distinct seats follow right-hand clockwise order
        if idx + 1 < replay.turns.len() {
            let next_seat = replay.turns[idx + 1].intent.seat;
            if next_seat != seat && replay.profile.doubles_enabled && next_seat != seat.next_doubles() {
                match seat.team() {
                    Team::White => white.rotation_violations += 1,
                    Team::Black => black.rotation_violations += 1,
                }
            }
        }
    }

    [white, black]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardState;
    use crate::spec::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn doubles_audit_counts_opposite_partner_seating() {
        let spec = BoardSpec::icf_standard();
        let replay = MatchReplayV1::from_turns(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(true),
            BoardState::empty_off_board(),
            vec![],
        );
        let stats = audit_doubles_partnership_replay(&replay);
        assert_eq!(stats[0].seat_a, Seat::South);
        assert_eq!(stats[0].seat_b, Seat::North);
        assert_eq!(stats[1].seat_a, Seat::East);
        assert_eq!(stats[1].seat_b, Seat::West);
    }
}
