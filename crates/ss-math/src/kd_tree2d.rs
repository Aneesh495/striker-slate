use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KdPoint {
    pub id: usize,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
struct KdNode {
    point: KdPoint,
    split_x: bool,
    left: Option<Box<KdNode>>,
    right: Option<Box<KdNode>>,
}

/// Static 2D k-d tree supporting exact nearest-neighbor and radius cluster queries.
#[derive(Debug, Clone)]
pub struct KdTree2D {
    root: Option<Box<KdNode>>,
    count: usize,
}

impl KdTree2D {
    pub fn build(mut points: Vec<KdPoint>) -> Self {
        let count = points.len();
        let root = Self::build_recursive(&mut points, 0);
        Self { root, count }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn build_recursive(pts: &mut [KdPoint], depth: usize) -> Option<Box<KdNode>> {
        if pts.is_empty() {
            return None;
        }
        let split_x = depth % 2 == 0;
        pts.sort_by(|a, b| {
            if split_x {
                a.x.total_cmp(&b.x)
            } else {
                a.y.total_cmp(&b.y)
            }
        });
        let mid = pts.len() / 2;
        let point = pts[mid].clone();
        let (left_slice, right_all) = pts.split_at_mut(mid);
        let right_slice = &mut right_all[1..];
        Some(Box::new(KdNode {
            point,
            split_x,
            left: Self::build_recursive(left_slice, depth + 1),
            right: Self::build_recursive(right_slice, depth + 1),
        }))
    }

    pub fn within_radius(&self, qx: f64, qy: f64, radius: f64) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        let r2 = radius * radius;
        Self::radius_search(self.root.as_deref(), qx, qy, radius, r2, &mut out);
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }

    fn radius_search(
        node: Option<&KdNode>,
        qx: f64,
        qy: f64,
        r: f64,
        r2: f64,
        out: &mut Vec<(usize, f64)>,
    ) {
        let Some(n) = node else { return };
        let dx = qx - n.point.x;
        let dy = qy - n.point.y;
        let d2 = dx * dx + dy * dy;
        if d2 <= r2 {
            out.push((n.point.id, d2.sqrt()));
        }
        let diff = if n.split_x {
            qx - n.point.x
        } else {
            qy - n.point.y
        };
        let (first, second) = if diff <= 0.0 {
            (n.left.as_deref(), n.right.as_deref())
        } else {
            (n.right.as_deref(), n.left.as_deref())
        };
        Self::radius_search(first, qx, qy, r, r2, out);
        if diff.abs() <= r {
            Self::radius_search(second, qx, qy, r, r2, out);
        }
    }

    pub fn nearest(&self, qx: f64, qy: f64) -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64)> = None;
        Self::nn_search(self.root.as_deref(), qx, qy, &mut best);
        best.map(|(id, d2)| (id, d2.sqrt()))
    }

    fn nn_search(node: Option<&KdNode>, qx: f64, qy: f64, best: &mut Option<(usize, f64)>) {
        let Some(n) = node else { return };
        let dx = qx - n.point.x;
        let dy = qy - n.point.y;
        let d2 = dx * dx + dy * dy;
        if best.map_or(true, |(_, bd2)| d2 < bd2) {
            *best = Some((n.point.id, d2));
        }
        let diff = if n.split_x {
            qx - n.point.x
        } else {
            qy - n.point.y
        };
        let (first, second) = if diff <= 0.0 {
            (n.left.as_deref(), n.right.as_deref())
        } else {
            (n.right.as_deref(), n.left.as_deref())
        };
        Self::nn_search(first, qx, qy, best);
        if best.map_or(true, |(_, bd2)| diff * diff < bd2) {
            Self::nn_search(second, qx, qy, best);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kdtree_matches_bruteforce_nearest_and_radius() {
        let pts = vec![
            KdPoint { id: 0, x: 0.0, y: 0.0 },
            KdPoint { id: 1, x: 3.1, y: 0.5 },
            KdPoint { id: 2, x: -6.0, y: 4.0 },
            KdPoint { id: 3, x: 2.0, y: -1.5 },
            KdPoint { id: 4, x: 18.0, y: 12.0 },
        ];
        let tree = KdTree2D::build(pts);
        let nn = tree.nearest(2.8, 0.2).unwrap();
        assert_eq!(nn.0, 1);
        let rad = tree.within_radius(0.0, 0.0, 4.0);
        assert_eq!(rad.len(), 3);
    }
}
