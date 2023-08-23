use std::fmt::Write;

use serde::{Deserialize, Serialize};

/// Fixed-bucket latency histogram & OpenMetrics / Prometheus text exporter for
/// `striker-slate serve` operational monitoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyMetricsRecorder {
    pub requests_total: u64,
    pub errors_total: u64,
    pub shots_simulated_total: u64,
    pub ws_broadcasts_total: u64,
    bucket_bounds_ms: Vec<f64>,
    bucket_counts: Vec<u64>,
    sum_ms: f64,
}

impl Default for LatencyMetricsRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyMetricsRecorder {
    pub fn new() -> Self {
        let bounds = vec![1.0, 2.5, 5.0, 10.0, 25.0, 50.0, 150.0, 500.0];
        let counts = vec![0; bounds.len() + 1];
        Self {
            requests_total: 0,
            errors_total: 0,
            shots_simulated_total: 0,
            ws_broadcasts_total: 0,
            bucket_bounds_ms: bounds,
            bucket_counts: counts,
            sum_ms: 0.0,
        }
    }

    pub fn observe_request(&mut self, duration_ms: f64, ok: bool) {
        self.requests_total += 1;
        if !ok {
            self.errors_total += 1;
        }
        let d = duration_ms.max(0.0);
        self.sum_ms += d;
        let idx = self
            .bucket_bounds_ms
            .iter()
            .position(|&b| d <= b)
            .unwrap_or(self.bucket_bounds_ms.len());
        self.bucket_counts[idx] += 1;
    }

    pub fn estimated_p95_ms(&self) -> f64 {
        if self.requests_total == 0 {
            return 0.0;
        }
        let target = ((self.requests_total as f64) * 0.95).ceil() as u64;
        let mut cum = 0_u64;
        for (i, &c) in self.bucket_counts.iter().enumerate() {
            cum += c;
            if cum >= target {
                return *self.bucket_bounds_ms.get(i).unwrap_or(&500.0);
            }
        }
        500.0
    }

    /// Formats metrics in Prometheus text exposition format (`text/plain; version=0.0.4`).
    pub fn render_prometheus_text(&self) -> String {
        let mut out = String::new();
        writeln!(out, "# HELP ss_http_requests_total Total HTTP requests processed.").unwrap();
        writeln!(out, "# TYPE ss_http_requests_total counter").unwrap();
        writeln!(out, "ss_http_requests_total {}", self.requests_total).unwrap();
        writeln!(out, "# HELP ss_http_errors_total Total failed HTTP requests.").unwrap();
        writeln!(out, "# TYPE ss_http_errors_total counter").unwrap();
        writeln!(out, "ss_http_errors_total {}", self.errors_total).unwrap();
        writeln!(out, "# HELP ss_shots_simulated_total Total authoritative physics shots executed.").unwrap();
        writeln!(out, "# TYPE ss_shots_simulated_total counter").unwrap();
        writeln!(out, "ss_shots_simulated_total {}", self.shots_simulated_total).unwrap();
        writeln!(out, "# HELP ss_request_duration_ms_p95 Estimated p95 request latency (ms).").unwrap();
        writeln!(out, "# TYPE ss_request_duration_ms_p95 gauge").unwrap();
        writeln!(out, "ss_request_duration_ms_p95 {:.2}", self.estimated_p95_ms()).unwrap();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_exporter_computes_p95_and_prometheus_text() {
        let mut m = LatencyMetricsRecorder::new();
        for _ in 0..19 {
            m.observe_request(1.8, true);
        }
        m.observe_request(18.0, true);
        m.shots_simulated_total = 12;
        assert!(m.estimated_p95_ms() <= 25.0);
        let text = m.render_prometheus_text();
        assert!(text.contains("ss_http_requests_total 20"));
        assert!(text.contains("ss_shots_simulated_total 12"));
    }
}
