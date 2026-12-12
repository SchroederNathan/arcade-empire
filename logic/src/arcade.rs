//! The arcade as the simulation knows it.
use crate::build::UndoEntry;
use crate::combos::{ComboState, Discovered};
use crate::crowd::{Crowd, Pop};
use crate::goals::Board;
use crate::grid::{Edge, Side, Tile};
use crate::hype::HypeState;
use crate::ledger::Ledger;
use crate::objects::Objects;
use crate::perks::Owned;
use crate::plot::Plot;
use crate::sim::Event;
use crate::staff::Staff;
use crate::tuning::Tuning;
use exact_game::{Data, Resource};

/// The decoration of one layout revision. Counting it reads every floor tile, so the count is
/// kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Decor {
    pub revision: u32,
    pub score: f32,
}

#[derive(Default, Resource)]
pub struct Arcade {
    pub plot: Plot,
    pub objects: Objects,
    pub crowd: Crowd,
    pub insights: crate::insights::Insights,
    pub perks: Vec<Owned>,
    /// When true, the oldest Retro Cabinet was supplied free and has no base resale value.
    pub loaner: bool,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    /// The contract board: the active contract of each lane.
    pub board: Board,
    pub ledger: Ledger,
    pub league: crate::league::League,
    pub hype: HypeState,
    pub staff: Staff,
    pub combos: ComboState,
    pub discovered_combos: Discovered,
    pub pops: Vec<Pop>,
    pub last_pop_id: u32,
    pub golden_tokens: u32,
    pub franchise_stars: u32,
    pub stars_awarded: u32,
    pub location: u32,
    /// Looks that the player owns, and the one in use. Nothing sells them yet.
    pub cosmetics: Vec<String>,
    pub equipped: String,
    pub jackpots: u32,
    pub tickets_redeemed: u32,
    pub vips_served: u32,
    pub quick_fixes: u32,
    /// Machines repaired since the first game: by the player, for money or as a quick fix, and
    /// by a technician.
    pub repairs: u32,
    /// Jackpots that the player collected before their time ended.
    pub early_pops: u32,
    pub decor: Decor,
    /// Counts the management orders that a save must record. The cash and the layout have
    /// their own signs of a change.
    pub dirty: u32,
    /// What management orders have to tell the player. The next tick reports it.
    #[data(skip)]
    pub outbox: Vec<Event>,
    pub paths_revision: u32,
    pub undo: Vec<UndoEntry>,
    pub revision: u32,
}

impl Arcade {
    pub const PLOT_SIZE: i32 = 48;
    /// The first lot stands at the front of the plot, in the middle of the street side. The
    /// walk from its door to the street is 9 tiles, and the plot has room to grow to the left,
    /// to the right and to the back.
    pub const START_LAND: (Tile, Tile) = (Tile::new(19, 31), Tile::new(28, 40));
    pub const START_ROOM: (Tile, Tile) = (Tile::new(21, 33), Tile::new(26, 38));
    pub const START_DOOR: Edge = Edge::new(24, 39, Side::North);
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
            crowd: Crowd::new(),
            cash: tuning.starting_cash,
            // An empty arcade reads zero for the first contract of each lane, so the fresh
            // board is what `goals::activate_all` would give.
            board: Board::fresh(),
            level: 1,
            revision: 1,
            paths_revision: 1,
            ..Self::default()
        }
    }
}
