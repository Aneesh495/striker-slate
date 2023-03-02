use std::cmp::Ordering;
use std::collections::BinaryHeap;

use ss_math::{Aabb2, Bvh2D, Fixed, SpatialItem, Vec2Fx};

use crate::engine::PhysicsBody;
use crate::toi::ToiCandidate;

/// Priority-queue entry ordered by earliest time-of-impact (`t`) with epoch tagging
/// so invalidated stale events are skipped in O(1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledToi {
    pub t: Fixed,
    pub body_a: usize,
    pub body_b: Option<usize>,
    pub epoch_a: u64,
    pub epoch_b: u64,
    pub candidate: ToiCandidate,
}

impl Ord for ScheduledToi {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order for BinaryHeap min-queue by timestamp
        other
            .t
            .cmp(&self.t)
            .then_with(|| other.body_a.cmp(&self.body_a))
            .then_with(|| other.body_b.cmp(&self.body_b))
    }
}

impl PartialOrd for ScheduledToi {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Manages swept-AABB broadphase culling and epoch-based TOI event invalidation.
#[derive(Debug, Clone)]
pub struct BroadphaseScheduler {
    pub epochs: Vec<u64>,
    heap: BinaryHeap<ScheduledToi>,
}

impl BroadphaseScheduler {
    pub fn new(body_count: usize) -> Self {
        Self {
            epochs: vec![0; body_count],
            heap: BinaryHeap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.heap.clear();
        for e in &mut self.epochs {
            *e += 1;
        }
    }

    pub fn bump_body(&mut self, body_idx: usize) {
        self.epochs[body_idx] = self.epochs[body_idx].wrapping_add(1);
    }

    pub fn push(&mut self, body_a: usize, body_b: Option<usize>, cand: ToiCandidate) {
        self.heap.push(ScheduledToi {
            t: cand.t,
            body_a,
            body_b,
            epoch_a: self.epochs[body_a],
            epoch_b: body_b.map_or(0, |b| self.epochs[b]),
            candidate: cand,
        });
    }

    pub fn pop_valid(&mut self) -> Option<ScheduledToi> {
        while let Some(item) = self.heap.pop() {
            if item.epoch_a != self.epochs[item.body_a] {
                continue;
            }
            if let Some(b) = item.body_b {
                if item.epoch_b != self.epochs[b] {
                    continue;
                }
            }
            return Some(item);
        }
        None
    }

    /// Builds a swept AABB BVH across `[0, dt]` to prune non-overlapping body pairs.
    pub fn swept_candidate_pairs(bodies: &[PhysicsBody], dt: Fixed) -> Vec<(usize, usize)> {
        let mut items = Vec::with_capacity(bodies.len());
        let pad = Fixed::from_f64(0.05);
        for (i, b) in bodies.iter().enumerate() {
            if !b.active {
                continue;
            }
            let p1 = b.pos + b.vel * dt;
            let a0 = Aabb2::from_circle(b.pos, b.radius + pad);
            let a1 = Aabb2::from_circle(p1, b.radius + pad);
            items.push(SpatialItem {
                id: i,
                bounds: a0.merge(a1),
            });
        }
        let bvh = Bvh2D::build(items.clone());
        let mut pairs = Vec::new();
        for it in &items {
            for other in bvh.query_aabb(it.bounds) {
                if it.id < other {
                    pairs.push((it.id, other));
                }
            }
        }
        pairs
    }
}
