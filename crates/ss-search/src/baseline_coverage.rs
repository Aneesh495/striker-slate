use serde::{Deserialize, Serialize};
use ss_rules::{legal_baseline_intervals, MatchState, Seat};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineControlReport {
    pub seat: Seat,
    pub total_baseline_span_cm: f64,
    pub legal_span_cm: f64,
    pub blocked_fraction: f64,
    pub interval_count: usize,
    pub moon_cut_hazard_pieces: usize,
}

/// Audits baseline freedom across the active shooter's baseline (`-23.5 .. +23.5 cm`),
/// measuring how aggressively clusters or scattered coins constrict legal striker placement.
pub fn analyze_baseline_coverage(state: &MatchState, seat: Seat) -> BaselineControlReport {
    let intervals = legal_baseline_intervals(&state.board, &state.spec, &state.profile, seat);
    let total_span = 2.0 * state.spec.baseline_half_len_cm.to_f64();
    let legal_span: f64 = intervals
        .iter()
        .map(|iv| (iv.end_cm.to_f64() - iv.start_cm.to_f64()).max(0.0))
        .sum();
    let blocked_fraction = (1.0 - legal_span / total_span.max(1e-6)).clamp(0.0, 1.0);

    // Count coins sitting within striker+coin collision envelope along the baseline band
    let band_y = state.spec.baseline_center_offset_cm.to_f64();
    let reach = state.spec.striker_radius_cm.to_f64() + state.spec.coin_radius_cm.to_f64();
    let mut moon_hazards = 0usize;
    for p in &state.board.pieces {
        if !p.on_board {
            continue;
        }
        let (x, y) = p.pos.to_f64_pair();
        let near = match seat {
            Seat::South => (y + band_y).abs() < reach && x.abs() <= 26.0,
            Seat::North => (y - band_y).abs() < reach && x.abs() <= 26.0,
            Seat::East => (x - band_y).abs() < reach && y.abs() <= 26.0,
            Seat::West => (x + band_y).abs() < reach && y.abs() <= 26.0,
        };
        if near {
            moon_hazards += 1;
        }
    }

    BaselineControlReport {
        seat,
        total_baseline_span_cm: total_span,
        legal_span_cm: legal_span,
        blocked_fraction,
        interval_count: intervals.len(),
        moon_cut_hazard_pieces: moon_hazards,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, RulesProfile};

    #[test]
    fn baseline_coverage_quantifies_moon_cut_obstruction() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].pos = Vec2Fx::from_f64(0.0, -25.26);

        let rep = analyze_baseline_coverage(&st, Seat::South);
        assert_eq!(rep.moon_cut_hazard_pieces, 1);
        assert!(rep.blocked_fraction > 0.05);
        assert!(rep.interval_count >= 2);
    }
}
