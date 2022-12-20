use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};
use ss_rules::BoardSpec;

/// Corner pocket centers `(TR, TL, BL, BR)` in cm.
pub fn pocket_centers(spec: &BoardSpec) -> [Vec2Fx; 4] {
    let p = spec.pocket_center_offset_cm;
    [
        Vec2Fx::new(p, p),   // 0: Top-Right (+x, +y)
        Vec2Fx::new(-p, p),  // 1: Top-Left (-x, +y)
        Vec2Fx::new(-p, -p), // 2: Bottom-Left (-x, -y)
        Vec2Fx::new(p, -p),  // 3: Bottom-Right (+x, -y)
    ]
}

/// Which boundary primitive was struck by a disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardBoundaryHit {
    EastWall,
    WestWall,
    NorthWall,
    SouthWall,
    CornerArc { corner_index: u8 },
}

/// Result of checking whether a disk center entered a pocket capture region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PocketCaptureCheck {
    pub pocket_index: u8,
    pub t: Fixed,
}

/// Returns the effective capture radius for a disk of radius `body_r` falling into
/// a circular pocket of radius `pocket_r` (`R_capture = R_pocket - 0.08 * r_body`).
#[inline]
pub fn pocket_capture_radius(spec: &BoardSpec, body_r: Fixed) -> Fixed {
    spec.pocket_radius_cm - body_r * Fixed::from_f64(0.08)
}

/// Evaluates whether a disk at `pos` is currently captured by any corner pocket.
pub fn check_pocket_capture_now(
    spec: &BoardSpec,
    pos: Vec2Fx,
    body_r: Fixed,
) -> Option<u8> {
    let r_cap = pocket_capture_radius(spec, body_r);
    let r_cap_sq = r_cap * r_cap;
    for (idx, center) in pocket_centers(spec).into_iter().enumerate() {
        if pos.dist_sq(center) <= r_cap_sq {
            return Some(idx as u8);
        }
    }
    None
}

/// Outward unit normal pointing from the wall/corner inward into the board at `hit`.
pub fn boundary_inward_normal(
    spec: &BoardSpec,
    pos: Vec2Fx,
    hit: BoardBoundaryHit,
) -> Vec2Fx {
    match hit {
        BoardBoundaryHit::EastWall => Vec2Fx::new(Fixed::NEG_ONE, Fixed::ZERO),
        BoardBoundaryHit::WestWall => Vec2Fx::new(Fixed::ONE, Fixed::ZERO),
        BoardBoundaryHit::NorthWall => Vec2Fx::new(Fixed::ZERO, Fixed::NEG_ONE),
        BoardBoundaryHit::SouthWall => Vec2Fx::new(Fixed::ZERO, Fixed::ONE),
        BoardBoundaryHit::CornerArc { corner_index } => {
            let corner_center = pocket_centers(spec)[corner_index as usize];
            (corner_center - pos).normalized().unwrap_or_else(|| {
                let sign_x = if corner_center.x > Fixed::ZERO { Fixed::NEG_ONE } else { Fixed::ONE };
                let sign_y = if corner_center.y > Fixed::ZERO { Fixed::NEG_ONE } else { Fixed::ONE };
                Vec2Fx::new(sign_x, sign_y).normalized().unwrap()
            })
        }
    }
}
