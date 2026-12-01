//! The saved game: a small JSON text with a version, written for the host to keep.
//!
//! A save holds the layout, the items, the money, the progress and what a franchise keeps. It
//! leaves out the customers, who arrive again, the staff's positions, and the undo history. Each version of the format has its own record, and
//! `decode` upgrades an old record step by step to the current one.
use crate::arcade::Arcade;
use crate::catalog::Catalog;
use crate::crowd::Crowd;
use crate::ledger::{ActiveBoost, LedgerReason};
use crate::objects::MAX_LEVEL;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::objects::Placed;
use crate::perks::{total, Effect, Owned, Perks};
use crate::plot::{Plot, Wall};
use crate::tuning::Tuning;
use exact_game::{json, Data};

pub const VERSION: u32 = 4;

/// The only field that every version of the save shares.
#[derive(Clone, Debug, Default, PartialEq, Data)]
struct Header {
    version: u32,
}

/// Save format 1.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV1 {
    pub version: u32,
    /// The host's clock at the save, in milliseconds since 1970.
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub satisfaction: f32,
    pub served: u32,
    /// Takings less upkeep in the last whole minute before the save.
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    /// The floor styles that `tiles` names by letter: `a` is the first.
    pub floors: Vec<String>,
    /// One character for each tile, row by row: `.` not owned, `_` owned, a letter for floor.
    pub tiles: String,
    /// Interior walls as `x, y, side` triples. Side 0 is north and 1 is west.
    pub walls: Vec<i32>,
    pub doors: Vec<i32>,
    /// The item ids that `objects` names by index.
    pub items: Vec<String>,
    /// Eight numbers for each placed item: id, item index, x, y, quarter turns, condition in
    /// thousandths, uses, takings.
    pub objects: Vec<i64>,
    pub last_object_id: u32,
}

/// Save format 2. It adds each item's price step and the owned staff and upgrades.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV2 {
    pub version: u32,
    /// The host's clock at the save, in milliseconds since 1970.
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub satisfaction: f32,
    pub served: u32,
    /// Takings less upkeep in the last whole minute before the save.
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    /// The floor styles that `tiles` names by letter: `a` is the first.
    pub floors: Vec<String>,
    /// One character for each tile, row by row: `.` not owned, `_` owned, a letter for floor.
    pub tiles: String,
    /// Interior walls as `x, y, side` triples. Side 0 is north and 1 is west.
    pub walls: Vec<i32>,
    pub doors: Vec<i32>,
    /// The item ids that `objects` names by index.
    pub items: Vec<String>,
    /// Nine numbers for each placed item: id, item index, x, y, quarter turns, condition in
    /// thousandths, uses, takings, price step.
    pub objects: Vec<i64>,
    pub last_object_id: u32,
    /// The ids of the owned perks, and the level of each in the same order.
    pub perks: Vec<String>,
    pub perk_levels: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV3 {
    pub version: u32,
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub goal_step: u32,
    pub satisfaction: f32,
    pub served: u32,
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    pub floors: Vec<String>,
    pub tiles: String,
    pub walls: Vec<i32>,
    pub doors: Vec<i32>,
    pub items: Vec<String>,
    pub objects: Vec<i64>,
    pub last_object_id: u32,
    pub perks: Vec<String>,
    pub perk_levels: Vec<u32>,
}

