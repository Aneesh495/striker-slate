use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};

use crate::board::{BoardState, Seat};
use crate::error::RulesError;
use crate::spec::{BoardSpec, RulesProfile};

/// Outcome of validating a striker baseline placement coordinate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementCheck {
    pub seat: Seat,
    pub baseline_s_cm: Fixed,
    pub world_pos: Vec2Fx,
    pub legal: bool,
    pub reason: Option<String>,
}

/// Closed legal lateral parameter interval `[start_cm, end_cm]` along a baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineInterval {
    pub start_cm: Fixed,
    pub end_cm: Fixed,
}

/// Maps lateral baseline coordinate `s` in `[-half_len, +half_len]` (left-to-right from
/// the player's perspective looking inward across the board) into world coordinates `(x, y)`.
pub fn baseline_world_pos(spec: &BoardSpec, seat: Seat, s_cm: Fixed) -> Vec2Fx {
    let offset = spec.baseline_center_offset_cm;
    match seat {
        Seat::South => Vec2Fx::new(s_cm, -offset),
        Seat::East => Vec2Fx::new(offset, s_cm),
        Seat::North => Vec2Fx::new(-s_cm, offset),
        Seat::West => Vec2Fx::new(-offset, -s_cm),
    }
}

/// Validates whether a striker centered at `s_cm` on `seat`'s baseline obeys ICF
/// placement laws (within baseline, base-circle moon-cut rule, zero coin overlap).
pub fn validate_striker_placement(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    seat: Seat,
    s_cm: Fixed,
) -> Result<PlacementCheck, RulesError> {
    let max_s = spec.baseline_half_len_cm;
    let world_pos = baseline_world_pos(spec, seat, s_cm);

    if s_cm.abs() > max_s + Fixed::EPSILON {
        return Ok(PlacementCheck {
            seat,
            baseline_s_cm: s_cm,
            world_pos,
            legal: false,
            reason: Some(format!(
                "striker coordinate {:.2} cm outside baseline bounds [{:.2}, {:.2}]",
                s_cm.to_f64(),
                -max_s.to_f64(),
                max_s.to_f64()
            )),
        });
    }

    // ICF Law: striker may not partially overlap a base circle ("moon cut");
    // it must either completely cover the base circle (|s| == max_s within tolerance)
    // or clear the base circle cleanly inside the baseline interior.
    if !profile.forgive_partial_base_circle_overlap {
        let abs_s = s_cm.abs().to_f64();
        let end_s = max_s.to_f64();
        let moon_tol = 0.08; // 0.8 mm exact seating tolerance at end circle center
        let touch_limit = end_s - (spec.base_circle_radius_cm.to_f64() + spec.striker_radius_cm.to_f64());
        if abs_s > touch_limit && (abs_s - end_s).abs() > moon_tol {
            return Ok(PlacementCheck {
                seat,
                baseline_s_cm: s_cm,
                world_pos,
                legal: false,
                reason: Some(
                    "ICF moon-cut fault: striker partially overlaps end base circle without covering it"
                        .to_string(),
                ),
            });
        }
    }

    let min_sep = spec.striker_radius_cm + spec.coin_radius_cm + Fixed::from_f64(0.01);
    let min_sep_sq = min_sep * min_sep;

    for piece in &board.pieces {
        if !piece.on_board {
            continue;
        }
        if piece.pos.dist_sq(world_pos) < min_sep_sq {
            return Ok(PlacementCheck {
                seat,
                baseline_s_cm: s_cm,
                world_pos,
                legal: false,
                reason: Some(format!(
                    "striker overlaps {:?} piece #{}",
                    piece.color, piece.id.0
                )),
            });
        }
    }

    Ok(PlacementCheck {
        seat,
        baseline_s_cm: s_cm,
        world_pos,
        legal: true,
        reason: None,
    })
}

