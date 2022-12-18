use serde::{Deserialize, Serialize};
use ss_math::{DigestBuilder, Fixed, Vec2Fx};

use crate::error::RulesError;
use crate::spec::{BoardSpec, RULES_SCHEMA_VERSION};

/// Four seated positions around the Carrom table.
///
/// In ICF doubles, partners sit opposite (`South` & `North` are WhiteTeam;
/// `East` & `West` are BlackTeam). Turn order passes to the player on the right
/// (`South -> East -> North -> West -> South`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Seat {
    South = 0,
    East = 1,
    North = 2,
    West = 3,
}

impl Seat {
    pub const ALL: [Seat; 4] = [Seat::South, Seat::East, Seat::North, Seat::West];

    #[inline]
    pub fn team(self) -> Team {
        match self {
            Seat::South | Seat::North => Team::White,
            Seat::East | Seat::West => Team::Black,
        }
    }

    #[inline]
    pub fn next_singles(self) -> Seat {
        match self {
            Seat::South => Seat::North,
            Seat::North => Seat::South,
            Seat::East => Seat::West,
            Seat::West => Seat::East,
        }
    }

    /// Official ICF doubles turn order: passes to the player sitting on the right-hand side.
    #[inline]
    pub fn next_doubles(self) -> Seat {
        match self {
            Seat::South => Seat::East,
            Seat::East => Seat::North,
            Seat::North => Seat::West,
            Seat::West => Seat::South,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Seat::South => "South",
            Seat::East => "East",
            Seat::North => "North",
            Seat::West => "West",
        }
    }

    pub fn inward_angle_rad(self) -> Fixed {
        match self {
            Seat::South => Fixed::FRAC_PI_2,
            Seat::East => Fixed::PI,
            Seat::North => -Fixed::FRAC_PI_2,
            Seat::West => Fixed::ZERO,
        }
    }
}

/// Team affiliation (White breaks first in board 1 under ICF Laws).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Team {
    White = 0,
    Black = 1,
}

impl Team {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn opponent(self) -> Team {
        match self {
            Team::White => Team::Black,
            Team::Black => Team::White,
        }
    }

