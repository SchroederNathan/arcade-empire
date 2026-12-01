//! Combos from `combos.json`: named groups of items that pay more when they stand together.
//!
//! A combo lists what it needs. It is active around an item that fills its first need when the
//! other needs are filled by different items within the combo's radius. Distance is counted in
//! tiles between the nearest edges of two footprints, diagonals included: touching items are 1
//! apart.
use crate::catalog::{Catalog, ItemDef};
use crate::grid::Tile;
use crate::objects::Objects;
use exact_game::Data;
use std::collections::BTreeSet;

pub const TABLE: &str = "combos.json";

/// The most that combos add to one machine's takings.
pub const PAY_CAP: f32 = 0.6;
/// What each discovered combo adds to every machine's takings, for good.
pub const PAY_PER_DISCOVERY: f32 = 0.02;
/// The reward for the first time a combo is built.
pub const DISCOVERY_TOKENS: u32 = 2;
pub const DISCOVERY_HYPE: f32 = 25.0;

/// Some items that a combo needs: `count` items that each answer one of the words in `any`. A
/// word is an item id, a category or a tag.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Need {
    pub any: Vec<String>,
    pub count: u32,
}

impl Need {
    pub fn met_by(&self, def: &ItemDef) -> bool {
        self.any.iter().any(|word| def.answers(word))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ComboDef {
    pub id: String,
    pub name: String,
    /// The hint that the player reads before the combo is found.
    pub riddle: String,
    pub radius: i32,
    pub needs: Vec<Need>,
    /// The share of extra takings at each member.
    pub pay: f32,
    /// Added to a member's chance of a jackpot.
    pub jackpot: f32,
    /// Mood added to each play at a member.
    pub mood: f32,
    /// The share of extra value for each ticket at a member prize counter.
    pub ticket_value: f32,
    /// The share of extra Hype for each play at a member.
    pub hype: f32,
    /// The change to the time a play takes at a member: -0.1 is a tenth less.
    pub play_time: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Combos {
    pub combos: Vec<ComboDef>,
}

impl Combos {
    pub fn get(&self, id: &str) -> Option<&ComboDef> {
        self.combos.iter().find(|combo| combo.id == id)
    }

    /// Everything wrong with the table, one sentence each.
    pub fn problems(&self, catalog: &Catalog) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, combo) in self.combos.iter().enumerate() {
            let mut wrong = |what: String| problems.push(format!("{}: {what}", combo.id));
            if self.combos[..index].iter().any(|other| other.id == combo.id) {
                wrong("two combos share this id".into());
            }
            if combo.name.is_empty() || combo.riddle.is_empty() {
                wrong("a combo needs a name and a riddle".into());
            }
            if combo.radius < 1 {
                wrong("the radius is at least 1".into());
            }
            if combo.needs.is_empty() {
                wrong("a combo needs at least one item".into());
            }
            for need in &combo.needs {
                if need.count < 1 {
                    wrong("a need counts at least one item".into());
                }
                for word in &need.any {
                    if !catalog.items.iter().any(|item| item.answers(word)) {
                        wrong(format!("no item answers `{word}`"));
                    }
                }
                let enough = catalog.items.iter().any(|item| need.met_by(item));
                if !enough {
                    wrong("no item fills a need".into());
                }
            }
        }
        problems
    }
}

/// A combo that the layout forms now, with the placed items that it covers.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ActiveCombo {
    pub id: String,
    pub name: String,
    pub members: Vec<u32>,
}

/// What the active combos give one placed item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Bonus {
    pub object: u32,
    pub pay: f32,
    pub jackpot: f32,
    pub mood: f32,
    pub ticket_value: f32,
    pub hype: f32,
    pub play_time: f32,
}

/// The combos of one layout revision.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ComboState {
    /// The layout revision that the combos were found on.
    pub revision: u32,
    pub active: Vec<ActiveCombo>,
    /// One entry for each item in a combo, in id order.
    pub bonuses: Vec<Bonus>,
}

impl ComboState {
    /// What the active combos give an item. All zero for an item in no combo.
    pub fn bonus(&self, object: u32) -> Bonus {
        self.bonuses
            .binary_search_by_key(&object, |bonus| bonus.object)
            .map_or(Bonus::default(), |index| self.bonuses[index])
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.active.iter().any(|combo| combo.id == id)
    }
}