/// Computes sorted closed intervals of legal `s_cm` along `seat`'s baseline.
///
/// Accounts for both coin-exclusion intervals along the baseline line `d_perp`
/// and ICF base-circle moon-cut exclusion zones near `±23.50 cm`.
pub fn legal_baseline_intervals(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    seat: Seat,
) -> Vec<BaselineInterval> {
    let half_len = spec.baseline_half_len_cm.to_f64();
    let min_sep = (spec.striker_radius_cm + spec.coin_radius_cm + Fixed::from_f64(0.02)).to_f64();
    let min_sep_sq = min_sep * min_sep;

    let mut blocked: Vec<(f64, f64)> = Vec::new();
    for piece in &board.pieces {
        if !piece.on_board {
            continue;
        }
        // Express piece center in baseline frame (s_along, d_perp)
        let origin = baseline_world_pos(spec, seat, Fixed::ZERO);
        let dir = baseline_world_pos(spec, seat, Fixed::ONE) - origin;
        let rel = piece.pos - origin;
        let s_piece = rel.dot(dir).to_f64();
        let d_perp = rel.cross(dir).to_f64();
        let rem_sq = min_sep_sq - d_perp * d_perp;
        if rem_sq > 0.0 {
            let half_chord = rem_sq.sqrt();
            blocked.push((s_piece - half_chord, s_piece + half_chord));
        }
    }

    if !profile.forgive_partial_base_circle_overlap {
        let touch_limit =
            half_len - (spec.base_circle_radius_cm.to_f64() + spec.striker_radius_cm.to_f64());
        // Leave exact endpoint dots [±half_len - eps, ±half_len] allowed only if clear,
        // blocking the partial overlap zone (touch_limit, half_len - 0.08) and mirror.
        blocked.push((touch_limit, half_len - 0.06));
        blocked.push((-(half_len - 0.06), -touch_limit));
    }

    blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in blocked {
        let clo = lo.clamp(-half_len, half_len);
        let chi = hi.clamp(-half_len, half_len);
        if chi <= clo {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            if clo <= last.1 + 1e-6 {
                last.1 = last.1.max(chi);
                continue;
            }
        }
        merged.push((clo, chi));
    }

    let mut out = Vec::new();
    let mut cursor = -half_len;
    for (blo, bhi) in merged {
        if blo - cursor > 1e-4 {
            out.push(BaselineInterval {
                start_cm: Fixed::from_f64(cursor),
                end_cm: Fixed::from_f64(blo),
            });
        }
        cursor = cursor.max(bhi);
    }
    if half_len - cursor > 1e-4 {
        out.push(BaselineInterval {
            start_cm: Fixed::from_f64(cursor),
            end_cm: Fixed::from_f64(half_len),
        });
    }
    out
}

/// Snaps `desired_s` to the closest legal coordinate on `seat`'s baseline, if any exists.
pub fn nearest_legal_baseline_param(
    board: &BoardState,
    spec: &BoardSpec,
    profile: &RulesProfile,
    seat: Seat,
    desired_s: Fixed,
) -> Option<Fixed> {
    if let Ok(chk) = validate_striker_placement(board, spec, profile, seat, desired_s) {
        if chk.legal {
            return Some(desired_s);
        }
    }
    let intervals = legal_baseline_intervals(board, spec, profile, seat);
    let target = desired_s.to_f64();
    let mut best: Option<(f64, Fixed)> = None;
    for iv in intervals {
        let lo = iv.start_cm.to_f64();
        let hi = iv.end_cm.to_f64();
        let clamped = target.clamp(lo, hi);
        let fx = Fixed::from_f64(clamped);
        if let Ok(chk) = validate_striker_placement(board, spec, profile, seat, fx) {
            if chk.legal {
                let d = (clamped - target).abs();
                if best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, fx));
                }
            }
        }
    }
    best.map(|(_, f)| f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::standard_icf_rack;

    #[test]
    fn moon_cut_rejected_in_icf_allowed_in_casual() {
        let spec = BoardSpec::icf_standard();
        let board = standard_icf_rack(&spec, Seat::South);
        let icf = RulesProfile::icf_official(false);
        let casual = RulesProfile::casual_freestyle(false);

        // 21.5 cm partially overlaps the 23.5 cm base circle
        let s = Fixed::from_f64(21.5);
        assert!(!validate_striker_placement(&board, &spec, &icf, Seat::South, s).unwrap().legal);
        assert!(validate_striker_placement(&board, &spec, &casual, Seat::South, s).unwrap().legal);

        // Exact base circle center 23.5 cm is legal in both
        let end = Fixed::from_f64(23.5);
        assert!(validate_striker_placement(&board, &spec, &icf, Seat::South, end).unwrap().legal);
    }
}
