use serde::{Deserialize, Serialize};

/// Swiss / Round-Robin competition bracket scheduler and tiebreak ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BracketPlayer {
    pub id: String,
    pub display_name: String,
    pub rating: i32,
    pub match_points: u32,
    pub board_points_diff: i32,
    pub queen_conversions: u32,
    pub opponents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedFixture {
    pub round: u32,
    pub table: u32,
    pub white_id: String,
    pub black_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentBracket {
    pub title: String,
    pub total_rounds: u32,
    pub current_round: u32,
    pub players: Vec<BracketPlayer>,
    pub fixtures: Vec<PairedFixture>,
}

impl TournamentBracket {
    pub fn new(title: &str, total_rounds: u32, entrants: Vec<(String, String, i32)>) -> Self {
        let players = entrants
            .into_iter()
            .map(|(id, display_name, rating)| BracketPlayer {
                id,
                display_name,
                rating,
                match_points: 0,
                board_points_diff: 0,
                queen_conversions: 0,
                opponents: Vec::new(),
            })
            .collect();
        Self {
            title: title.to_string(),
            total_rounds,
            current_round: 0,
            players,
            fixtures: Vec::new(),
        }
    }

    /// Generates Swiss pairings sorted by match points, then board differential, then rating,
    /// avoiding repeat matchups whenever possible.
    pub fn pair_next_round(&mut self) -> Vec<PairedFixture> {
        self.current_round += 1;
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        order.sort_by(|&a, &b| {
            let pa = &self.players[a];
            let pb = &self.players[b];
            pb.match_points
                .cmp(&pa.match_points)
                .then_with(|| pb.board_points_diff.cmp(&pa.board_points_diff))
                .then_with(|| pb.rating.cmp(&pa.rating))
        });

        let mut used = vec![false; self.players.len()];
        let mut round_fixtures = Vec::new();
        let mut table = 1_u32;

        for idx_pos in 0..order.len() {
            let i = order[idx_pos];
            if used[i] {
                continue;
            }
            let mut chosen_j: Option<usize> = None;
            for &cand in &order[(idx_pos + 1)..] {
                if used[cand] {
                    continue;
                }
                if !self.players[i].opponents.contains(&self.players[cand].id) {
                    chosen_j = Some(cand);
                    break;
                }
            }
            if chosen_j.is_none() {
                for &cand in &order[(idx_pos + 1)..] {
                    if !used[cand] {
                        chosen_j = Some(cand);
                        break;
                    }
                }
            }
            if let Some(j) = chosen_j {
                used[i] = true;
                used[j] = true;
                let (w_idx, b_idx) = if (self.current_round + table) % 2 == 0 {
                    (i, j)
                } else {
                    (j, i)
                };
                let w_id = self.players[w_idx].id.clone();
                let b_id = self.players[b_idx].id.clone();
                self.players[w_idx].opponents.push(b_id.clone());
                self.players[b_idx].opponents.push(w_id.clone());
                let fix = PairedFixture {
                    round: self.current_round,
                    table,
                    white_id: w_id,
                    black_id: b_id,
                };
                table += 1;
                round_fixtures.push(fix);
            }
        }
        self.fixtures.extend(round_fixtures.clone());
        round_fixtures
    }

    pub fn record_result(
        &mut self,
        white_id: &str,
        black_id: &str,
        white_score: u32,
        black_score: u32,
        white_queens: u32,
        black_queens: u32,
    ) {
        let diff = (white_score as i32) - (black_score as i32);
        let (w_pts, b_pts) = if white_score > black_score {
            (2, 0)
        } else if black_score > white_score {
            (0, 2)
        } else {
            (1, 1)
        };
        for p in &mut self.players {
            if p.id == white_id {
                p.match_points += w_pts;
                p.board_points_diff += diff;
                p.queen_conversions += white_queens;
            } else if p.id == black_id {
                p.match_points += b_pts;
                p.board_points_diff -= diff;
                p.queen_conversions += black_queens;
            }
        }
    }

    pub fn ranked_standings(&self) -> Vec<BracketPlayer> {
        let mut copy = self.players.clone();
        copy.sort_by(|a, b| {
            b.match_points
                .cmp(&a.match_points)
                .then_with(|| b.board_points_diff.cmp(&a.board_points_diff))
                .then_with(|| b.queen_conversions.cmp(&a.queen_conversions))
                .then_with(|| b.rating.cmp(&a.rating))
        });
        copy
    }
}