/// Save format 4. It adds each machine's level, the base income rate, and what a franchise
/// keeps: the lifetime earnings, the found combos, the Golden Tokens, the stars, the boosts,
/// the looks and the entitlements.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV4 {
    pub version: u32,
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub goal_step: u32,
    pub satisfaction: f32,
    pub served: u32,
    /// Daily takings at their base value less upkeep and wages, for the last whole minute
    /// before the save. Zero in a save from before the first whole minute.
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    pub floors: Vec<String>,
    pub tiles: String,
    pub walls: Vec<i32>,
    pub doors: Vec<i32>,
    pub items: Vec<String>,
    /// Ten numbers for each placed item: id, item index, x, y, quarter turns, condition in
    /// thousandths, uses, takings, price step, level.
    pub objects: Vec<i64>,
    pub last_object_id: u32,
    pub perks: Vec<String>,
    pub perk_levels: Vec<u32>,
    pub lifetime_earned: i64,
    pub jackpots: u32,
    pub fevers: u32,
    pub tickets_redeemed: u32,
    pub vips: u32,
    pub fixes: u32,
    /// The Hype meter, from 0 to 100.
    pub hype: u32,
    /// The ids of the found combos.
    pub combos: Vec<String>,
    pub golden_tokens: u32,
    pub franchise_stars: u32,
    pub stars_awarded: u32,
    pub location: u32,
    /// The running boosts, and the seconds each still runs in the same order.
    pub boosts: Vec<String>,
    pub boost_seconds: Vec<u32>,
    pub cosmetics: Vec<String>,
    pub equipped: String,
    pub entitlements: Vec<String>,
}

/// The newest save format.
pub type Save = SaveV4;

/// The most that a save writes for an item's uses and takings. The cap keeps the size of a save
/// of a full plot inside the host's string.
pub const MAX_SAVED_USES: i64 = 9_999_999;
pub const MAX_SAVED_EARNED: i64 = 99_999_999_999;

impl From<SaveV3> for SaveV4 {
    fn from(old: SaveV3) -> Self {
        Self {
            version: 4,
            saved_at_ms: old.saved_at_ms,
            cash: old.cash,
            level: old.level,
            xp: old.xp,
            goal_step: old.goal_step,
            satisfaction: old.satisfaction,
            served: old.served,
            income_per_minute: old.income_per_minute,
            plot_size: old.plot_size,
            wall_style: old.wall_style,
            floors: old.floors,
            tiles: old.tiles,
            walls: old.walls,
            doors: old.doors,
            items: old.items,
            objects: old
                .objects
                .chunks_exact(9)
                .flat_map(|object| object.iter().copied().chain([1]))
                .collect(),
            last_object_id: old.last_object_id,
            perks: old.perks,
            perk_levels: old.perk_levels,
            ..Self::default()
        }
    }
}

impl From<SaveV2> for SaveV3 {
    fn from(old: SaveV2) -> Self {
        Self {
            version: 3,
            saved_at_ms: old.saved_at_ms,
            cash: old.cash,
            level: old.level,
            xp: old.xp,
            goal_step: 0,
            satisfaction: old.satisfaction,
            served: old.served,
            income_per_minute: old.income_per_minute,
            plot_size: old.plot_size,
            wall_style: old.wall_style,
            floors: old.floors,
            tiles: old.tiles,
            walls: old.walls,
            doors: old.doors,
            items: old.items,
            objects: old.objects,
            last_object_id: old.last_object_id,
            perks: old.perks,
            perk_levels: old.perk_levels,
        }
    }
}

impl From<SaveV1> for SaveV2 {
    fn from(old: SaveV1) -> Self {
        Self {
            version: 2,
            saved_at_ms: old.saved_at_ms,
            cash: old.cash,
            level: old.level,
            xp: old.xp,
            satisfaction: old.satisfaction,
            served: old.served,
            income_per_minute: old.income_per_minute,
            plot_size: old.plot_size,
            wall_style: old.wall_style,
            floors: old.floors,
            tiles: old.tiles,
            walls: old.walls,
            doors: old.doors,
            items: old.items,
            objects: old
                .objects
                .chunks_exact(8)
                .flat_map(|object| object.iter().copied().chain([0]))
                .collect(),
            last_object_id: old.last_object_id,
            perks: Vec::new(),
            perk_levels: Vec::new(),
        }
    }
}

pub const OBJECT_FIELDS: usize = 10;

fn edges_out(edges: impl Iterator<Item = Edge>) -> Vec<i32> {
    edges
        .flat_map(|edge| [edge.x, edge.y, i32::from(edge.side == Side::West)])
        .collect()
}

