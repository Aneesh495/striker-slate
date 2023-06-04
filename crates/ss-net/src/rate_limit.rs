use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Deterministic token-bucket rate limiter protecting room creation and shot endpoints.
#[derive(Debug, Clone)]
pub struct TokenBucketLimiter {
    capacity: f64,
    refill_per_sec: f64,
    buckets: HashMap<String, (f64, Instant)>,
}

impl TokenBucketLimiter {
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity: capacity.max(1.0),
            refill_per_sec: refill_per_sec.max(0.1),
            buckets: HashMap::new(),
        }
    }

    pub fn allow(&mut self, key: &str, now: Instant) -> bool {
        let entry = self
            .buckets
            .entry(key.to_string())
            .or_insert((self.capacity, now));
        let elapsed = now.saturating_duration_since(entry.1).as_secs_f64();
        entry.0 = (entry.0 + elapsed * self.refill_per_sec).min(self.capacity);
        entry.1 = now;
        if entry.0 >= 1.0 {
            entry.0 -= 1.0;
            true
        } else {
            false
        }
    }

    pub fn prune_idle(&mut self, max_idle: Duration, now: Instant) {
        self.buckets
            .retain(|_, (_, last)| now.saturating_duration_since(*last) <= max_idle);
    }
}
