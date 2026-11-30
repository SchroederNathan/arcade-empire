//! The arcade as the simulation knows it.
use crate::build::UndoEntry;
use crate::grid::{Edge, Side, Tile};
use crate::objects::Objects;
use crate::plot::Plot;
use crate::tuning::Tuning;
use exact_game::Resource;

#[derive(Default, Resource)]
pub struct Arcade {
    pub plot: Plot,
    pub objects: Objects,
    pub cash: i64,
    pub level: u32,
    /// The construction changes that the player can undo, oldest first.
    pub undo: Vec<UndoEntry>,
    /// Counts layout changes. The scene redraws the plot and the items after one.
    pub revision: u32,
}

impl Arcade {
    pub const PLOT_SIZE: i32 = 24;
    pub const START_LAND: (Tile, Tile) = (Tile::new(7, 7), Tile::new(16, 16));
    pub const START_ROOM: (Tile, Tile) = (Tile::new(9, 9), Tile::new(14, 14));
    pub const START_DOOR: Edge = Edge::new(12, 15, Side::North);
    pub const START_FLOOR: &'static str = "checker_purple";

    /// An empty 6 by 6 room with one entrance, on 10 by 10 tiles of owned land.
    pub fn starter(tuning: &Tuning) -> Self {
        let mut plot = Plot::new(Self::PLOT_SIZE, Self::PLOT_SIZE, "brick");
        for tile in Tile::rectangle(Self::START_LAND.0, Self::START_LAND.1) {
            plot.own(tile);
        }
        for tile in Tile::rectangle(Self::START_ROOM.0, Self::START_ROOM.1) {
            plot.set_floor(tile, Some(Self::START_FLOOR));
        }
        plot.set_door(Self::START_DOOR, true);
        Self {
            plot,
            objects: Objects::default(),
            cash: tuning.starting_cash,
            level: 1,
            undo: Vec::new(),
            revision: 1,
        }
    }
}
