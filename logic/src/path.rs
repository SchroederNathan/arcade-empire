//! Shortest paths and reachability over the tile grid.
use crate::grid::Tile;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The cost of one step before any penalty.
pub const STEP: u32 = 10;

/// A grid of `width` by `height` tiles. `step(from, to)` answers for two adjacent tiles: `None`
/// when a walker cannot make the step, else the penalty added to `STEP`.
pub struct Ground<F: Fn(Tile, Tile) -> Option<u32>> {
    pub width: i32,
    pub height: i32,
    pub step: F,
}

impl<F: Fn(Tile, Tile) -> Option<u32>> Ground<F> {
    fn index(&self, tile: Tile) -> Option<usize> {
        ((0..self.width).contains(&tile.x) && (0..self.height).contains(&tile.y))
            .then(|| (tile.y * self.width + tile.x) as usize)
    }

    fn tile(&self, index: usize) -> Tile {
        Tile::new(index as i32 % self.width, index as i32 / self.width)
    }

    /// The cheapest path from `start` to `goal`: the tiles after `start`, ending with `goal`.
    /// The path is empty when the two are the same tile, and `None` when no path exists.
    /// Equal paths resolve the same way on every run.
    pub fn path(&self, start: Tile, goal: Tile) -> Option<Vec<Tile>> {
        let (from, to) = (self.index(start)?, self.index(goal)?);
        let tiles = (self.width * self.height) as usize;
        let mut cost = vec![u32::MAX; tiles];
        let mut previous = vec![usize::MAX; tiles];
        let mut open = BinaryHeap::new();
        let estimate =
            |tile: Tile| ((tile.x - goal.x).abs() + (tile.y - goal.y).abs()) as u32 * STEP;
        cost[from] = 0;
        open.push(Reverse((estimate(start), 0u32, from)));
        let mut pushed = 0u32;
        while let Some(Reverse((_, _, at))) = open.pop() {
            if at == to {
                let mut path = Vec::new();
                let mut walk = to;
                while walk != from {
                    path.push(self.tile(walk));
                    walk = previous[walk];
                }
                path.reverse();
                return Some(path);
            }
            let here = self.tile(at);
            for next in here.neighbours() {
                let (Some(index), Some(penalty)) = (self.index(next), (self.step)(here, next))
                else {
                    continue;
                };
                let reached = cost[at] + STEP + penalty;
                if reached < cost[index] {
                    cost[index] = reached;
                    previous[index] = at;
                    pushed += 1;
                    open.push(Reverse((reached + estimate(next), pushed, index)));
                }
            }
        }
        None
    }

    /// Every tile that a walker can reach from any of `starts`, as a row-by-row grid.
    pub fn reachable(&self, starts: impl IntoIterator<Item = Tile>) -> Reach {
        let mut reached = vec![false; (self.width * self.height) as usize];
        let mut frontier: Vec<Tile> = Vec::new();
        for start in starts {
            if let Some(index) = self.index(start) {
                if !reached[index] {
                    reached[index] = true;
                    frontier.push(start);
                }
            }
        }
        while let Some(here) = frontier.pop() {
            for next in here.neighbours() {
                let Some(index) = self.index(next) else {
                    continue;
                };
                if !reached[index] && (self.step)(here, next).is_some() {
                    reached[index] = true;
                    frontier.push(next);
                }
            }
        }
        Reach {
            width: self.width,
            height: self.height,
            reached,
        }
    }
}

/// The tiles that a flood from some start tiles reached.
pub struct Reach {
    width: i32,
    height: i32,
    reached: Vec<bool>,
}

impl Reach {
    pub fn contains(&self, tile: Tile) -> bool {
        (0..self.width).contains(&tile.x)
            && (0..self.height).contains(&tile.y)
            && self.reached[(tile.y * self.width + tile.x) as usize]
    }

    pub fn count(&self) -> usize {
        self.reached.iter().filter(|reached| **reached).count()
    }
}
