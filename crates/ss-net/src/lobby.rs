use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Player Elo rating record for ranked local/online Carrom sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerRating {
    pub player_id: String,
    pub elo: f64,
    pub games_played: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

/// Ranked Elo leaderboard supporting multi-player K-factor updates.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingLedger {
    pub players: HashMap<String, PlayerRating>,
}

impl RatingLedger {
    pub fn ensure_player(&mut self, player_id: &str) -> &mut PlayerRating {
        self.players
            .entry(player_id.to_string())
            .or_insert_with(|| PlayerRating {
                player_id: player_id.to_string(),
                elo: 1500.0,
                games_played: 0,
                wins: 0,
                losses: 0,
                draws: 0,
            })
    }

    pub fn record_match(&mut self, white_id: &str, black_id: &str, white_score: f64) {
        let ew = self.ensure_player(white_id).elo;
        let eb = self.ensure_player(black_id).elo;
        let expected_w = 1.0 / (1.0 + 10.0_f64.powf((eb - ew) / 400.0));
        let expected_b = 1.0 - expected_w;

        let kw = if self.ensure_player(white_id).games_played < 20 { 32.0 } else { 18.0 };
        let kb = if self.ensure_player(black_id).games_played < 20 { 32.0 } else { 18.0 };

        let pw = self.ensure_player(white_id);
        pw.elo += kw * (white_score - expected_w);
        pw.games_played += 1;
        if white_score > 0.75 {
            pw.wins += 1;
        } else if white_score < 0.25 {
            pw.losses += 1;
        } else {
            pw.draws += 1;
        }

        let black_score = 1.0 - white_score;
        let pb = self.ensure_player(black_id);
        pb.elo += kb * (black_score - expected_b);
        pb.games_played += 1;
        if black_score > 0.75 {
            pb.wins += 1;
        } else if black_score < 0.25 {
            pb.losses += 1;
        } else {
            pb.draws += 1;
        }
    }

    pub fn top_leaderboard(&self, limit: usize) -> Vec<PlayerRating> {
        let mut list: Vec<PlayerRating> = self.players.values().cloned().collect();
        list.sort_by(|a, b| b.elo.total_cmp(&a.elo));
        list.truncate(limit);
        list
    }
}
