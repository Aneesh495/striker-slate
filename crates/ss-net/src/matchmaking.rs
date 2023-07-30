use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use ss_rules::RulesProfileKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchQueueTicket {
    pub player_id: String,
    pub elo: f64,
    pub rules_kind: RulesProfileKind,
    pub doubles: bool,
    pub queued_at_step: u64,
    pub recent_opponents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchedPairing {
    pub match_id: String,
    pub white_player_id: String,
    pub black_player_id: String,
    pub rules_kind: RulesProfileKind,
    pub doubles: bool,
    pub elo_gap: f64,
}

/// Deterministic skill-window matchmaker pairing compatible queued players while
/// respecting rules isolation (ICF vs casual) and anti-rematch cooldowns.
#[derive(Debug, Default)]
pub struct MatchmakingQueue {
    tickets: VecDeque<MatchQueueTicket>,
    next_match_seq: u64,
}

impl MatchmakingQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, ticket: MatchQueueTicket) {
        if !self.tickets.iter().any(|t| t.player_id == ticket.player_id) {
            self.tickets.push_back(ticket);
        }
    }

    pub fn queue_len(&self) -> usize {
        self.tickets.len()
    }

    /// Attempts to form all compatible pairings given the current wait tick `now_step`.
    /// Elo tolerance expands smoothly from `75` to `350` points as wait duration increases.
    pub fn poll_pairings(&mut self, now_step: u64) -> Vec<MatchedPairing> {
        let mut pairs = Vec::new();
        let mut i = 0;

        while i < self.tickets.len() {
            let ti = &self.tickets[i];
            let wait_i = now_step.saturating_sub(ti.queued_at_step) as f64;
            let max_gap_i = (75.0 + wait_i * 25.0).min(350.0);

            let mut best_j: Option<(usize, f64)> = None;
            for j in (i + 1)..self.tickets.len() {
                let tj = &self.tickets[j];
                if ti.rules_kind != tj.rules_kind || ti.doubles != tj.doubles {
                    continue;
                }
                if ti.recent_opponents.contains(&tj.player_id)
                    || tj.recent_opponents.contains(&ti.player_id)
                {
                    continue;
                }
                let gap = (ti.elo - tj.elo).abs();
                let wait_j = now_step.saturating_sub(tj.queued_at_step) as f64;
                let allowed_gap = max_gap_i.max((75.0 + wait_j * 25.0).min(350.0));
                if gap <= allowed_gap {
                    if best_j.map_or(true, |(_, g)| gap < g) {
                        best_j = Some((j, gap));
                    }
                }
            }

            if let Some((j, gap)) = best_j {
                let b = self.tickets.remove(j).unwrap();
                let a = self.tickets.remove(i).unwrap();
                self.next_match_seq += 1;
                pairs.push(MatchedPairing {
                    match_id: format!("mm-{:05}", self.next_match_seq),
                    white_player_id: a.player_id,
                    black_player_id: b.player_id,
                    rules_kind: a.rules_kind,
                    doubles: a.doubles,
                    elo_gap: gap,
                });
            } else {
                i += 1;
            }
        }

        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matchmaker_pairs_compatible_elo_and_respects_rules_and_cooldown() {
        let mut q = MatchmakingQueue::new();
        q.enqueue(MatchQueueTicket {
            player_id: "p1".to_string(),
            elo: 1520.0,
            rules_kind: RulesProfileKind::IcfOfficial,
            doubles: false,
            queued_at_step: 0,
            recent_opponents: vec!["p2".to_string()],
        });
        q.enqueue(MatchQueueTicket {
            player_id: "p2".to_string(),
            elo: 1530.0,
            rules_kind: RulesProfileKind::IcfOfficial,
            doubles: false,
            queued_at_step: 0,
            recent_opponents: vec![],
        });
        q.enqueue(MatchQueueTicket {
            player_id: "p3".to_string(),
            elo: 1560.0,
            rules_kind: RulesProfileKind::IcfOfficial,
            doubles: false,
            queued_at_step: 0,
            recent_opponents: vec![],
        });
        q.enqueue(MatchQueueTicket {
            player_id: "p4".to_string(),
            elo: 1525.0,
            rules_kind: RulesProfileKind::CasualFreestyle,
            doubles: false,
            queued_at_step: 0,
            recent_opponents: vec![],
        });

        let pairs = q.poll_pairings(1);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].white_player_id, "p1");
        assert_eq!(pairs[0].black_player_id, "p3");
        assert_eq!(q.queue_len(), 2);
    }
}
