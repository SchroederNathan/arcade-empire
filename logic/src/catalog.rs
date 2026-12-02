//! The item catalogue from `items.json`. An item is data: the shop, placement, customers and
//! the scene all read the same record.
use crate::atlas::Atlas;
use crate::grid::{Footprint, Rotation, Tile};
use exact_game::Data;

pub const TABLE: &str = "items.json";

/// What customers do at an item. Each behaviour is shared by many items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    /// A customer pays, plays for the item's duration and gains fun.
    TimedAttraction,
    /// A customer pays for food or a drink.
    FoodService,
    /// A customer trades tickets for a prize.
    PrizeRedemption,
    /// A customer rests for free.
    Seating,
    /// A customer uses the restroom for free.
    Restroom,
    /// Nobody uses the item. It raises the decoration score.
    Decoration,
}

impl Behavior {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "timed_attraction" => Self::TimedAttraction,
            "food_service" => Self::FoodService,
            "prize_redemption" => Self::PrizeRedemption,
            "seating" => Self::Seating,
            "restroom" => Self::Restroom,
            "decoration" => Self::Decoration,
            _ => return None,
        })
    }
}

/// The shop tabs, in display order.
pub const CATEGORIES: [&str; 4] = ["arcade", "food", "service", "decor"];

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub behavior: String,
    /// Tiles along x and y before rotation.
    pub footprint: [i32; 2],
    pub price: u32,
    pub unlock_level: u32,
    pub revenue_per_use: u32,
    pub duration_seconds: f32,
    /// Customers that can use the item at once.
    pub capacity: u32,
    pub appeal: u32,
    /// Where customers stand, in tiles from the north corner before rotation.
    pub interaction_offsets: Vec<[i32; 2]>,
    /// Condition lost per use. Condition runs from 1 to 0.
    pub wear_per_use: f32,
    pub repair_cost: u32,
    pub upkeep_per_minute: u32,
    pub decoration: u32,
    pub gives_fun: f32,
    pub gives_food: f32,
    pub gives_rest: f32,
    /// The atlas folder of the item's frames: `<sprite>/<animation>.<rotation>.<frame>`.
    pub sprite: String,
    pub rotations: u32,
    pub animations: Vec<String>,
    /// Customer interests that the item serves, and the words that combos look for.
    pub tags: Vec<String>,
    /// Tickets that a guest wins with each play.
    pub tickets_per_use: u32,
    /// The colour of the light that the item throws on the floor, as `#rrggbb`. Empty for none.
    pub glow: String,
}

impl ItemDef {
    pub fn behavior(&self) -> Option<Behavior> {
        Behavior::parse(&self.behavior)
    }

    pub fn footprint(&self) -> Footprint {
        Footprint::new(self.footprint[0], self.footprint[1])
    }

    /// The tiles the item covers at a position and rotation.
    pub fn tiles(&self, at: Tile, rotation: Rotation) -> impl Iterator<Item = Tile> {
        self.footprint().tiles(at, rotation)
    }

    /// The tiles where customers stand to use the item.
    pub fn interaction_tiles(&self, at: Tile, rotation: Rotation) -> Vec<Tile> {
        self.interaction_offsets
            .iter()
            .map(|offset| {
                let (dx, dy) = self
                    .footprint()
                    .rotate_offset((offset[0], offset[1]), rotation);
                at.offset(dx, dy)
            })
            .collect()
    }

    /// Whether a guest pays at the item or trades tickets there. Such an item has levels.
    pub fn earns(&self) -> bool {
        matches!(
            self.behavior(),
            Some(Behavior::TimedAttraction | Behavior::FoodService | Behavior::PrizeRedemption)
        )
    }

    /// Whether a combo's word names the item: its id, its category or one of its tags.
    pub fn answers(&self, word: &str) -> bool {
        self.id == word || self.category == word || self.tags.iter().any(|tag| tag == word)
    }

    /// The rotation whose frames draw the item. An item with one drawn rotation always uses it.
    pub fn drawn_rotation(&self, rotation: Rotation) -> u8 {
        if self.rotations >= 4 {
            rotation.quarter_turns()
        } else {
            0
        }
    }
}

/// A floor or wall style.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SurfaceDef {
    pub id: String,
    pub name: String,
    pub price: u32,
    pub unlock_level: u32,
    pub decoration: u32,
    pub sprite: String,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Catalog {
    pub items: Vec<ItemDef>,
    pub floors: Vec<SurfaceDef>,
    pub walls: Vec<SurfaceDef>,
}

const WALL_PARTS: [&str; 10] = [
    "back_n", "back_w", "door_n", "door_w", "arch_n", "arch_w", "curb_s", "curb_e", "gate_s",
    "gate_e",
];