/// The ids of the combos that the player has found. The engine's data format has no set, so
/// the set is written as a sorted list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Discovered(pub BTreeSet<String>);

impl std::ops::Deref for Discovered {
    type Target = BTreeSet<String>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Discovered {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Data for Discovered {
    fn write(&self, w: &mut dyn exact_game::data::Writer) {
        self.0.iter().cloned().collect::<Vec<String>>().write(w);
    }

    fn read(&mut self, r: &mut dyn exact_game::data::Reader) -> Result<(), exact_game::DataError> {
        let mut ids: Vec<String> = Vec::new();
        ids.read(r)?;
        self.0 = ids.into_iter().collect();
        Ok(())
    }
}

/// The tiles between the nearest edges of two footprints, diagonals included.
fn gap(a: &[Tile], b: &[Tile]) -> i32 {
    let mut nearest = i32::MAX;
    for one in a {
        for other in b {
            nearest = nearest.min((one.x - other.x).abs().max((one.y - other.y).abs()));
        }
    }
    nearest
}

/// Gives each need in `slots` a different item from `near`. `taken` marks the items in use.
fn fill(slots: &[&Need], near: &[(u32, &ItemDef)], taken: &mut Vec<bool>) -> bool {
    let Some((need, rest)) = slots.split_first() else {
        return true;
    };
    for index in 0..near.len() {
        if taken[index] || !need.met_by(near[index].1) {
            continue;
        }
        taken[index] = true;
        if fill(rest, near, taken) {
            return true;
        }
        taken[index] = false;
    }
    false
}

/// Finds the combos that a layout forms, and what they give each item. The result depends only
/// on the tables and the placed items, in their order.
pub fn evaluate(defs: &Combos, catalog: &Catalog, objects: &Objects) -> (Vec<ActiveCombo>, Vec<Bonus>) {
    let placed: Vec<(u32, &ItemDef, Vec<Tile>)> = objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            Some((placed.id, def, def.tiles(placed.at, placed.rotation).collect()))
        })
        .collect();
    let mut active = Vec::new();
    let mut bonuses: Vec<Bonus> = Vec::new();
    for combo in &defs.combos {
        let slots: Vec<&Need> = combo
            .needs
            .iter()
            .flat_map(|need| std::iter::repeat_n(need, need.count as usize))
            .collect();
        let Some((first, rest)) = slots.split_first() else {
            continue;
        };
        let mut members: BTreeSet<u32> = BTreeSet::new();
        for (anchor, def, tiles) in &placed {
            if !first.met_by(def) {
                continue;
            }
            let near: Vec<(u32, &ItemDef)> = placed
                .iter()
                .filter(|(id, _, other)| id != anchor && gap(tiles, other) <= combo.radius)
                .map(|(id, def, _)| (*id, *def))
                .collect();
            if !fill(rest, &near, &mut vec![false; near.len()]) {
                continue;
            }
            members.insert(*anchor);
            let covered = near
                .iter()
                .filter(|(_, def)| combo.needs.iter().any(|need| need.met_by(def)));
            members.extend(covered.map(|(id, _)| *id));
        }
        if members.is_empty() {
            continue;
        }
        for member in &members {
            let at = match bonuses.binary_search_by_key(member, |bonus| bonus.object) {
                Ok(at) => at,
                Err(at) => {
                    bonuses.insert(
                        at,
                        Bonus {
                            object: *member,
                            ..Bonus::default()
                        },
                    );
                    at
                }
            };
            let bonus = &mut bonuses[at];
            bonus.pay = (bonus.pay + combo.pay).min(PAY_CAP);
            bonus.jackpot += combo.jackpot;
            bonus.mood += combo.mood;
            bonus.ticket_value += combo.ticket_value;
            bonus.hype += combo.hype;
            bonus.play_time += combo.play_time;
        }
        active.push(ActiveCombo {
            id: combo.id.clone(),
            name: combo.name.clone(),
            members: members.into_iter().collect(),
        });
    }
    (active, bonuses)
}
