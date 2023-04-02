use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;
use ss_rules::MatchState;
use ss_search::ShotCandidate;

#[derive(Debug, Clone)]
pub struct SelfPlayExperience {
    pub state: MatchState,
    pub candidates: Vec<ShotCandidate>,
    pub target_probs: Vec<f32>,
    pub td_target_value: f32,
    pub priority: f32,
}

/// Bounded circular prioritized experience replay buffer for curriculum and self-play.
#[derive(Debug, Clone)]
pub struct PrioritizedReplayBuffer {
    capacity: usize,
    cursor: usize,
    items: Vec<SelfPlayExperience>,
    alpha: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BufferStats {
    pub len: usize,
    pub capacity: usize,
    pub mean_priority: f32,
    pub max_priority: f32,
}

impl PrioritizedReplayBuffer {
    pub fn new(capacity: usize, alpha: f32) -> Self {
        Self {
            capacity: capacity.max(16),
            cursor: 0,
            items: Vec::with_capacity(capacity.min(1024)),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }

    pub fn push(&mut self, mut exp: SelfPlayExperience) {
        exp.priority = exp.priority.abs().max(1e-3);
        if self.items.len() < self.capacity {
            self.items.push(exp);
        } else {
            self.items[self.cursor] = exp;
            self.cursor = (self.cursor + 1) % self.capacity;
        }
    }

    pub fn sample_batch(&self, batch_size: usize, rng: &mut ChaCha8Rng) -> Vec<(usize, f32, &SelfPlayExperience)> {
        if self.items.is_empty() {
            return Vec::new();
        }
        let weights: Vec<f64> = self
            .items
            .iter()
            .map(|e| (e.priority as f64).powf(self.alpha as f64))
            .collect();
        let total: f64 = weights.iter().sum::<f64>().max(1e-12);
        let n = self.items.len() as f64;
        let mut out = Vec::with_capacity(batch_size);

        for _ in 0..batch_size {
            let mut r = rng.next_f64() * total;
            let mut picked = self.items.len() - 1;
            for (i, &w) in weights.iter().enumerate() {
                r -= w;
                if r <= 0.0 {
                    picked = i;
                    break;
                }
            }
            let prob = (weights[picked] / total).max(1e-9);
            let is_weight = (1.0 / (n * prob)).sqrt().min(3.0) as f32;
            out.push((picked, is_weight, &self.items[picked]));
        }
        out
    }

    pub fn stats(&self) -> BufferStats {
        if self.items.is_empty() {
            return BufferStats {
                len: 0,
                capacity: self.capacity,
                mean_priority: 0.0,
                max_priority: 0.0,
            };
        }
        let mut sum = 0.0_f32;
        let mut max_p = 0.0_f32;
        for it in &self.items {
            sum += it.priority;
            max_p = max_p.max(it.priority);
        }
        BufferStats {
            len: self.items.len(),
            capacity: self.capacity,
            mean_priority: sum / (self.items.len() as f32),
            max_priority: max_p,
        }
    }
}
