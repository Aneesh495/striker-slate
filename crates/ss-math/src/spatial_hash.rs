use serde::{Deserialize, Serialize};
use ss_math_types::*;

mod ss_math_types {
    pub use crate::fixed::Fixed;
    pub use crate::vec2::{Aabb2, Vec2Fx};
}

/// Entry stored inside a 2D spatial hash grid or BVH leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialItem {
    pub id: usize,
    pub bounds: Aabb2,
}

/// Deterministic 2D uniform spatial grid for broad-phase disk proximity queries.
#[derive(Debug, Clone)]
pub struct UniformGrid2D {
    origin: Vec2Fx,
    cell_size: Fixed,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<usize>>,
}

impl UniformGrid2D {
    pub fn new(min_corner: Vec2Fx, max_corner: Vec2Fx, cell_size: Fixed) -> Self {
        let cs = cell_size.max(Fixed::ONE);
        let span_x = (max_corner.x - min_corner.x).max(cs);
        let span_y = (max_corner.y - min_corner.y).max(cs);
        let cols = ((span_x / cs).to_f64().ceil() as usize).clamp(1, 256);
        let rows = ((span_y / cs).to_f64().ceil() as usize).clamp(1, 256);
        Self {
            origin: min_corner,
            cell_size: cs,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
        }
    }

    pub fn clear(&mut self) {
        for c in &mut self.cells {
            c.clear();
        }
    }

    fn cell_coords(&self, p: Vec2Fx) -> (usize, usize) {
        let gx = ((p.x - self.origin.x) / self.cell_size).to_f64().floor() as isize;
        let gy = ((p.y - self.origin.y) / self.cell_size).to_f64().floor() as isize;
        let cx = gx.clamp(0, (self.cols as isize) - 1) as usize;
        let cy = gy.clamp(0, (self.rows as isize) - 1) as usize;
        (cx, cy)
    }

    pub fn insert(&mut self, id: usize, bounds: Aabb2) {
        let (x0, y0) = self.cell_coords(bounds.min);
        let (x1, y1) = self.cell_coords(bounds.max);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.cells[y * self.cols + x].push(id);
            }
        }
    }

    /// Queries deduplicated candidate IDs overlapping `query_box`.
    pub fn query(&self, query_box: Aabb2, scratch_seen: &mut Vec<usize>) -> Vec<usize> {
        scratch_seen.clear();
        let (x0, y0) = self.cell_coords(query_box.min);
        let (x1, y1) = self.cell_coords(query_box.max);
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                for &id in &self.cells[y * self.cols + x] {
                    if !scratch_seen.contains(&id) {
                        scratch_seen.push(id);
                        out.push(id);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}

/// Static/rebuildable 2D Bounding Volume Hierarchy (BVH) using Surface Area Heuristic splits.
#[derive(Debug, Clone)]
pub struct Bvh2D {
    nodes: Vec<BvhNode>,
}

#[derive(Debug, Clone)]
enum BvhNode {
    Leaf {
        bounds: Aabb2,
        items: Vec<SpatialItem>,
    },
    Internal {
        bounds: Aabb2,
        left: usize,
        right: usize,
    },
}

impl BvhNode {
    fn bounds(&self) -> Aabb2 {
        match self {
            BvhNode::Leaf { bounds, .. } => *bounds,
            BvhNode::Internal { bounds, .. } => *bounds,
        }
    }
}

impl Bvh2D {
    pub fn build(mut items: Vec<SpatialItem>) -> Self {
        let mut nodes = Vec::new();
        if !items.is_empty() {
            Self::build_recursive(&mut items, &mut nodes);
        }
        Self { nodes }
    }

    fn build_recursive(slice: &mut [SpatialItem], nodes: &mut Vec<BvhNode>) -> usize {
        let mut total = slice[0].bounds;
        for item in slice.iter().skip(1) {
            total = total.merge(item.bounds);
        }
        if slice.len() <= 2 {
            let idx = nodes.len();
            nodes.push(BvhNode::Leaf {
                bounds: total,
                items: slice.to_vec(),
            });
            return idx;
        }

        let ext_x = total.max.x - total.min.x;
        let ext_y = total.max.y - total.min.y;
        let split_x = ext_x >= ext_y;
        slice.sort_by(|a, b| {
            let ca = if split_x {
                a.bounds.min.x + a.bounds.max.x
            } else {
                a.bounds.min.y + a.bounds.max.y
            };
            let cb = if split_x {
                b.bounds.min.x + b.bounds.max.x
            } else {
                b.bounds.min.y + b.bounds.max.y
            };
            ca.cmp(&cb).then_with(|| a.id.cmp(&b.id))
        });

        let mid = slice.len() / 2;
        let (left_slice, right_slice) = slice.split_at_mut(mid);
        let left_idx = Self::build_recursive(left_slice, nodes);
        let right_idx = Self::build_recursive(right_slice, nodes);
        let bounds = nodes[left_idx].bounds().merge(nodes[right_idx].bounds());
        let idx = nodes.len();
        nodes.push(BvhNode::Internal {
            bounds,
            left: left_idx,
            right: right_idx,
        });
        idx
    }

    pub fn query_aabb(&self, query: Aabb2) -> Vec<usize> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![self.nodes.len() - 1];
        while let Some(idx) = stack.pop() {
            match &self.nodes[idx] {
                BvhNode::Leaf { bounds, items } => {
                    if bounds.overlaps(query) {
                        for it in items {
                            if it.bounds.overlaps(query) {
                                out.push(it.id);
                            }
                        }
                    }
                }
                BvhNode::Internal {
                    bounds,
                    left,
                    right,
                } => {
                    if bounds.overlaps(query) {
                        stack.push(*left);
                        stack.push(*right);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}
