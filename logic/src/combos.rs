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

pub const PAY_CAP: f32 = 0.6;
pub const PAY_PER_DISCOVERY: f32 = 0.02;
pub const DISCOVERY_TOKENS: u32 = 2;
pub const DISCOVERY_HYPE: f32 = 25.0;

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
    pub riddle: String,
    pub radius: i32,
    pub needs: Vec<Need>,
    pub pay: f32,
    pub jackpot: f32,
    pub mood: f32,
    pub ticket_value: f32,
    pub hype: f32,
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

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ComboState {
    pub revision: u32,
    pub active: Vec<ActiveCombo>,
    pub bonuses: Vec<Bonus>,
    pub hints: Vec<String>,
    /// Games beside the equipped theme's matching decor, sorted by id.
    pub themed: Vec<u32>,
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

fn gap(a: &[Tile], b: &[Tile]) -> i32 {
    let mut nearest = i32::MAX;
    for one in a {
        for other in b {
            nearest = nearest.min((one.x - other.x).abs().max((one.y - other.y).abs()));
        }
    }
    nearest
}

fn fill(slots: &[&Need], pool: &[&ItemDef], taken: &mut [bool]) -> bool {
    let Some((need, rest)) = slots.split_first() else {
        return true;
    };
    for index in 0..pool.len() {
        if taken[index] || !need.met_by(pool[index]) {
            continue;
        }
        taken[index] = true;
        if fill(rest, pool, taken) {
            return true;
        }
        taken[index] = false;
    }
    false
}

fn open_needs(combo: &ComboDef, placed: &[(u32, &ItemDef, Vec<Tile>)]) -> Vec<bool> {
    let mut open = vec![false; combo.needs.len()];
    let slots: Vec<(usize, &Need)> = combo
        .needs
        .iter()
        .enumerate()
        .flat_map(|(index, need)| std::iter::repeat_n((index, need), need.count as usize))
        .collect();
    if slots.len() < 2 {
        return open;
    }
    let relevant: Vec<&(u32, &ItemDef, Vec<Tile>)> = placed
        .iter()
        .filter(|(_, def, _)| combo.needs.iter().any(|need| need.met_by(def)))
        .collect();
    let without = |skip: usize| -> Vec<&Need> {
        slots
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != skip)
            .map(|(_, (_, need))| *need)
            .collect()
    };
    for at in 0..relevant.len() {
        let (_, pivot, tiles) = relevant[at];
        let near: Vec<&ItemDef> = relevant
            .iter()
            .enumerate()
            .filter(|(other, entry)| *other != at && gap(tiles, &entry.2) <= combo.radius)
            .map(|(_, entry)| entry.1)
            .collect();
        let mut with_pivot = near.clone();
        with_pivot.push(pivot);
        if !open[0] && fill(&without(0), &with_pivot, &mut vec![false; with_pivot.len()]) {
            open[0] = true;
        }
        if !slots[0].1.met_by(pivot) {
            continue;
        }
        for skip in 1..slots.len() {
            let need = slots[skip].0;
            if open[need] {
                continue;
            }
            let mut rest = without(skip);
            rest.remove(0);
            if fill(&rest, &near, &mut vec![false; near.len()]) {
                open[need] = true;
            }
        }
    }
    open
}

pub fn hints(
    defs: &Combos,
    catalog: &Catalog,
    objects: &Objects,
    active: &[ActiveCombo],
) -> Vec<String> {
    let placed: Vec<(u32, &ItemDef, Vec<Tile>)> = objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            Some((placed.id, def, def.tiles(placed.at, placed.rotation).collect()))
        })
        .collect();
    if placed.is_empty() {
        return Vec::new();
    }
    let inactive: Vec<(&ComboDef, Vec<bool>)> = defs
        .combos
        .iter()
        .filter(|combo| !active.iter().any(|found| found.id == combo.id))
        .map(|combo| (combo, open_needs(combo, &placed)))
        .filter(|(_, open)| open.contains(&true))
        .collect();
    catalog
        .items
        .iter()
        .filter(|item| {
            inactive.iter().any(|(combo, open)| {
                combo
                    .needs
                    .iter()
                    .zip(open)
                    .any(|(need, open)| *open && need.met_by(item))
            })
        })
        .map(|item| item.id.clone())
        .collect()
}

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
            let defs: Vec<&ItemDef> = near.iter().map(|(_, def)| *def).collect();
            if !fill(rest, &defs, &mut vec![false; defs.len()]) {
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

/// Membership changes matter even if a second group keeps the same combo active.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Preview {
    pub gains: Vec<String>,
    pub losses: Vec<String>,
    pub gained: Vec<u32>,
    pub lost: Vec<u32>,
}

impl Preview {
    pub fn between(before: &[ActiveCombo], after: &[ActiveCombo]) -> Self {
        fn added(old: &[ActiveCombo], new: &[ActiveCombo]) -> (Vec<String>, Vec<u32>) {
            let mut ids = Vec::new();
            let mut members = BTreeSet::new();
            for combo in new {
                let prior = old.iter().find(|c| c.id == combo.id);
                let mut changed = false;
                for member in &combo.members {
                    if !prior.is_some_and(|c| c.members.binary_search(member).is_ok()) {
                        members.insert(*member);
                        changed = true;
                    }
                }
                if changed {
                    ids.push(combo.id.clone());
                }
            }
            (ids, members.into_iter().collect())
        }
        let (gains, gained) = added(before, after);
        let (losses, lost) = added(after, before);
        Self { gains, losses, gained, lost }
    }
}