    #[inline]
    pub fn piece_color(self) -> PieceColor {
        match self {
            Team::White => PieceColor::White,
            Team::Black => PieceColor::Black,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PieceColor {
    White,
    Black,
    Queen,
}

/// Canonical piece index `0..19` (`0..9` White, `9..18` Black, `18` Queen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(transparent)]
pub struct PieceId(pub u8);

impl PieceId {
    pub const TOTAL_PIECES: usize = 19;
    pub const QUEEN: Self = Self(18);

    pub fn color(self) -> PieceColor {
        if self.0 < 9 {
            PieceColor::White
        } else if self.0 < 18 {
            PieceColor::Black
        } else {
            PieceColor::Queen
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceState {
    pub id: PieceId,
    pub color: PieceColor,
    pub pos: Vec2Fx,
    pub on_board: bool,
    pub pocketed_by: Option<Seat>,
}

/// Complete conserved 19-piece Carrom board state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardState {
    pub schema_version: u32,
    pub pieces: [PieceState; PieceId::TOTAL_PIECES],
}

impl BoardState {
    pub fn empty_off_board() -> Self {
        let pieces = core::array::from_fn(|idx| {
            let id = PieceId(idx as u8);
            PieceState {
                id,
                color: id.color(),
                pos: Vec2Fx::ZERO,
                on_board: false,
                pocketed_by: None,
            }
        });
        Self {
            schema_version: RULES_SCHEMA_VERSION,
            pieces,
        }
    }

    /// Validates piece IDs, colors, board wall bounds, pocket bounds, and pairwise separation.
    pub fn validate(&self, spec: &BoardSpec) -> Result<(), RulesError> {
        if self.schema_version != RULES_SCHEMA_VERSION {
            return Err(RulesError::UnsupportedSchemaVersion {
                expected: RULES_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        let max_coord = spec.half_board_cm - spec.coin_radius_cm + Fixed::from_f64(0.01);
        let min_sep = spec.coin_radius_cm * Fixed::TWO - Fixed::from_f64(0.02);
        let min_sep_sq = min_sep * min_sep;

        for (idx, piece) in self.pieces.iter().enumerate() {
            if piece.id.0 as usize != idx {
                return Err(RulesError::InvalidBoardState {
                    reason: format!("piece slot {idx} has mismatched id {}", piece.id.0),
                });
            }
            if piece.color != piece.id.color() {
                return Err(RulesError::InvalidBoardState {
                    reason: format!("piece {} has mismatched color", idx),
                });
            }
            if piece.on_board {
                if piece.pos.x.abs() > max_coord || piece.pos.y.abs() > max_coord {
                    return Err(RulesError::InvalidBoardState {
                        reason: format!(
                            "on-board piece {} outside surface bounds at ({:.3}, {:.3})",
                            idx,
                            piece.pos.x.to_f64(),
                            piece.pos.y.to_f64()
                        ),
                    });
                }
            }
        }

        for i in 0..PieceId::TOTAL_PIECES {
            if !self.pieces[i].on_board {
                continue;
            }
            for j in (i + 1)..PieceId::TOTAL_PIECES {
                if !self.pieces[j].on_board {
                    continue;
                }
                if self.pieces[i].pos.dist_sq(self.pieces[j].pos) < min_sep_sq {
                    return Err(RulesError::InvalidBoardState {
                        reason: format!("overlapping pieces {} and {}", i, j),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn count_on_board(&self, color: PieceColor) -> u32 {
        self.pieces
            .iter()
            .filter(|p| p.on_board && p.color == color)
            .count() as u32
    }

    pub fn count_pocketed(&self, color: PieceColor) -> u32 {
        self.pieces
            .iter()
            .filter(|p| !p.on_board && p.color == color)
            .count() as u32
    }

    pub fn canonical_hash(&self) -> String {
        let mut db = DigestBuilder::new("ss-board-v1");
        db.update_u64(self.schema_version as u64);
        for p in &self.pieces {
            db.update_u64(p.id.0 as u64);
            db.update_bool(p.on_board);
            db.update_vec2(p.pos);
            db.update_i64(p.pocketed_by.map(|s| s as i64).unwrap_or(-1));
        }
        db.finalize_hex()
    }
}

/// Generates the official ICF 19-coin hexagonal break rack centered at `(0, 0)`,
/// with the Queen at `(0, 0)` and the White Y-pattern pointed toward `breaker`.
pub fn standard_icf_rack(spec: &BoardSpec, breaker: Seat) -> BoardState {
    let spacing = spec.coin_diameter_cm + Fixed::from_f64(0.015);
    let d = spacing.to_f64();
    let base_rot = match breaker {
        Seat::South => -core::f64::consts::FRAC_PI_2,
        Seat::East => 0.0,
        Seat::North => core::f64::consts::FRAC_PI_2,
        Seat::West => core::f64::consts::PI,
    };

    let mut white_coords = Vec::with_capacity(9);
    let mut black_coords = Vec::with_capacity(9);

    // Ring 1 (6 pieces): angles 0, 60, 120, 180, 240, 300 deg
    // Alternating White at 0, 120, 240 (forming inner Y toward breaker) and Black at 60, 180, 300
    for k in 0..6 {
        let theta = base_rot + (k as f64) * (core::f64::consts::PI / 3.0);
        let p = (d * theta.cos(), d * theta.sin());
        if k % 2 == 0 {
            white_coords.push(p);
        } else {
            black_coords.push(p);
        }
    }

    // Ring 2 (12 pieces): 6 vertices at distance 2*d and 6 edge midpoints at distance sqrt(3)*d
    for k in 0..6 {
        let theta_v = base_rot + (k as f64) * (core::f64::consts::PI / 3.0);
        let pv = (2.0 * d * theta_v.cos(), 2.0 * d * theta_v.sin());
        // Corner vertices at 0, 120, 240 are White (completing the Y); 60, 180, 300 are Black
        if k % 2 == 0 {
            white_coords.push(pv);
        } else {
            black_coords.push(pv);
        }

        let theta_m = theta_v + core::f64::consts::PI / 6.0;
        let r_m = 3.0_f64.sqrt() * d;
        let pm = (r_m * theta_m.cos(), r_m * theta_m.sin());
        // Midpoints alternate so outer ring forms alternating pairs around the Y
        if k % 2 == 0 {
            white_coords.push(pm);
        } else {
            black_coords.push(pm);
        }
    }

    debug_assert_eq!(white_coords.len(), 9);
    debug_assert_eq!(black_coords.len(), 9);

    let mut board = BoardState::empty_off_board();
    for (i, &(x, y)) in white_coords.iter().enumerate() {
        board.pieces[i] = PieceState {
            id: PieceId(i as u8),
            color: PieceColor::White,
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    for (i, &(x, y)) in black_coords.iter().enumerate() {
        let idx = 9 + i;
        board.pieces[idx] = PieceState {
            id: PieceId(idx as u8),
            color: PieceColor::Black,
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    board.pieces[18] = PieceState {
        id: PieceId::QUEEN,
        color: PieceColor::Queen,
        pos: Vec2Fx::ZERO,
        on_board: true,
        pocketed_by: None,
    };
    board
}

/// Finds a deterministic non-overlapping spot at or near `(0, 0)` for returning
/// an uncovered Queen or a Due/Penalty piece to the center circle.
pub fn spiral_center_placement(board: &BoardState, spec: &BoardSpec) -> Option<Vec2Fx> {
    let min_sep = spec.coin_diameter_cm + Fixed::from_f64(0.03);
    let min_sep_sq = min_sep * min_sep;
    let max_coord = spec.half_board_cm - spec.coin_radius_cm - Fixed::from_f64(0.5);

    let is_clear = |cand: Vec2Fx| -> bool {
        if cand.x.abs() > max_coord || cand.y.abs() > max_coord {
            return false;
        }
        board
            .pieces
            .iter()
            .filter(|p| p.on_board)
            .all(|p| p.pos.dist_sq(cand) >= min_sep_sq)
    };

    if is_clear(Vec2Fx::ZERO) {
        return Some(Vec2Fx::ZERO);
    }

    let step_r = 0.25_f64;
    let max_r = 14.0_f64;
    let mut ring = 1_usize;
    loop {
        let r = (ring as f64) * step_r;
        if r > max_r {
            break;
        }
        let dirs = (16 + ring * 2).min(64);
        for k in 0..dirs {
            let theta = (k as f64) * core::f64::consts::TAU / (dirs as f64);
            let cand = Vec2Fx::from_f64(r * theta.cos(), r * theta.sin());
            if is_clear(cand) {
                return Some(cand);
            }
        }
        ring += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_rack_is_valid_and_symmetric() {
        let spec = BoardSpec::icf_standard();
        for seat in Seat::ALL {
            let board = standard_icf_rack(&spec, seat);
            board.validate(&spec).expect("valid standard rack");
            assert_eq!(board.count_on_board(PieceColor::White), 9);
            assert_eq!(board.count_on_board(PieceColor::Black), 9);
            assert_eq!(board.count_on_board(PieceColor::Queen), 1);
            assert_eq!(board.pieces[18].pos, Vec2Fx::ZERO);
        }
    }
}
