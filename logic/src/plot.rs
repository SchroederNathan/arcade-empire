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

#[derive(Clone, Debug, Default, Data)]
pub struct Plot {
    width: i32,
    height: i32,
    owned: Vec<bool>,
    /// The floor styles that `floor` names. A style stays in the list when its last tile goes.
    floor_styles: Vec<String>,
    /// One number for each tile: 0 for no floor, else the place of the style in `floor_styles`
    /// counted from 1. A copy of the plot copies no text for the tiles.
    floor: Vec<u8>,
    interior_walls: Vec<Edge>,
    doors: Vec<Edge>,
    pub wall_style: String,
}

/// Two plots are equal when they show the same land, floor, walls and doors. The order in which
/// the styles were first laid does not count.
impl PartialEq for Plot {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.owned == other.owned
            && self.interior_walls == other.interior_walls
            && self.doors == other.doors
            && self.wall_style == other.wall_style
            && self.floor.len() == other.floor.len()
            && self
                .floor
                .iter()
                .zip(&other.floor)
                .all(|(mine, theirs)| self.style(*mine) == other.style(*theirs))
    }
}

impl Plot {
    /// An empty plot: no owned land, no floor.
    pub fn new(width: i32, height: i32, wall_style: &str) -> Self {
        let tiles = (width * height) as usize;
        Self {
            width,
            height,
            owned: vec![false; tiles],
            floor_styles: Vec::new(),
            floor: vec![0; tiles],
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

    fn style(&self, number: u8) -> Option<&str> {
        let at = usize::from(number).checked_sub(1)?;
        self.floor_styles.get(at).map(String::as_str)
    }

    /// The number that `floor` holds for a style. A new style takes the next number, or the
    /// number of a style that no tile uses when the numbers have run out.
    fn style_number(&mut self, style: &str) -> u8 {
        if let Some(at) = self.floor_styles.iter().position(|known| known == style) {
            return at as u8 + 1;
        }
        if self.floor_styles.len() < usize::from(u8::MAX) {
            self.floor_styles.push(style.to_owned());
            return self.floor_styles.len() as u8;
        }
        let unused = (1..=u8::MAX).find(|number| !self.floor.contains(number));
        if let Some(number) = unused {
            self.floor_styles[usize::from(number) - 1] = style.to_owned();
        }
        unused.unwrap_or(0)
    }

    /// The floor style of a tile, when the tile has floor.
    pub fn floor(&self, tile: Tile) -> Option<&str> {
        self.index(tile).and_then(|i| self.style(self.floor[i]))
    }

    pub fn has_floor(&self, tile: Tile) -> bool {
        self.index(tile).is_some_and(|i| self.floor[i] != 0)
    }

    pub fn floor_count(&self) -> usize {
        self.floor.iter().filter(|number| **number != 0).count()
    }

    /// How many tiles each floor style covers, from one pass over the tiles.
    pub fn floor_census(&self) -> Vec<(&str, usize)> {
        let mut counts = vec![0usize; self.floor_styles.len() + 1];
        for number in &self.floor {
            counts[usize::from(*number).min(self.floor_styles.len())] += usize::from(*number != 0);
        }
        self.floor_styles
            .iter()
            .zip(&counts[1..])
            .filter(|(_, count)| **count > 0)
            .map(|(style, count)| (style.as_str(), *count))
            .collect()
    }

    /// The tiles that have floor, row by row.
    pub fn floor_tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        self.tiles().zip(&self.floor).filter(|(_, number)| **number != 0).map(|(tile, _)| tile)
    }

    /// Builds or removes floor, then drops the walls and doors that the change left without
    /// a floor on the correct sides.
    pub fn set_floor(&mut self, tile: Tile, style: Option<&str>) {
        if let Some(i) = self.index(tile) {
            let had = self.floor[i] != 0;
            self.floor[i] = match style {
                Some(style) if !style.is_empty() => self.style_number(style),
                _ => 0,
            };
            // Only a tile that gains or loses floor can change a wall or a door.
            if had != (self.floor[i] != 0) {
                self.tidy();
            }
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

    /// Whether the player built a wall on the edge.
    pub fn is_interior_wall(&self, edge: Edge) -> bool {
        self.wall(edge) == Some(Wall::Interior)
    }

    pub fn interior_wall_count(&self) -> usize {
        self.interior_walls.len()
    }

    pub fn door_count(&self) -> usize {
        self.doors.len()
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

    /// Whether a walker standing on `spot` faces a tile of `footprint` with no wall between them.
    pub fn open_to(&self, footprint: &[Tile], spot: Tile) -> bool {
        self.has_floor(spot)
            && footprint.iter().any(|tile| {
                Edge::between(*tile, spot).is_some_and(|edge| self.wall(edge).is_none())
            })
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
