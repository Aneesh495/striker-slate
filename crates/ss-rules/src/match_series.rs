use serde::{Deserialize, Serialize};

use crate::board::{Seat, Team};
use crate::fsm::{BoardEndReason, MatchPhase, MatchState};
use crate::match_history::BoardScorecard;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesBoardResult {
    pub board_number: u32,
    pub break_seat: Seat,
    pub winner: Team,
    pub points_awarded: u32,
    pub reason: BoardEndReason,
    pub plies_played: usize,
    pub cumulative_scores: [u32; 2],
}

/// Manages multi-board championship series progression (ICF 29-pt / 8-board cap
/// or custom Best-of-N boards) with alternating break rights and scorecard archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchSeriesDirector {
    pub series_id: String,
    pub target_points: u32,
    pub max_boards: u32,
    pub completed_boards: Vec<SeriesBoardResult>,
    pub cumulative_scores: [u32; 2],
    pub queen_conversions_by_team: [u32; 2],
    pub break_sequence: Vec<Seat>,
}

impl MatchSeriesDirector {
    pub fn icf_championship(series_id: &str) -> Self {
        Self {
            series_id: series_id.to_string(),
            target_points: 29,
            max_boards: 8,
            completed_boards: Vec::new(),
            cumulative_scores: [0, 0],
            queen_conversions_by_team: [0, 0],
            break_sequence: vec![Seat::South],
        }
    }

    pub fn record_finished_board(
        &mut self,
        state: &MatchState,
        plies_played: usize,
        card: Option<&BoardScorecard>,
    ) -> Result<Option<Team>, String> {
        let (winner, points, reason) = match state.phase {
            MatchPhase::BoardComplete {
                winner,
                points_awarded,
                reason,
            } => (winner, points_awarded, reason),
            MatchPhase::MatchComplete { winner, .. } => {
                return Ok(Some(winner));
            }
            _ => {
                return Err("board is not yet complete".to_string());
            }
        };

        self.cumulative_scores[winner.index()] += points;
        if let Some(c) = card {
            if matches!(c.reason, BoardEndReason::ClearedWithQueenCover) {
                self.queen_conversions_by_team[winner.index()] += 1;
            }
        }

        let next_break = if state.profile.doubles_enabled {
            state.break_seat.next_doubles()
        } else {
            state.break_seat.next_singles()
        };
        self.break_sequence.push(next_break);

        self.completed_boards.push(SeriesBoardResult {
            board_number: state.board_number,
            break_seat: state.break_seat,
            winner,
            points_awarded: points,
            reason,
            plies_played,
            cumulative_scores: self.cumulative_scores,
        });

        Ok(self.check_series_winner())
    }

    pub fn check_series_winner(&self) -> Option<Team> {
        if self.cumulative_scores[0] >= self.target_points {
            return Some(Team::White);
        }
        if self.cumulative_scores[1] >= self.target_points {
            return Some(Team::Black);
        }
        if self.completed_boards.len() as u32 >= self.max_boards {
            if self.cumulative_scores[0] > self.cumulative_scores[1] {
                return Some(Team::White);
            } else if self.cumulative_scores[1] > self.cumulative_scores[0] {
                return Some(Team::Black);
            }
            // Tiebreak on queen conversions
            if self.queen_conversions_by_team[0] >= self.queen_conversions_by_team[1] {
                return Some(Team::White);
            } else {
                return Some(Team::Black);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::PieceColor;
    use crate::fsm::QueenState;
    use crate::spec::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn series_director_tracks_cumulative_points_and_alternates_breaks() {
        let spec = BoardSpec::icf_standard();
        let mut director = MatchSeriesDirector::icf_championship("icf-final");
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(true),
        )
        .unwrap();
        st.phase = MatchPhase::BoardComplete {
            winner: Team::White,
            points_awarded: 8,
            reason: BoardEndReason::ClearedAllCoins,
        };
        st.queen = QueenState::Covered {
            holder_team: Team::White,
        };
        let _ = PieceColor::White;
        let w = director.record_finished_board(&st, 14, None).unwrap();
        assert!(w.is_none());
        assert_eq!(director.cumulative_scores, [8, 0]);
        assert_eq!(director.break_sequence, vec![Seat::South, Seat::East]);
    }
}