fn edges_in(numbers: &[i32]) -> impl Iterator<Item = Edge> + '_ {
    numbers.chunks_exact(3).map(|edge| {
        let side = if edge[2] == 1 {
            Side::West
        } else {
            Side::North
        };
        Edge::new(edge[0], edge[1], side)
    })
}

/// Writes the arcade as save text.
pub fn encode(arcade: &Arcade, saved_at_ms: f64) -> String {
    let plot = &arcade.plot;
    let mut floors: Vec<String> = Vec::new();
    let mut tiles = String::new();
    for tile in plot.tiles() {
        tiles.push(match plot.floor(tile) {
            Some(style) => {
                let index = floors
                    .iter()
                    .position(|known| known == style)
                    .unwrap_or_else(|| {
                        floors.push(style.to_owned());
                        floors.len() - 1
                    });
                (b'a' + index as u8) as char
            }
            None if plot.is_owned(tile) => '_',
            None => '.',
        });
    }
    let walls = plot.walls();
    let interior = walls
        .iter()
        .filter(|(_, wall, _)| *wall == Wall::Interior)
        .map(|(edge, _, _)| *edge);
    let doors = walls
        .iter()
        .filter(|(_, _, door)| *door)
        .map(|(edge, _, _)| *edge);
    let mut items: Vec<String> = Vec::new();
    let mut objects = Vec::new();
    for placed in arcade.objects.iter() {
        let index = items
            .iter()
            .position(|known| *known == placed.item)
            .unwrap_or_else(|| {
                items.push(placed.item.clone());
                items.len() - 1
            });
        objects.extend([
            i64::from(placed.id),
            index as i64,
            i64::from(placed.at.x),
            i64::from(placed.at.y),
            i64::from(placed.rotation.quarter_turns()),
            (placed.condition * 1000.0).round() as i64,
            i64::from(placed.uses).min(MAX_SAVED_USES),
            placed.earned.clamp(0, MAX_SAVED_EARNED),
            i64::from(placed.price_step),
            i64::from(placed.level.clamp(1, MAX_LEVEL)),
        ]);
    }
    let ledger = &arcade.ledger;
    let save = SaveV4 {
        version: VERSION,
        saved_at_ms,
        cash: arcade.cash,
        level: arcade.level,
        xp: arcade.xp,
        goal_step: arcade.goal_step,
        satisfaction: arcade.crowd.satisfaction,
        served: arcade.crowd.served,
        income_per_minute: ledger.base_income_per_minute,
        plot_size: plot.width(),
        wall_style: plot.wall_style.clone(),
        floors,
        tiles,
        walls: edges_out(interior),
        doors: edges_out(doors),
        items,
        objects,
        last_object_id: arcade
            .objects
            .iter()
            .map(|placed| placed.id)
            .max()
            .unwrap_or(0),
        perks: arcade.perks.iter().map(|perk| perk.id.clone()).collect(),
        perk_levels: arcade.perks.iter().map(|perk| perk.level).collect(),
        lifetime_earned: ledger.lifetime_earned,
        jackpots: arcade.jackpots,
        fevers: arcade.hype.fevers_triggered,
        tickets_redeemed: arcade.tickets_redeemed,
        vips: arcade.vips_served,
        fixes: arcade.quick_fixes,
        hype: arcade.hype.charge.round().clamp(0.0, 100.0) as u32,
        combos: arcade.discovered_combos.iter().cloned().collect(),
        golden_tokens: arcade.golden_tokens,
        franchise_stars: arcade.franchise_stars,
        stars_awarded: arcade.stars_awarded,
        location: arcade.location,
        boosts: ledger.boosts.iter().map(|boost| boost.kind.clone()).collect(),
        boost_seconds: ledger
            .boosts
            .iter()
            .map(|boost| boost.remaining_seconds)
            .collect(),
        cosmetics: arcade.cosmetics.clone(),
        equipped: arcade.equipped.clone(),
        entitlements: ledger.entitlements.clone(),
    };
    json::to_string(&save).unwrap_or_default()
}

