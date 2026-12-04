//! Flow field: path distance from every tile to the nearest standing player.
//! Robots walk downhill on it, so a whole swarm needs one search per refresh.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use macroquad::prelude::*;

use crate::arena::{Arena, H, W, cell_of, center};

const DIRS: [(i32, i32, u32); 8] = [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)];

pub struct Flow {
    dist: Vec<u32>,
}

impl Default for Flow {
    fn default() -> Self {
        Self::new()
    }
}

impl Flow {
    pub fn new() -> Flow {
        Flow { dist: vec![u32::MAX; W * H] }
    }

    fn idx(x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < W as i32 && y < H as i32).then(|| y as usize * W + x as usize)
    }

    /// Diagonal steps may not cut a solid corner.
    fn can_step(a: &Arena, x: i32, y: i32, dx: i32, dy: i32) -> bool {
        !a.solid(x + dx, y + dy) && (dx == 0 || dy == 0 || (!a.solid(x + dx, y) && !a.solid(x, y + dy)))
    }

    pub fn compute(&mut self, a: &Arena, seeds: &[Vec2]) {
        self.dist.fill(u32::MAX);
        let mut heap = BinaryHeap::new();
        for s in seeds {
            let (x, y) = cell_of(*s);
            if let Some(i) = Self::idx(x, y) {
                self.dist[i] = 0;
                heap.push(Reverse((0u32, x, y)));
            }
        }
        while let Some(Reverse((d, x, y))) = heap.pop() {
            if d > self.dist[Self::idx(x, y).unwrap()] {
                continue;
            }
            for (dx, dy, cost) in DIRS {
                if !Self::can_step(a, x, y, dx, dy) {
                    continue;
                }
                let Some(n) = Self::idx(x + dx, y + dy) else { continue };
                let nd = d + cost;
                if nd < self.dist[n] {
                    self.dist[n] = nd;
                    heap.push(Reverse((nd, x + dx, y + dy)));
                }
            }
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// Path distance in tiles (infinite if unreachable).
    pub fn dist_at(&self, p: Vec2) -> f32 {
        let (x, y) = cell_of(p);
        match Self::idx(x, y).map(|i| self.dist[i]) {
            Some(d) if d != u32::MAX => d as f32 / 10.0,
            _ => f32::INFINITY,
        }
    }

    /// Unit direction toward the next tile on the way to a player.
    pub fn step_dir(&self, a: &Arena, p: Vec2) -> Option<Vec2> {
        let (x, y) = cell_of(p);
        let here = Self::idx(x, y).map_or(u32::MAX, |i| self.dist[i]);
        let mut best: Option<(u32, i32, i32)> = None;
        for (dx, dy, _) in DIRS {
            if !Self::can_step(a, x, y, dx, dy) {
                continue;
            }
            if let Some(n) = Self::idx(x + dx, y + dy) {
                let d = self.dist[n];
                if d < here && best.is_none_or(|b| d < b.0) {
                    best = Some((d, x + dx, y + dy));
                }
            }
        }
        let (_, nx, ny) = best?;
        (center(nx, ny) - p).try_normalize()
    }
}