impl Catalog {
    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn floor(&self, id: &str) -> Option<&SurfaceDef> {
        self.floors.iter().find(|floor| floor.id == id)
    }

    pub fn wall(&self, id: &str) -> Option<&SurfaceDef> {
        self.walls.iter().find(|wall| wall.id == id)
    }

    /// Everything wrong with the catalogue, one sentence each. An empty list means that every
    /// system can use every row.
    pub fn problems(&self, atlas: &Atlas) -> Vec<String> {
        let mut problems = Vec::new();
        let mut ids: Vec<&str> = self.items.iter().map(|item| item.id.as_str()).collect();
        ids.sort_unstable();
        for pair in ids.windows(2).filter(|pair| pair[0] == pair[1]) {
            problems.push(format!("{}: two items share this id", pair[0]));
        }
        for item in &self.items {
            let mut wrong = |what: String| problems.push(format!("{}: {what}", item.id));
            let Some(behavior) = item.behavior() else {
                wrong(format!("unknown behavior `{}`", item.behavior));
                continue;
            };
            if !CATEGORIES.contains(&item.category.as_str()) {
                wrong(format!("unknown category `{}`", item.category));
            }
            let [width, depth] = item.footprint;
            if width < 1 || depth < 1 {
                wrong("the footprint needs at least one tile each way".into());
                continue;
            }
            if item.unlock_level < 1 {
                wrong("the unlock level starts at 1".into());
            }
            let used = behavior != Behavior::Decoration;
            if used && (item.interaction_offsets.is_empty() || item.duration_seconds <= 0.0) {
                wrong("an item that customers use needs an interaction tile and a duration".into());
            }
            if used && item.capacity as usize != item.interaction_offsets.len() {
                wrong("the capacity must equal the number of interaction tiles".into());
            }
            if !used && (item.capacity != 0 || !item.interaction_offsets.is_empty()) {
                wrong("a decoration has no capacity and no interaction tiles".into());
            }
            let inside = |o: &[i32; 2]| (0..width).contains(&o[0]) && (0..depth).contains(&o[1]);
            if item.interaction_offsets.iter().any(inside) {
                wrong("an interaction tile lies inside the footprint".into());
            }
            if !(0.0..=1.0).contains(&item.wear_per_use) {
                wrong("wear per use is between 0 and 1".into());
            }
            let hex = item.glow.strip_prefix('#').unwrap_or("x");
            if !item.glow.is_empty()
                && !(hex.len() == 6 && hex.chars().all(|digit| digit.is_ascii_hexdigit()))
            {
                wrong("the glow is empty or a colour such as #52e5ff".into());
            }
            if item.tickets_per_use > 0 && behavior != Behavior::TimedAttraction {
                wrong("only a machine that guests play gives tickets".into());
            }
            if item.rotations != 1 && item.rotations != 4 {
                wrong("rotations is 1 or 4".into());
            }
            if !item.animations.iter().any(|animation| animation == "idle") {
                wrong("the animations must include `idle`".into());
            }
            for rotation in 0..item.rotations.min(4) as u8 {
                let turned = item.footprint().rotated(Rotation::new(rotation));
                let expected = (turned.width + turned.depth) * 32;
                for animation in &item.animations {
                    let frames = atlas.frames(&item.sprite, animation, rotation);
                    if frames.is_empty() {
                        wrong(format!(
                            "the atlas has no frame {}/{animation}.{rotation}.0",
                            item.sprite
                        ));
                    }
                    if let Some(frame) = frames.iter().find(|f| i32::from(f.w) != expected) {
                        wrong(format!(
                            "{} is {} wide, and a {} by {} footprint needs {expected}",
                            frame.name, frame.w, turned.width, turned.depth
                        ));
                    }
                }
                if let Some(idle) = atlas.find(&format!("{}/idle.{rotation}.0", item.sprite)) {
                    let expected_hit = usize::from(idle.h) * 4;
                    if idle.hit.len() != expected_hit {
                        wrong(format!(
                            "{} has {} hit hex chars, expected {expected_hit}",
                            idle.name,
                            idle.hit.len()
                        ));
                    }
                }
            }
        }
        for floor in &self.floors {
            if atlas.find(&floor.sprite).is_none() {
                problems.push(format!(
                    "{}: the atlas has no sprite {}",
                    floor.id, floor.sprite
                ));
            }
        }
        for wall in &self.walls {
            for part in WALL_PARTS {
                if atlas.find(&format!("{}/{part}", wall.sprite)).is_none() {
                    problems.push(format!(
                        "{}: the atlas has no sprite {}/{part}",
                        wall.id, wall.sprite
                    ));
                }
            }
        }
        problems
    }
}
