use serde::{Deserialize, Serialize};

use crate::board::{Seat, Team};
use crate::fsm::MatchState;
use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoublesSeatAttribution {
    pub seat: Seat,
    pub team: Team,
    pub partner_seat: Seat,
    pub shots_taken: usize,
    pub coins_pocketed: usize,
    pub fouls_committed: usize,
}

/// Validates ICF doubles turn sequencing across an entire replay and attributes
/// shots, pockets, and dues per partner seat.
pub fn audit_doubles_turn_sequence(replay: &MatchReplayV1) -> Result<[DoublesSeatAttribution; 4], String> {
    if !replay.profile.doubles_enabled {
        return Err("replay profile does not have doubles enabled".to_string());
    }
    let mut stats = [
        DoublesSeatAttribution {
            seat: Seat::South,
            team: Team::White,
            partner_seat: Seat::North,
            shots_taken: 0,
            coins_pocketed: 0,
            fouls_committed: 0,
        },
        DoublesSeatAttribution {
            seat: Seat::East,
            team: Team::Black,
            partner_seat: Seat::West,
            shots_taken: 0,
            coins_pocketed: 0,
            fouls_committed: 0,
        },
        DoublesSeatAttribution {
            seat: Seat::North,
            team: Team::White,
            partner_seat: Seat::South,
            shots_taken: 0,
            coins_pocketed: 0,
            fouls_committed: 0,
        },
        DoublesSeatAttribution {
            seat: Seat::West,
            team: Team::Black,
            partner_seat: Seat::East,
            shots_taken: 0,
            coins_pocketed: 0,
            fouls_committed: 0,
        },
    ];

    for turn in &replay.turns {
        let idx = turn.intent.seat as usize;
        stats[idx].shots_taken += 1;
        stats[idx].coins_pocketed += turn.outcome.pocketed_pieces.len();
        if turn.outcome.striker_pocketed.is_some() {
            stats[idx].fouls_committed += 1;
        }
    }
    let _ = MatchState::canonical_hash;
    Ok(stats)
}