/// Reads save text of any known version as the current record.
pub fn decode(text: &str) -> Result<Save, String> {
    let header: Header = json::from_str(text).map_err(|error| format!("not a save: {error}"))?;
    let damaged = |error| format!("a damaged save: {error}");
    match header.version {
        1 => json::from_str::<SaveV1>(text)
            .map(SaveV2::from)
            .map(SaveV3::from)
            .map(SaveV4::from)
            .map_err(damaged),
        2 => json::from_str::<SaveV2>(text)
            .map(SaveV3::from)
            .map(SaveV4::from)
            .map_err(damaged),
        3 => json::from_str::<SaveV3>(text)
            .map(SaveV4::from)
            .map_err(damaged),
        4 => json::from_str(text).map_err(damaged),
        0 => Err("not a save: it has no version".into()),
        newer => Err(format!(
            "this save is version {newer}, and this game reads up to version {VERSION}"
        )),
    }
}

/// Builds the arcade that a save describes. A style or an item that the catalogue no longer
/// has is replaced or left out, so a save survives a content update.
pub fn restore(save: &Save, catalog: &Catalog, perks: &Perks) -> Result<Arcade, String> {
    let size = save.plot_size;
    if size != Arcade::PLOT_SIZE || save.tiles.chars().count() != (size * size) as usize {
        return Err("the saved plot has the wrong size".into());
    }
    if save.objects.len() % OBJECT_FIELDS != 0 {
        return Err("the saved items are incomplete".into());
    }
    let wall_style = if catalog.wall(&save.wall_style).is_some() {
        save.wall_style.clone()
    } else {
        catalog
            .walls
            .first()
            .map(|wall| wall.id.clone())
            .unwrap_or_default()
    };
    let fallback = catalog
        .floors
        .first()
        .map(|floor| floor.id.as_str())
        .unwrap_or(Arcade::START_FLOOR);
    let mut plot = Plot::new(size, size, &wall_style);
    for (tile, mark) in plot
        .tiles()
        .collect::<Vec<Tile>>()
        .into_iter()
        .zip(save.tiles.chars())
    {
        match mark {
            '.' => {}
            '_' => plot.own(tile),
            letter => {
                let style = save
                    .floors
                    .get((letter as usize).wrapping_sub('a' as usize))
                    .map(String::as_str)
                    .filter(|style| catalog.floor(style).is_some())
                    .unwrap_or(fallback);
                plot.own(tile);
                plot.set_floor(tile, Some(style));
            }
        }
    }
    for edge in edges_in(&save.walls) {
        plot.set_interior_wall(edge, true);
    }
    for edge in edges_in(&save.doors) {
        plot.set_door(edge, true);
    }
    let mut arcade = Arcade {
        plot,
        crowd: Crowd::new(),
        cash: save.cash,
        level: save.level.max(1),
        xp: save.xp,
        goal_step: save.goal_step.min(crate::goals::GOALS.len() as u32),
        revision: 1,
        paths_revision: 1,
        ..Arcade::default()
    };
    arcade.perks = save
        .perks
        .iter()
        .zip(&save.perk_levels)
        .filter_map(|(id, level)| {
            let def = perks.get(id)?;
            Some(Owned {
                id: id.clone(),
                level: (*level).min(def.max_level),
            })
        })
        .collect();
    arcade.crowd.satisfaction = save.satisfaction.clamp(0.0, 100.0);
    arcade.crowd.served = save.served;
    arcade.ledger.lifetime_earned = save.lifetime_earned.max(0);
    arcade.ledger.entitlements = save.entitlements.clone();
    arcade.ledger.boosts = save
        .boosts
        .iter()
        .zip(&save.boost_seconds)
        .filter(|(_, seconds)| **seconds > 0)
        .map(|(kind, seconds)| ActiveBoost {
            kind: kind.clone(),
            remaining_seconds: *seconds,
        })
        .collect();
    arcade.jackpots = save.jackpots;
    arcade.hype.fevers_triggered = save.fevers;
    arcade.hype.charge = (save.hype as f32).clamp(0.0, 100.0);
    arcade.tickets_redeemed = save.tickets_redeemed;
    arcade.vips_served = save.vips;
    arcade.quick_fixes = save.fixes;
    arcade.discovered_combos.0 = save.combos.iter().cloned().collect();
    arcade.golden_tokens = save.golden_tokens;
    arcade.franchise_stars = save.franchise_stars;
    arcade.stars_awarded = save.stars_awarded;
    arcade.location = save.location;
    arcade.cosmetics = save.cosmetics.clone();
    arcade.equipped = save.equipped.clone();
    let mut kept = Vec::new();
    for object in save.objects.chunks_exact(OBJECT_FIELDS) {
        let Some(item) = save.items.get(object[1] as usize) else {
            continue;
        };
        let Some(def) = catalog.item(item) else {
            continue;
        };
        let at = Tile::new(object[2] as i32, object[3] as i32);
        let rotation = Rotation::new(object[4] as u8);
        let fits = def.tiles(at, rotation).all(|tile| {
            arcade.plot.has_floor(tile) && arcade.objects.covering(catalog, tile).is_none()
        });
        if !fits {
            continue;
        }
        kept.push(Placed {
            id: object[0] as u32,
            item: item.clone(),
            at,
            rotation,
            condition: (object[5] as f32 / 1000.0).clamp(0.0, 1.0),
            uses: object[6] as u32,
            earned: object[7],
            price_step: object[8] as i32,
            level: (object[9].clamp(1, i64::from(MAX_LEVEL))) as u8,
        });
        arcade
            .objects
            .restore(kept.last().cloned(), save.last_object_id);
    }
    // A save from before the first whole minute, or from an older format with a loss, has no
    // rate to pay an absence with. The rate that the placed items would earn stands in.
    arcade.ledger.base_income_per_minute = if save.income_per_minute > 0 {
        save.income_per_minute
    } else {
        arcade.estimated_income_per_minute(catalog, perks).max(0)
    };
    arcade.ledger.last_operating_income = arcade.ledger.base_income_per_minute;
    arcade.ledger.settling_minutes = 2;
    Ok(arcade)
}

