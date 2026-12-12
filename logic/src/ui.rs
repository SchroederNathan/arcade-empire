//! What the player is doing: the active tool, the selection, and the messages from the HUD.
use crate::goals::LANES;
use crate::grid::{Edge, Rotation, Side, Tile};
use exact_game::Data;

/// The active tool decides what a tap or a drag on the floor does.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub enum Tool {
    /// A tap selects the item under it.
    #[default]
    Inspect,
    /// A tap places a new item. The tool stays active to place more.
    Place { item: String, rotation: Rotation },
    /// A tap moves the selected item.
    Move { id: u32, rotation: Rotation },
    Floor { style: String },
    /// A drag removes a rectangle of floor.
    Erase,
    Land,
    /// A tap builds or removes the interior wall on the nearest tile edge of `side`, and a
    /// drag builds or removes a straight run of walls.
    Wall { side: Side },
    /// A tap opens or closes a doorway in the nearest wall.
    Door,
}

impl Tool {
    /// The name the HUD knows the tool by.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Inspect => "inspect",
            Self::Place { .. } => "place",
            Self::Move { .. } => "move",
            Self::Floor { .. } => "floor",
            Self::Erase => "erase",
            Self::Land => "land",
            Self::Wall { .. } => "wall",
            Self::Door => "door",
        }
    }

    /// Whether a one-finger drag belongs to the tool. Otherwise it pans the camera.
    pub fn drags(&self) -> bool {
        matches!(
            self,
            Self::Floor { .. } | Self::Erase | Self::Land | Self::Wall { .. }
        )
    }
}

/// A message that the HUD posts to the world.
#[derive(Clone, Debug, PartialEq)]
pub enum HudMessage {
    Inspect,
    ProfitMap,
    Place {
        item: String,
    },
    Floor {
        style: String,
    },
    Erase,
    Land,
    Wall,
    Door,
    WallStyle {
        style: String,
    },
    Rotate,
    ConfirmPlace,
    MoveSelected,
    SellSelected,
    Deselect,
    Undo,
    Repair,
    RepairAll,
    PriceUp,
    PriceDown,
    Hire {
        perk: String,
    },
    Dismiss {
        perk: String,
    },
    /// Claims a contract. Without a lane it is the featured contract.
    ClaimGoal {
        lane: Option<u32>,
    },
    /// Buys the next level of the selected machine.
    UpgradeSelected,
    /// Repairs the selected machine for free when it is close to failing.
    QuickFixSelected,
    /// Spends Golden Tokens on a boost: `income_2x` or `fever_now`.
    UseBoost {
        kind: String,
    },
    EnterTournament,
    FinishTournament,
    SetTheme { id: String },
    Franchise,
    Travel { slot: usize, opening: bool },
    /// Records an entitlement and gives what it holds.
    Grant {
        id: String,
    },
    DismissWelcome,
    ZoomIn,
    ZoomOut,
    Recenter,
    /// Loads a built-in decorated test world (`starter`, `small`, `medium`, `large`).
    Preset {
        name: String,
    },
    ReturnToCareer,
    /// The host has no save. `now_ms` is its clock in milliseconds since 1970.
    Start {
        now_ms: f64,
    },
    /// The host's save text and its clock.
    Load {
        now_ms: f64,
        text: String,
    },
}

impl HudMessage {
    /// Parses `tool place cabinet_retro`, `rotate`, `undo` and the other HUD messages.
    pub fn parse(text: &str) -> Option<Self> {
        if text.starts_with("venue ") || text.starts_with("plan ") {
            return None;
        }
        if let Some(rest) = text.strip_prefix("load ") {
            let (now, save) = rest.split_once(' ')?;
            return Some(Self::Load {
                now_ms: now.parse().ok()?,
                text: save.to_owned(),
            });
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        Some(match words.as_slice() {
            ["tool", "inspect"] => Self::Inspect,
            ["profit", "map"] => Self::ProfitMap,
            ["tool", "place", item] => Self::Place {
                item: (*item).to_owned(),
            },
            ["tool", "floor", style] => Self::Floor {
                style: (*style).to_owned(),
            },
            ["tool", "erase"] => Self::Erase,
            ["tool", "land"] => Self::Land,
            ["tool", "wall"] => Self::Wall,
            ["tool", "door"] => Self::Door,
            ["wallstyle", style] => Self::WallStyle {
                style: (*style).to_owned(),
            },
            ["rotate"] => Self::Rotate,
            ["confirm"] => Self::ConfirmPlace,
            ["move"] => Self::MoveSelected,
            ["sell"] => Self::SellSelected,
            ["deselect"] => Self::Deselect,
            ["undo"] => Self::Undo,
            ["repair"] => Self::Repair,
            ["repair", "all"] => Self::RepairAll,
            ["price", "up"] => Self::PriceUp,
            ["price", "down"] => Self::PriceDown,
            ["hire", perk] => Self::Hire {
                perk: (*perk).to_owned(),
            },
            ["dismiss", "welcome"] => Self::DismissWelcome,
            ["dismiss", perk] => Self::Dismiss {
                perk: (*perk).to_owned(),
            },
            ["claim", "goal"] => Self::ClaimGoal { lane: None },
            ["claim", "goal", lane] => Self::ClaimGoal {
                lane: Some(lane.parse().ok().filter(|lane| (*lane as usize) < LANES)?),
            },
            ["upgrade"] => Self::UpgradeSelected,
            ["quickfix"] => Self::QuickFixSelected,
            ["boost", kind] => Self::UseBoost {
                kind: (*kind).to_owned(),
            },
            ["tournament", "enter"] => Self::EnterTournament,
            ["tournament", "finish"] => Self::FinishTournament,
            ["theme", id] => Self::SetTheme { id: (*id).to_owned() },
            ["franchise"] => Self::Franchise,
            ["branch", mode @ ("visit" | "open"), slot] => Self::Travel {
                slot: slot.parse().ok()?,
                opening: *mode == "open",
            },
            ["grant", id] => Self::Grant {
                id: (*id).to_owned(),
            },
            ["zoom", "in"] => Self::ZoomIn,
            ["zoom", "out"] => Self::ZoomOut,
            ["recenter"] => Self::Recenter,
            ["preset", name] => Self::Preset {
                name: (*name).to_owned(),
            },
            ["return", "career"] => Self::ReturnToCareer,
            ["start", now] => Self::Start {
                now_ms: now.parse().ok()?,
            },
            _ => return None,
        })
    }
}

/// The money that an absence earned, for the welcome-back panel.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Welcome {
    pub show: bool,
    pub away_minutes: u32,
    pub earned: i64,
    pub tip: String,
}

