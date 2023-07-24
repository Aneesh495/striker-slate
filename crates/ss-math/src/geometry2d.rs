use serde::{Deserialize, Serialize};

/// Exact signed distance from point `p` to closed line segment `[a, b]`,
/// returning `(distance, closest_point, parametric_t_in_0_1)`.
#[inline]
pub fn point_to_segment_distance(
    p: (f64, f64),
    a: (f64, f64),
    b: (f64, f64),
) -> (f64, (f64, f64), f64) {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let len2 = abx * abx + aby * aby;
    if len2 < 1e-18 {
        let d = ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
        return (d, a, 0.0);
    }
    let apx = p.0 - a.0;
    let apy = p.1 - a.1;
    let t = ((apx * abx + apy * aby) / len2).clamp(0.0, 1.0);
    let q = (a.0 + t * abx, a.1 + t * aby);
    let d = ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
    (d, q, t)
}

/// Checks whether capsule `([a, b], r_cap)` overlaps disk `(c, r_disk)`.
#[inline]
pub fn capsule_overlaps_disk(
    a: (f64, f64),
    b: (f64, f64),
    r_cap: f64,
    c: (f64, f64),
    r_disk: f64,
) -> bool {
    let (d, _, _) = point_to_segment_distance(c, a, b);
    d < r_cap + r_disk
}

/// Intersection parameter pair `(t_seg1, u_seg2)` if two closed segments intersect.
pub fn segment_intersection(
    a: (f64, f64),
    b: (f64, f64),
    c: (f64, f64),
    d: (f64, f64),
) -> Option<(f64, f64, (f64, f64))> {
    let rx = b.0 - a.0;
    let ry = b.1 - a.1;
    let sx = d.0 - c.0;
    let sy = d.1 - c.1;
    let denom = rx * sy - ry * sx;
    if denom.abs() < 1e-14 {
        return None;
    }
    let qpx = c.0 - a.0;
    let qpy = c.1 - a.1;
    let t = (qpx * sy - qpy * sx) / denom;
    let u = (qpx * ry - qpy * rx) / denom;
    if (-1e-10..=1.0 + 1e-10).contains(&t) && (-1e-10..=1.0 + 1e-10).contains(&u) {
        let tc = t.clamp(0.0, 1.0);
        let uc = u.clamp(0.0, 1.0);
        Some((tc, uc, (a.0 + tc * rx, a.1 + tc * ry)))
    } else {
        None
    }
}

/// Summary of visible angular corridor between `(origin)` and a target point `dest`
/// after accounting for circular blocker disks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SightlineClearance {
    pub distance_cm: f64,
    pub nominal_angle_rad: f64,
    pub min_blocker_clearance_cm: f64,
    pub blocking_indices: Vec<usize>,
    pub clean_corridor: bool,
}

/// Evaluates whether a linear shot corridor of swept half-width `swept_radius_cm` from
/// `origin` to `dest` is obstructed by any indexed blocker disk `(index, center, radius)`.
pub fn evaluate_corridor_clearance(
    origin: (f64, f64),
    dest: (f64, f64),
    swept_radius_cm: f64,
    blockers: &[(usize, (f64, f64), f64)],
) -> SightlineClearance {
    let dx = dest.0 - origin.0;
    let dy = dest.1 - origin.1;
    let distance_cm = (dx * dx + dy * dy).sqrt();
    let nominal_angle_rad = dy.atan2(dx);

    let mut min_clear = f64::INFINITY;
    let mut blocking = Vec::new();
    for &(idx, c, r_blk) in blockers {
        let (d, _, t) = point_to_segment_distance(c, origin, dest);
        // Ignore blockers strictly behind the origin or beyond the destination endcap
        if t <= 1e-4 || t >= 1.0 - 1e-4 {
            continue;
        }
        let clearance = d - (swept_radius_cm + r_blk);
        min_clear = min_clear.min(clearance);
        if clearance < 0.0 {
            blocking.push(idx);
        }
    }

    SightlineClearance {
        distance_cm,
        nominal_angle_rad,
        min_blocker_clearance_cm: if min_clear.is_finite() { min_clear } else { 99.0 },
        clean_corridor: blocking.is_empty(),
        blocking_indices: blocking,
    }
}

/// Computes the 2D convex hull (Monotone Chain, counter-clockwise) of a planar point set.
pub fn convex_hull_2d(pts_in: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut pts = pts_in.to_vec();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-10 && (a.1 - b.1).abs() < 1e-10);
    if pts.len() <= 2 {
        return pts;
    }

    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| -> f64 {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };

    let mut lower: Vec<(f64, f64)> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }

    let mut upper: Vec<(f64, f64)> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corridor_clearance_and_convex_hull_work_cleanly() {
        let clr_blocked = evaluate_corridor_clearance(
            (0.0, -25.0),
            (0.0, 25.0),
            2.05,
            &[(3, (0.5, 0.0), 1.55), (4, (12.0, 0.0), 1.55)],
        );
        assert!(!clr_blocked.clean_corridor);
        assert_eq!(clr_blocked.blocking_indices, vec![3]);

        let hull = convex_hull_2d(&[
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 4.0),
            (0.0, 4.0),
            (2.0, 2.0),
            (1.5, 2.5),
        ]);
        assert_eq!(hull.len(), 4);
    }
}
