//! The plot: owned land, built floor, walls and doors.
use crate::grid::{Edge, Side, Tile};
use exact_game::Data;

/// Why an edge holds a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    /// The edge separates a floor tile from a tile without floor. The plot derives these.
    Exterior,
    /// The player built the wall between two floor tiles.
    Interior,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Plot {
    width: i32,
    height: i32,
    owned: Vec<bool>,
    floor: Vec<String>,
    interior_walls: Vec<Edge>,
    doors: Vec<Edge>,
    pub wall_style: String,
}

impl Plot {
    /// An empty plot: no owned land, no floor.
    pub fn new(width: i32, height: i32, wall_style: &str) -> Self {
        let tiles = (width * height) as usize;
        Self {
            width,
            height,
            owned: vec![false; tiles],
            floor: vec![String::new(); tiles],
            interior_walls: Vec::new(),
            doors: Vec::new(),
            wall_style: wall_style.to_owned(),
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn contains(&self, tile: Tile) -> bool {
        (0..self.width).contains(&tile.x) && (0..self.height).contains(&tile.y)
    }

    fn index(&self, tile: Tile) -> Option<usize> {
        self.contains(tile)
            .then(|| (tile.y * self.width + tile.x) as usize)
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> {
        Tile::rectangle(Tile::new(0, 0), Tile::new(self.width - 1, self.height - 1))
    }

    pub fn is_owned(&self, tile: Tile) -> bool {
        self.index(tile).is_some_and(|i| self.owned[i])
    }

    /// Marks a tile as owned land. A tile outside the plot is ignored.
    pub fn own(&mut self, tile: Tile) {
        if let Some(i) = self.index(tile) {
            self.owned[i] = true;
        }
    }

    pub fn owned_count(&self) -> usize {
        self.owned.iter().filter(|owned| **owned).count()
    }

    /// The floor style of a tile, when the tile has floor.
    pub fn floor(&self, tile: Tile) -> Option<&str> {
        self.index(tile)
            .map(|i| self.floor[i].as_str())
            .filter(|style| !style.is_empty())
    }

    pub fn has_floor(&self, tile: Tile) -> bool {
        self.floor(tile).is_some()
    }

    pub fn floor_count(&self) -> usize {
        self.floor.iter().filter(|style| !style.is_empty()).count()
    }

    /// Builds or removes floor, then drops the walls and doors that the change left without
    /// a floor on the correct sides.
    pub fn set_floor(&mut self, tile: Tile, style: Option<&str>) {
        if let Some(i) = self.index(tile) {
            self.floor[i] = style.unwrap_or_default().to_owned();
            self.tidy();
        }
    }

    /// The wall on an edge, when the edge has one.
    pub fn wall(&self, edge: Edge) -> Option<Wall> {
        match (self.has_floor(edge.far()), self.has_floor(edge.near())) {
            (true, true) => self
                .interior_walls
                .binary_search(&edge)
                .is_ok()
                .then_some(Wall::Interior),
            (false, false) => None,
            _ => Some(Wall::Exterior),
        }
    }

    /// Builds or removes an interior wall. Returns false when the edge is not between two
    /// floor tiles.
    pub fn set_interior_wall(&mut self, edge: Edge, present: bool) -> bool {
        if !(self.has_floor(edge.far()) && self.has_floor(edge.near())) {
            return false;
        }
        set_member(&mut self.interior_walls, edge, present);
        self.tidy();
        true
    }

    pub fn has_door(&self, edge: Edge) -> bool {
        self.doors.binary_search(&edge).is_ok()
    }

    /// Opens or closes a doorway in a wall. Returns false when the edge has no wall.
    pub fn set_door(&mut self, edge: Edge, present: bool) -> bool {
        if self.wall(edge).is_none() {
            return false;
        }
        set_member(&mut self.doors, edge, present);
        true
    }

    /// The doors that lead outside.
    pub fn entrances(&self) -> impl Iterator<Item = Edge> + '_ {
        self.doors
            .iter()
            .copied()
            .filter(|door| self.wall(*door) == Some(Wall::Exterior))
    }

    /// Whether a walker can step between two adjacent tiles of the plot.
    pub fn passable(&self, from: Tile, to: Tile) -> bool {
        if !(self.contains(from) && self.contains(to)) {
            return false;
        }
        Edge::between(from, to).is_some_and(|edge| self.wall(edge).is_none() || self.has_door(edge))
    }

    /// Every wall of the plot with its kind and whether it has a door, in edge order.
    pub fn walls(&self) -> Vec<(Edge, Wall, bool)> {
        let mut walls = Vec::new();
        for y in 0..=self.height {
            for x in 0..=self.width {
                for side in [Side::North, Side::West] {
                    let edge = Edge::new(x, y, side);
                    if let Some(wall) = self.wall(edge) {
                        walls.push((edge, wall, self.has_door(edge)));
                    }
                }
            }
        }
        walls
    }

    fn tidy(&mut self) {
        let mut interior = std::mem::take(&mut self.interior_walls);
        interior.retain(|edge| self.has_floor(edge.far()) && self.has_floor(edge.near()));
        self.interior_walls = interior;
        let mut doors = std::mem::take(&mut self.doors);
        doors.retain(|edge| self.wall(*edge).is_some());
        self.doors = doors;
    }
}

fn set_member(edges: &mut Vec<Edge>, edge: Edge, present: bool) {
    match (edges.binary_search(&edge), present) {
        (Err(at), true) => edges.insert(at, edge),
        (Ok(at), false) => {
            edges.remove(at);
        }
        _ => {}
    }
}