/// What an absence earned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Away {
    pub seconds: f64,
    pub earned: i64,
}

/// The money for the time between a save and now: a share of an income rate, for at most the
/// capped time. Staff and upgrades raise the share and the cap. A clock that ran backwards
/// earns nothing. `income_per_minute` is the restored arcade's base rate, which a Fever, a
/// hire or a repair never changes.
pub fn away(
    save: &Save,
    income_per_minute: i64,
    now_ms: f64,
    tuning: &Tuning,
    perks: &Perks,
    owned: &[Owned],
) -> Away {
    let seconds = ((now_ms - save.saved_at_ms) / 1000.0).max(0.0);
    let hours = tuning.offline_cap_hours + total(perks, owned, Effect::OfflineHours);
    let rate = (tuning.offline_rate + total(perks, owned, Effect::OfflineRate)).min(1.0);
    // The table's shares are decimal fractions. Rounding drops the noise that 32-bit floats add,
    // so 0.5 + 0.4 pays 90 percent and not a dollar less.
    let rate = (f64::from(rate) * 1e4).round() / 1e4;
    let paid = seconds.min(f64::from(hours) * 3600.0);
    let per_second = income_per_minute.max(0) as f64 / 60.0;
    Away {
        seconds,
        earned: (paid * per_second * rate + 1e-6).floor() as i64,
    }
}

/// Settles an absence on a restored arcade: pays what it earned, and runs the timed boosts for
/// the time away.
pub fn welcome_back(
    arcade: &mut Arcade,
    save: &Save,
    now_ms: f64,
    tuning: &Tuning,
    perks: &Perks,
) -> Away {
    let rate = arcade.ledger.base_income_per_minute;
    let gone = away(save, rate, now_ms, tuning, perks, &arcade.perks);
    arcade.credit_cash(LedgerReason::Offline, gone.earned);
    arcade.ledger.elapse(gone.seconds as u64);
    gone
}
