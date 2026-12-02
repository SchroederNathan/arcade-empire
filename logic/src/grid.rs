//! Tiles, rotations, footprints and the edges between tiles.
use exact_game::Data;

/// One floor tile, named by its north corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Data)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
}

impl Tile {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn offset(self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }

    /// The four tiles that share an edge with this tile.
    pub const fn neighbours(self) -> [Tile; 4] {
        [
            self.offset(0, -1),
            self.offset(1, 0),
            self.offset(0, 1),
            self.offset(-1, 0),
        ]
    }

    /// The tiles of the rectangle with corners `a` and `b`, row by row.
    pub fn rectangle(a: Tile, b: Tile) -> impl Iterator<Item = Tile> {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| Tile::new(x, y)))
    }
}

/// Quarter turns, clockwise seen from above. An item at rotation 0 faces +y.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Data)]
pub struct Rotation(u8);

impl Rotation {
    pub const fn new(quarter_turns: u8) -> Self {
        Self(quarter_turns % 4)
    }

    pub const fn quarter_turns(self) -> u8 {
        self.0
    }

    pub const fn turned(self) -> Self {
        Self::new(self.0 + 1)
    }

    /// The tile step in the direction an item at this rotation faces.
    pub const fn facing(self) -> (i32, i32) {
        [(0, 1), (-1, 0), (0, -1), (1, 0)][self.0 as usize]
    }
}

/// The tiles an item covers before rotation: `width` along x and `depth` along y.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Footprint {
    pub width: i32,
    pub depth: i32,
}

impl Footprint {
    pub const fn new(width: i32, depth: i32) -> Self {
        Self { width, depth }
    }

    /// The footprint as it lies on the floor after a rotation.
    pub const fn rotated(self, rotation: Rotation) -> Self {
        if rotation.0 % 2 == 1 {
            Self::new(self.depth, self.width)
        } else {
            self
        }
    }

    /// Rotates an offset given in unrotated tiles. The offset may lie outside the footprint,
    /// as an interaction tile in front of a machine does.
    pub const fn rotate_offset(self, offset: (i32, i32), rotation: Rotation) -> (i32, i32) {
        let (i, j) = offset;
        match rotation.0 {
            0 => (i, j),
            1 => (self.depth - 1 - j, i),
            2 => (self.width - 1 - i, self.depth - 1 - j),
            _ => (j, self.width - 1 - i),
        }
    }

    /// The tiles covered when the rotated footprint's north corner tile is `at`.
    pub fn tiles(self, at: Tile, rotation: Rotation) -> impl Iterator<Item = Tile> {
        let turned = self.rotated(rotation);
        (0..turned.depth).flat_map(move |j| (0..turned.width).map(move |i| at.offset(i, j)))
    }
}

/// The side of a tile that an edge lies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Data)]
pub enum Side {
    /// The edge shared with the tile at `y - 1`.
    #[default]
    North,
    /// The edge shared with the tile at `x - 1`.
    West,
}

impl Side {
    /// The other side. A wall on the north side runs along x, and a wall on the west side
    /// runs along y, so a turn is a quarter turn of the wall.
    pub const fn turned(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::West => Self::North,
        }
    }
}

/// The edge between two adjacent tiles. Each edge has one name: the north or west side of the
/// tile with the larger coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Data)]
pub struct Edge {
    pub x: i32,
    pub y: i32,
    pub side: Side,
}

impl Edge {
    pub const fn new(x: i32, y: i32, side: Side) -> Self {
        Self { x, y, side }
    }

    /// The edge that two tiles share, when the tiles are adjacent.
    pub fn between(a: Tile, b: Tile) -> Option<Self> {
        let (far, near) = if (a.x, a.y) < (b.x, b.y) {
            (a, b)
        } else {
            (b, a)
        };
        match (near.x - far.x, near.y - far.y) {
            (0, 1) => Some(Self::new(near.x, near.y, Side::North)),
            (1, 0) => Some(Self::new(near.x, near.y, Side::West)),
            _ => None,
        }
    }

    /// The tile that names the edge. It is the tile nearer to the viewer.
    pub const fn near(self) -> Tile {
        Tile::new(self.x, self.y)
    }

    /// The tile on the other side of the edge. It is the tile farther from the viewer.
    pub const fn far(self) -> Tile {
        match self.side {
            Side::North => Tile::new(self.x, self.y - 1),
            Side::West => Tile::new(self.x - 1, self.y),
        }
    }
}
