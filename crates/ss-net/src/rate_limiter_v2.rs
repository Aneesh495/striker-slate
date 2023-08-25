use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateCheckDecision {
    pub allowed: bool,
    pub remaining_quota: usize,
    pub retry_after_ms: u64,
}

/// Sliding-window burst & sustained rate limiter keyed by client IP / session ID
/// protecting authoritative room endpoints against request floods.
#[derive(Debug, Clone)]
pub struct SlidingWindowLimiter {
    window_ms: u64,
    max_requests: usize,
    windows: HashMap<String, VecDeque<u64>>,
}

impl SlidingWindowLimiter {
    pub fn new(window_ms: u64, max_requests: usize) -> Self {
        Self {
            window_ms: window_ms.max(100),
            max_requests: max_requests.max(1),
            windows: HashMap::new(),
        }
    }

    pub fn check_and_record(&mut self, key: &str, now_ms: u64) -> RateCheckDecision {
        let q = self.windows.entry(key.to_string()).or_default();
        let cutoff = now_ms.saturating_sub(self.window_ms);
        while let Some(&front) = q.front() {
            if front <= cutoff {
                q.pop_front();
            } else {
                break;
            }
        }

        if q.len() < self.max_requests {
            q.push_back(now_ms);
            RateCheckDecision {
                allowed: true,
                remaining_quota: self.max_requests - q.len(),
                retry_after_ms: 0,
            }
        } else {
            let earliest = *q.front().unwrap_or(&now_ms);
            let wait = (earliest + self.window_ms).saturating_sub(now_ms);
            RateCheckDecision {
                allowed: false,
                remaining_quota: 0,
                retry_after_ms: wait,
            }
        }
    }

    pub fn purge_idle_keys(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.window_ms);
        self.windows.retain(|_, q| q.back().map_or(false, |&t| t > cutoff));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_window_enforces_quota_and_recovers_after_window() {
        let mut lim = SlidingWindowLimiter::new(1000, 3);
        assert!(lim.check_and_record("ip1", 100).allowed);
        assert!(lim.check_and_record("ip1", 200).allowed);
        assert!(lim.check_and_record("ip1", 300).allowed);
        let denied = lim.check_and_record("ip1", 400);
        assert!(!denied.allowed);
        assert_eq!(denied.retry_after_ms, 700);
        assert!(lim.check_and_record("ip1", 1150).allowed);
    }
}