/// The banners that celebrate a level, a combo and a gain. A banner shows until its tick, and
/// its count rises by one each time, so that the HUD can start an animation again.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Cheer {
    pub level_up_seq: u32,
    pub level_up_to: u32,
    pub level_up_unlocks: String,
    pub level_up_until_tick: u64,
    pub combo_seq: u32,
    pub combo_name: String,
    pub combo_bonus: String,
    pub combo_until_tick: u64,
    /// The last money that came in at once.
    pub gain: i64,
    pub gain_seq: u32,
    pub welcome: Welcome,
}

/// Ticks that a celebration banner shows: 3.5 seconds.
pub const BANNER_TICKS: u64 = 210;

impl Cheer {
    pub fn level_up(&mut self, level: u32, unlocks: String, tick: u64) {
        self.level_up_seq += 1;
        self.level_up_to = level;
        self.level_up_unlocks = unlocks;
        self.level_up_until_tick = tick + BANNER_TICKS;
    }

    pub fn combo(&mut self, name: String, bonus: String, tick: u64) {
        self.combo_seq += 1;
        self.combo_name = name;
        self.combo_bonus = bonus;
        self.combo_until_tick = tick + BANNER_TICKS;
    }

    pub fn gained(&mut self, amount: i64) {
        if amount > 0 {
            self.gain = amount;
            self.gain_seq += 1;
        }
    }

    pub fn level_up_shown(&self, tick: u64) -> bool {
        self.level_up_seq > 0 && tick < self.level_up_until_tick
    }

    pub fn combo_shown(&self, tick: u64) -> bool {
        self.combo_seq > 0 && tick < self.combo_until_tick
    }

    /// The counts without the banners. A loaded save keeps them, so that a count never falls.
    pub fn counts_only(&self) -> Self {
        Self {
            level_up_seq: self.level_up_seq,
            combo_seq: self.combo_seq,
            gain_seq: self.gain_seq,
            ..Self::default()
        }
    }
}

/// Whether the arcade takes the item preview. The answer costs two searches of the floor, so
/// it is kept until the layout, the tool, the tile or the money for it changes.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct GhostMemo {
    pub known: bool,
    pub revision: u32,
    pub tool: Tool,
    pub hover: Tile,
    pub affordable: bool,
    pub allowed: bool,
    pub preview: Option<crate::combos::Preview>,
}

/// What the wall tool would do to the edges under the pointer, kept until the layout or the
/// edges change.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct WallMemo {
    pub known: bool,
    pub revision: u32,
    /// The edges that the pointer asks for.
    pub asked: Vec<Edge>,
    /// Whether the tool builds the walls or removes them.
    pub present: bool,
    /// The edges that change. Empty when the arcade refuses.
    pub edges: Vec<Edge>,
    /// The doorway that keeps the new room open.
    pub door: Option<Edge>,
    /// Why the arcade refuses, or empty.
    pub refusal: String,
}

/// The player's tool, selection and pointer, and the last thing the game told them.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Ui {
    pub heatmap: bool,
    pub tool: Tool,
    /// The id of the selected item, or 0.
    pub selected: u32,
    /// The tile under the pointer or the last tap, when there is one.
    pub hover: Tile,
    pub hovering: bool,
    /// The floor point under the pointer or the last tap, in tile units. The wall tool reads
    /// it, because an edge is finer than a tile.
    pub hover_point: [f32; 2],
    /// The corners of the rectangle a drag tool covers so far.
    pub drag_from: Tile,
    pub drag_to: Tile,
    /// The floor points where the drag began and where it is now.
    pub drag_start: [f32; 2],
    pub drag_end: [f32; 2],
    pub dragging: bool,
    pub ghost_dragging: bool,
    /// The floor point that holds a carried preview, less the preview's tile. A tall item
    /// that is lifted by its top keeps its place under the finger.
    pub grab: [f32; 2],
    pub ghost: GhostMemo,
    pub wall: WallMemo,
    pub toast: String,
    pub toast_tick: u64,
    pub cheer: Cheer,
}

pub const TOAST_SECONDS: u64 = 3;

impl Ui {
    pub fn showing_heatmap(&self) -> bool {
        self.heatmap && self.tool == Tool::Inspect
    }

    pub fn say(&mut self, text: impl Into<String>, tick: u64) {
        self.toast = text.into();
        self.toast_tick = tick;
    }
}
