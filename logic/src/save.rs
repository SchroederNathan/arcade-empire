//! The saved game: a small JSON text with a version, written for the host to keep.
//!
//! A save holds the layout, the items, the money, the progress and what a franchise keeps. It
//! leaves out the customers, who arrive again, the staff's positions, and the undo history.
//! Each version of the format has its own record, and `decode` upgrades an old record step by
//! step to the current one.
//!
//! The host keeps the save as one JSON string of at most 16,384 bytes, quotes and escapes
//! counted. Format 5 packs the tiles, the edges and the items into short text for that reason.
use crate::arcade::Arcade;
use crate::catalog::Catalog;
use crate::crowd::Crowd;
use crate::goals::{self, Board, Contract, LANES, PER_CHAPTER, PER_LANE};
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::ledger::{ActiveBoost, LedgerReason};
use crate::objects::Placed;
use crate::objects::MAX_LEVEL;
use crate::perks::{total, Effect, Owned, Perks};
use crate::plot::{Plot, Wall};
use crate::tuning::Tuning;
use exact_game::{json, Data};

pub const VERSION: u32 = 9;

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

/// Save format 5. It holds a plot of 48 by 48 tiles in the host's string: the tiles, the
/// edges and the items are packed text. It replaces the goal step with the contract board.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV5 {
    pub version: u32,
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub satisfaction: f32,
    pub served: u32,
    /// Daily takings at their base value less upkeep and wages, for the last whole minute
    /// before the save. Zero in a save from before the first whole minute.
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    /// The floor styles that `tiles` names by letter: `a` is the first.
    pub floors: Vec<String>,
    /// The tiles row by row: `.` not owned, `_` owned, a letter for floor. A run of equal
    /// tiles is written once with its length before it, as `12a`.
    pub tiles: String,
    /// The interior walls, and the doors: one number in base 36 for each edge, with commas
    /// between. The number is `x + y * 128 + side * 16384`, where side 0 is north and 1 is west.
    pub walls: String,
    pub doors: String,
    /// The item ids that `objects` names by index.
    pub items: Vec<String>,
    /// One record for each placed item, with commas between: `id:packed.uses.takings`, every
    /// number in base 36. `id` is the step from the id of the record before, and a step of 1 is
    /// left out with its colon. `packed` holds, from the lowest bit: 7 bits of item index, 7 of
    /// x, 7 of y, 2 of quarter turns, 3 of price step plus 2, 3 of level less 1, and 10 of the
    /// condition in thousandths.
    pub objects: String,
    pub last_object_id: u32,
    /// The ids of the owned perks, and the level of each in the same order.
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
    /// The contract board: for each lane, the place of its contract, what its metric read when
    /// it became active, and the minutes it has counted. A save without baselines takes them on
    /// the first tick after the load.
    pub goal_ranks: Vec<u32>,
    pub goal_baselines: Vec<i64>,
    pub goal_banked: Vec<u32>,
    /// What guests paid for plays, food and prizes since the first game.
    pub takings: i64,
    pub early_pops: u32,
    pub repairs: u32,
}

/// Format 6 keeps the compact plot intact. A loaner, the VIP clock and a
/// tournament belong to the venue where they started.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV6 {
    pub version: u32,
    pub venue: SaveV5,
    pub loaner: bool,
    pub vip_ticks: u64,
    pub league: crate::league::League,
}

impl From<SaveV5> for SaveV6 {
    fn from(venue: SaveV5) -> Self {
        Self { version: 6, venue, ..Self::default() }
    }
}

/// Format 7 resumes a venue partway through a trading minute. Customers
/// leave on unload, so outstanding jackpots settle once at their base value.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV7 {
    pub version: u32,
    pub venue: SaveV5,
    pub loaner: bool,
    pub vip_ticks: u64,
    pub league: crate::league::League,
    pub fever: crate::hype::HypeState,
    pub pending: i64,
    pub ticks: u32,
    pub gross: i64,
    pub base: i64,
    pub costs: i64,
    pub parts: i64,
}

impl From<SaveV6> for SaveV7 {
    fn from(old: SaveV6) -> Self {
        let fever = crate::hype::HypeState {
            charge: old.venue.hype.min(100) as f32,
            fevers_triggered: old.venue.fevers,
            ..Default::default()
        };
        Self {
            version: 7,
            venue: old.venue,
            loaner: old.loaner,
            vip_ticks: old.vip_ticks,
            league: old.league,
            fever,
            ..Self::default()
        }
    }
}

/// Format 8 keeps the compact layout of format 5. Machine records now end at
/// bit 28. Reading the lower bits works for every older condition, including zero.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV8 {
    pub version: u32,
    pub saved_at_ms: f64,
    pub cash: i64,
    pub level: u32,
    pub xp: f32,
    pub satisfaction: f32,
    pub served: u32,
    pub income_per_minute: i64,
    pub plot_size: i32,
    pub wall_style: String,
    pub floors: Vec<String>,
    pub tiles: String,
    pub walls: String,
    pub doors: String,
    pub items: Vec<String>,
    pub objects: String,
    pub last_object_id: u32,
    pub perks: Vec<String>,
    pub perk_levels: Vec<u32>,
    pub lifetime_earned: i64,
    pub jackpots: u32,
    pub tickets_redeemed: u32,
    pub vips: u32,
    pub combos: Vec<String>,
    pub golden_tokens: u32,
    pub franchise_stars: u32,
    pub stars_awarded: u32,
    pub location: u32,
    pub boosts: Vec<String>,
    pub boost_seconds: Vec<u32>,
    pub cosmetics: Vec<String>,
    pub equipped: String,
    pub entitlements: Vec<String>,
    pub goal_ranks: Vec<u32>,
    pub goal_baselines: Vec<i64>,
    pub goal_banked: Vec<u32>,
    pub takings: i64,
    pub early_pops: u32,
    pub loaner: bool,
    pub vip_ticks: u64,
    pub league: crate::league::League,
    pub fever: crate::hype::HypeState,
    pub pending: i64,
    pub ticks: u32,
    pub gross: i64,
    pub base: i64,
    pub costs: i64,
    pub combo_plays: u32,
}

/// Refund each retired perk once, at the prices paid for its owned levels.
/// Keep the historical prices independent of future changes to the shop.
fn retire_maintenance(venue: &mut SaveV5) {
    const HIRE: [i64; 5] = [800, 1280, 2048, 3277, 5243];
    const UPGRADE: [i64; 5] = [675, 1148, 1951, 3316, 5638];
    let mut technicians = 0;
    let mut parts = 0;
    let mut staff = 0i64;
    let ids = std::mem::take(&mut venue.perks);
    let levels = std::mem::take(&mut venue.perk_levels);
    for (id, level) in ids.into_iter().zip(levels) {
        match id.as_str() {
            "technician" => technicians = technicians.max(level.min(HIRE.len() as u32)),
            "parts" => parts = parts.max(level.min(UPGRADE.len() as u32)),
            _ => {
                if matches!(id.as_str(), "host" | "cleaner" | "cashier" | "manager") {
                    staff += i64::from(level);
                }
                venue.perks.push(id);
                venue.perk_levels.push(level);
            }
        }
    }
    let refund = HIRE[..technicians as usize].iter().sum::<i64>()
        + UPGRADE[..parts as usize].iter().sum::<i64>();
    venue.cash = venue.cash.saturating_add(refund);

    if venue.goal_baselines.len() != LANES || venue.goal_ranks.len() != LANES {
        return;
    }
    // The Operations hire goals need one new employee. A technician who
    // completed the goal still counts, even if the venue now has no staff.
    if matches!(venue.goal_ranks[2], 3 | 8) {
        venue.goal_baselines[2] = venue.goal_baselines[2]
            .saturating_sub(i64::from(technicians))
            .clamp(-1, staff);
    }
    // Credit a partially finished Mastery contract via its baseline. Start the
    // new play counter at zero so this credit cannot spill into later goals.
    let rank = venue.goal_ranks[1];
    let required = match rank {
        4 => 1,
        11 => 3,
        _ => return,
    };
    let done = i64::from(venue.repairs)
        .saturating_sub(venue.goal_baselines[1])
        .clamp(0, required);
    let target = goals::MASTERY[rank as usize].target;
    venue.goal_baselines[1] = -(done * i64::from(target) / required);
}

impl From<SaveV7> for SaveV8 {
    fn from(old: SaveV7) -> Self {
        let mut venue = old.venue;
        retire_maintenance(&mut venue);
        // The partial minute's costs already include the parts paid before
        // saving. Carry the total forward without making another withdrawal.
        Self {
            version: 8,
            saved_at_ms: venue.saved_at_ms,
            cash: venue.cash,
            level: venue.level,
            xp: venue.xp,
            satisfaction: venue.satisfaction,
            served: venue.served,
            income_per_minute: venue.income_per_minute,
            plot_size: venue.plot_size,
            wall_style: venue.wall_style,
            floors: venue.floors,
            tiles: venue.tiles,
            walls: venue.walls,
            doors: venue.doors,
            items: venue.items,
            objects: venue.objects,
            last_object_id: venue.last_object_id,
            perks: venue.perks,
            perk_levels: venue.perk_levels,
            lifetime_earned: venue.lifetime_earned,
            jackpots: venue.jackpots,
            tickets_redeemed: venue.tickets_redeemed,
            vips: venue.vips,
            combos: venue.combos,
            golden_tokens: venue.golden_tokens,
            franchise_stars: venue.franchise_stars,
            stars_awarded: venue.stars_awarded,
            location: venue.location,
            boosts: venue.boosts,
            boost_seconds: venue.boost_seconds,
            cosmetics: venue.cosmetics,
            equipped: venue.equipped,
            entitlements: venue.entitlements,
            goal_ranks: venue.goal_ranks,
            goal_baselines: venue.goal_baselines,
            goal_banked: venue.goal_banked,
            takings: venue.takings,
            early_pops: venue.early_pops,
            loaner: old.loaner,
            vip_ticks: old.vip_ticks,
            league: old.league,
            fever: old.fever,
            pending: old.pending,
            ticks: old.ticks,
            gross: old.gross,
            base: old.base,
            costs: old.costs.max(0),
            combo_plays: 0,
        }
    }
}

/// Format 9 adds the local tour challenge and the honors earned across districts.
/// The compact venue record inside it still has format 8.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct SaveV9 {
    pub version: u32,
    pub venue: SaveV8,
    pub tour: crate::tour::Tour,
}

impl From<SaveV8> for SaveV9 {
    fn from(venue: SaveV8) -> Self {
        Self { version: VERSION, venue, tour: Default::default() }
    }
}

impl std::ops::Deref for SaveV9 {
    type Target = SaveV8;

    fn deref(&self) -> &SaveV8 {
        &self.venue
    }
}

impl std::ops::DerefMut for SaveV9 {
    fn deref_mut(&mut self) -> &mut SaveV8 {
        &mut self.venue
    }
}

pub type Save = SaveV9;

/// The most bytes that `encode` lets a save take in the host's string, quotes and escapes
/// counted. The host refuses a string of more than 16,384 bytes.
pub const MAX_PERSISTED_BYTES: usize = 16_000;

/// The bytes that a save takes as a JSON string: the text, its two quotes, and one more for
/// each quote and backslash in it.
pub fn persisted_bytes(text: &str) -> usize {
    text.len() + 2 + text.bytes().filter(|byte| matches!(byte, b'"' | b'\\')).count()
}

/// The most that a save writes for an item's uses and takings. The cap keeps the size of a save
/// of a full plot inside the host's string.
pub const MAX_SAVED_USES: i64 = 9_999_999;
pub const MAX_SAVED_EARNED: i64 = 99_999_999_999;

impl From<SaveV4> for SaveV5 {
    /// A smaller plot moves into the new one with its street side on the street: centred from
    /// side to side, and against the front. The goal step becomes the chapter that it was in,
    /// for every lane.
    fn from(old: SaveV4) -> Self {
        let size = old.plot_size;
        let marks: Vec<char> = old.tiles.chars().collect();
        let grows = size > 0 && size < Arcade::PLOT_SIZE && marks.len() == (size * size) as usize;
        let (plot_size, dx, dy) = if grows {
            let room = Arcade::PLOT_SIZE - size;
            (Arcade::PLOT_SIZE, room / 2, room)
        } else {
            (size, 0, 0)
        };
        let tiles = if grows {
            let mut moved = vec!['.'; (plot_size * plot_size) as usize];
            for (index, mark) in marks.iter().enumerate() {
                let (x, y) = (index as i32 % size + dx, index as i32 / size + dy);
                moved[(y * plot_size + x) as usize] = *mark;
            }
            tiles_out(moved.into_iter())
        } else {
            tiles_out(marks.into_iter())
        };
        let edges = |numbers: &[i32]| {
            let moved = edges_in(numbers).map(|edge| Edge::new(edge.x + dx, edge.y + dy, edge.side));
            edges_out(moved)
        };
        let objects: Vec<String> = {
            let mut before = 0u32;
            old.objects
                .chunks_exact(OBJECT_FIELDS_V4)
                .enumerate()
                .map(|(index, object)| {
                    let record = Record {
                        id: object[0] as u32,
                        item: object[1].max(0) as u64,
                        x: object[2] + i64::from(dx),
                        y: object[3] + i64::from(dy),
                        turns: object[4],
                        uses: object[6],
                        earned: object[7],
                        price_step: object[8],
                        level: object[9],
                    };
                    let text = record.write(index, before);
                    before = record.id;
                    text
                })
                .collect()
        };
        let rank = match old.goal_step {
            0..=8 => 0,
            9..=18 => PER_CHAPTER,
            19..=27 => 2 * PER_CHAPTER,
            _ => 3 * PER_CHAPTER,
        };
        Self {
            version: 5,
            saved_at_ms: old.saved_at_ms,
            cash: old.cash,
            level: old.level,
            xp: old.xp,
            satisfaction: old.satisfaction,
            served: old.served,
            income_per_minute: old.income_per_minute,
            plot_size,
            wall_style: old.wall_style,
            floors: old.floors,
            tiles,
            walls: edges(&old.walls),
            doors: edges(&old.doors),
            items: old.items,
            objects: objects.join(","),
            last_object_id: old.last_object_id,
            perks: old.perks,
            perk_levels: old.perk_levels,
            lifetime_earned: old.lifetime_earned,
            jackpots: old.jackpots,
            fevers: old.fevers,
            tickets_redeemed: old.tickets_redeemed,
            vips: old.vips,
            fixes: old.fixes,
            hype: old.hype,
            combos: old.combos,
            golden_tokens: old.golden_tokens,
            franchise_stars: old.franchise_stars,
            stars_awarded: old.stars_awarded,
            location: old.location,
            boosts: old.boosts,
            boost_seconds: old.boost_seconds,
            cosmetics: old.cosmetics,
            equipped: old.equipped,
            entitlements: old.entitlements,
            goal_ranks: vec![rank; LANES],
            goal_baselines: Vec::new(),
            goal_banked: Vec::new(),
            takings: old.lifetime_earned,
            early_pops: 0,
            repairs: old.fixes,
        }
    }
}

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

/// The numbers that formats 1 to 4 write for each placed item, format 4 last.
const OBJECT_FIELDS_V4: usize = 10;

/// The edges of formats 1 to 4: `x, y, side` triples.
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

const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

fn base36(mut number: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(DIGITS[(number % 36) as usize]);
        number /= 36;
        if number == 0 {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

fn from_base36(text: &str) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    text.bytes().try_fold(0u64, |number, byte| {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'z' => byte - b'a' + 10,
            _ => return None,
        };
        number.checked_mul(36)?.checked_add(u64::from(digit))
    })
}

/// The tile marks with each run of equal marks written once.
fn tiles_out(marks: impl Iterator<Item = char>) -> String {
    let mut text = String::new();
    let mut run: Option<(char, usize)> = None;
    let flush = |text: &mut String, run: Option<(char, usize)>| {
        if let Some((mark, count)) = run {
            if count > 1 {
                text.push_str(&count.to_string());
            }
            text.push(mark);
        }
    };
    for mark in marks {
        run = match run {
            Some((last, count)) if last == mark => Some((last, count + 1)),
            other => {
                flush(&mut text, other);
                Some((mark, 1))
            }
        };
    }
    flush(&mut text, run);
    text
}

/// The tile marks of a save, one for each tile. `None` when the text holds more than `most`
/// marks or a run without a mark.
fn tiles_in(text: &str, most: usize) -> Option<Vec<char>> {
    let mut marks = Vec::new();
    let mut count: Option<usize> = None;
    for mark in text.chars() {
        if let Some(digit) = mark.to_digit(10) {
            count = Some(count.unwrap_or(0).checked_mul(10)?.checked_add(digit as usize)?);
            continue;
        }
        let run = count.take().unwrap_or(1);
        if run == 0 || marks.len() + run > most {
            return None;
        }
        marks.extend(std::iter::repeat_n(mark, run));
    }
    count.is_none().then_some(marks)
}

fn edges_out(edges: impl Iterator<Item = Edge>) -> String {
    let numbers: Vec<String> = edges
        .map(|edge| {
            let side = u64::from(edge.side == Side::West);
            base36((edge.x as u64 & 0x7f) | ((edge.y as u64 & 0x7f) << 7) | (side << 14))
        })
        .collect();
    numbers.join(",")
}

fn packed_edges(text: &str) -> Option<Vec<Edge>> {
    text.split(',')
        .filter(|number| !number.is_empty())
        .map(|number| {
            let packed = from_base36(number)?;
            let side = if (packed >> 14) & 1 == 1 {
                Side::West
            } else {
                Side::North
            };
            Some(Edge::new((packed & 0x7f) as i32, ((packed >> 7) & 0x7f) as i32, side))
        })
        .collect()
}

/// One placed item as a save holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Record {
    id: u32,
    /// The place of the item's id in the save's `items`.
    item: u64,
    x: i64,
    y: i64,
    turns: i64,
    uses: i64,
    earned: i64,
    price_step: i64,
    level: i64,
}

/// The most item ids that the 7 bits of a record name.
const MOST_ITEM_KINDS: usize = 128;

impl Record {
    /// The record as text. `index` is its place in the save, and `before` the id of the record
    /// before it.
    fn write(&self, index: usize, before: u32) -> String {
        let packed = (self.item & 0x7f)
            | ((self.x.clamp(0, 127) as u64) << 7)
            | ((self.y.clamp(0, 127) as u64) << 14)
            | ((self.turns.rem_euclid(4) as u64) << 21)
            | (((self.price_step + 2).clamp(0, 7) as u64) << 23)
            | (((self.level - 1).clamp(0, 7) as u64) << 26);
        let numbers = format!(
            "{}.{}.{}",
            base36(packed),
            base36(self.uses.clamp(0, MAX_SAVED_USES) as u64),
            base36(self.earned.clamp(0, MAX_SAVED_EARNED) as u64),
        );
        let step = self.id.wrapping_sub(before);
        if index > 0 && step == 1 {
            numbers
        } else {
            format!("{}:{numbers}", base36(u64::from(step)))
        }
    }

    fn read(text: &str, before: u32) -> Option<Self> {
        let (step, numbers) = match text.split_once(':') {
            Some((step, numbers)) => (u32::try_from(from_base36(step)?).ok()?, numbers),
            None => (1, text),
        };
        let mut parts = numbers.split('.');
        let packed = from_base36(parts.next()?)?;
        let uses = from_base36(parts.next()?)?;
        let earned = from_base36(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            id: before.wrapping_add(step),
            item: packed & 0x7f,
            x: ((packed >> 7) & 0x7f) as i64,
            y: ((packed >> 14) & 0x7f) as i64,
            turns: ((packed >> 21) & 0x3) as i64,
            price_step: ((packed >> 23) & 0x7) as i64 - 2,
            level: ((packed >> 26) & 0x7) as i64 + 1,
            uses: i64::try_from(uses).ok()?,
            earned: i64::try_from(earned).ok()?,
        })
    }
}

fn records_in(text: &str) -> Option<Vec<Record>> {
    let mut before = 0;
    text.split(',')
        .filter(|record| !record.is_empty())
        .map(|record| {
            let record = Record::read(record, before)?;
            before = record.id;
            Some(record)
        })
        .collect()
}

/// Writes the arcade as save text. A save that would not fit in the host's string numbers its
/// items again from 1, which is shorter: nothing in a save names an item by its id.
pub fn encode(arcade: &Arcade, saved_at_ms: f64) -> String {
    let text = write(arcade, saved_at_ms, false);
    if persisted_bytes(&text) <= MAX_PERSISTED_BYTES {
        text
    } else {
        write(arcade, saved_at_ms, true)
    }
}

fn write(arcade: &Arcade, saved_at_ms: f64, renumber: bool) -> String {
    let plot = &arcade.plot;
    let mut floors: Vec<String> = Vec::new();
    let marks: Vec<char> = plot
        .tiles()
        .map(|tile| match plot.floor(tile) {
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
        })
        .collect();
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
    let mut objects: Vec<String> = Vec::new();
    let mut before = 0;
    for placed in arcade.objects.iter() {
        let known = items.iter().position(|known| *known == placed.item);
        let index = match known {
            Some(index) => index,
            None if items.len() >= MOST_ITEM_KINDS => continue,
            None => {
                items.push(placed.item.clone());
                items.len() - 1
            }
        };
        let record = Record {
            id: if renumber {
                objects.len() as u32 + 1
            } else {
                placed.id
            },
            item: index as u64,
            x: i64::from(placed.at.x),
            y: i64::from(placed.at.y),
            turns: i64::from(placed.rotation.quarter_turns()),
            uses: i64::from(placed.uses),
            earned: placed.earned,
            price_step: i64::from(placed.price_step),
            level: i64::from(placed.level.clamp(1, MAX_LEVEL)),
        };
        objects.push(record.write(objects.len(), before));
        before = record.id;
    }
    let last_object_id = if renumber {
        objects.len() as u32
    } else {
        arcade.objects.last_id()
    };
    let ledger = &arcade.ledger;
    let board = &arcade.board;
    let lanes = || (0..LANES).map(|lane| board.lane(lane));
    let venue = SaveV8 {
        version: 8,
        saved_at_ms,
        cash: arcade.cash,
        level: arcade.level,
        xp: arcade.xp,
        satisfaction: arcade.crowd.satisfaction,
        served: arcade.crowd.served,
        income_per_minute: ledger.base_income_per_minute,
        plot_size: plot.width(),
        wall_style: plot.wall_style.clone(),
        floors,
        tiles: tiles_out(marks.into_iter()),
        walls: edges_out(interior),
        doors: edges_out(doors),
        items,
        objects: objects.join(","),
        last_object_id,
        perks: arcade.perks.iter().map(|perk| perk.id.clone()).collect(),
        perk_levels: arcade.perks.iter().map(|perk| perk.level).collect(),
        lifetime_earned: ledger.lifetime_earned,
        jackpots: arcade.jackpots,
        tickets_redeemed: arcade.tickets_redeemed,
        vips: arcade.vips_served,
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
        goal_ranks: lanes().map(|lane| lane.rank).collect(),
        // A board that has not taken its baselines saves none, so the next load takes them.
        goal_baselines: if board.unsettled {
            Vec::new()
        } else {
            lanes().map(|lane| lane.baseline).collect()
        },
        goal_banked: if board.unsettled {
            Vec::new()
        } else {
            lanes().map(|lane| lane.banked).collect()
        },
        takings: ledger.lifetime_takings,
        early_pops: arcade.early_pops,
        combo_plays: arcade.combo_plays,
        loaner: arcade.loaner,
        vip_ticks: arcade.crowd.vip_ticks,
        league: arcade.league.clone(),
        fever: arcade.hype.clone(),
        pending: arcade.pops.iter().map(|p| p.amount).sum(),
        ticks: ledger.minute_ticks,
        gross: ledger.minute_operating_income,
        base: ledger.minute_base_income,
        costs: ledger.minute_operating_expense,
    };
    let save = SaveV9 { version: VERSION, venue, tour: arcade.tour };
    json::to_string(&save).unwrap_or_default()
}

/// Reads save text of any known version as the current record.
pub fn decode(text: &str) -> Result<Save, String> {
    let header: Header = json::from_str(text).map_err(|error| format!("not a save: {error}"))?;
    let damaged = |error| format!("a damaged save: {error}");
    let older = match header.version {
        1 => json::from_str::<SaveV1>(text)
            .map(SaveV2::from)
            .map(SaveV3::from)
            .map(SaveV4::from)
            .map(SaveV5::from)
            .map(SaveV6::from)
            .map(SaveV7::from)
            .map_err(damaged),
        2 => json::from_str::<SaveV2>(text)
            .map(SaveV3::from)
            .map(SaveV4::from)
            .map(SaveV5::from)
            .map(SaveV6::from)
            .map(SaveV7::from)
            .map_err(damaged),
        3 => json::from_str::<SaveV3>(text)
            .map(SaveV4::from)
            .map(SaveV5::from)
            .map(SaveV6::from)
            .map(SaveV7::from)
            .map_err(damaged),
        4 => json::from_str::<SaveV4>(text)
            .map(SaveV5::from)
            .map(SaveV6::from)
            .map(SaveV7::from)
            .map_err(damaged),
        5 => json::from_str::<SaveV5>(text).map(SaveV6::from).map(SaveV7::from).map_err(damaged),
        6 => json::from_str::<SaveV6>(text).map(SaveV7::from).map_err(damaged),
        7 => json::from_str::<SaveV7>(text).map_err(damaged),
        8 => return json::from_str::<SaveV8>(text).map(SaveV9::from).map_err(damaged),
        9 => return json::from_str(text).map_err(damaged),
        0 => Err("not a save: it has no version".into()),
        newer => Err(format!(
            "this save is version {newer}, and this game reads up to version {VERSION}"
        )),
    };
    older.map(SaveV8::from).map(SaveV9::from)
}

/// Builds the arcade that a save describes. A style or an item that the catalogue no longer
/// has is replaced or left out, so a save survives a content update.
pub fn restore(save: &Save, catalog: &Catalog, perks: &Perks) -> Result<Arcade, String> {
    if save.venue.version != 8 {
        return Err("The saved venue has an unknown format.".into());
    }
    save.tour.validate(save.location)?;
    let size = save.plot_size;
    let wrong_size = || "the saved plot has the wrong size".to_owned();
    if size != Arcade::PLOT_SIZE {
        return Err(wrong_size());
    }
    let marks = tiles_in(&save.tiles, (size * size) as usize).ok_or_else(wrong_size)?;
    if marks.len() != (size * size) as usize {
        return Err(wrong_size());
    }
    let records = records_in(&save.objects).ok_or("the saved items are damaged")?;
    let damaged_edges = || "the saved walls are damaged".to_owned();
    let walls = packed_edges(&save.walls).ok_or_else(damaged_edges)?;
    let doors = packed_edges(&save.doors).ok_or_else(damaged_edges)?;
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
        .zip(marks)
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
    for edge in walls {
        plot.set_interior_wall(edge, true);
    }
    for edge in doors {
        plot.set_door(edge, true);
    }
    let ranks: Vec<u32> = (0..LANES)
        .map(|lane| save.goal_ranks.get(lane).copied().unwrap_or(0).min(PER_LANE))
        .collect();
    let settled = save.goal_ranks.len() == LANES
        && save.goal_baselines.len() == LANES
        && save.goal_banked.len() == LANES;
    let board = if settled {
        Board {
            lanes: (0..LANES)
                .map(|lane| Contract {
                    rank: ranks[lane],
                    baseline: save.goal_baselines[lane],
                    banked: save.goal_banked[lane],
                })
                .collect(),
            unsettled: false,
        }
    } else {
        Board::at_ranks(&ranks)
    };
    let mut arcade = Arcade {
        plot,
        crowd: Crowd::new(),
        cash: save.cash,
        level: save.level.max(1),
        xp: save.xp,
        board,
        tour: save.tour,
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
    arcade.ledger.lifetime_takings = save.takings.max(0);
    arcade.early_pops = save.early_pops;
    arcade.combo_plays = save.combo_plays;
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
    arcade.hype = save.fever.clone();
    arcade.hype.charge = arcade.hype.charge.clamp(0.0, 100.0);
    arcade.ledger.minute_ticks = save.ticks;
    arcade.ledger.minute_operating_income = save.gross.max(0);
    arcade.ledger.minute_base_income = save.base.max(0);
    arcade.ledger.minute_operating_expense = save.costs.max(0);
    arcade.credit_cash(LedgerReason::Jackpot, save.pending.max(0));
    arcade.tickets_redeemed = save.tickets_redeemed;
    arcade.vips_served = save.vips;
    arcade.discovered_combos.0 = save.combos.iter().cloned().collect();
    arcade.golden_tokens = save.golden_tokens;
    arcade.franchise_stars = save.franchise_stars;
    arcade.stars_awarded = save.stars_awarded;
    arcade.location = save.location;
    arcade.cosmetics = save.cosmetics.clone();
    arcade.equipped = save.equipped.clone();
    for record in records {
        let Some(item) = save.items.get(record.item as usize) else {
            continue;
        };
        let Some(def) = catalog.item(item) else {
            continue;
        };
        let at = Tile::new(record.x as i32, record.y as i32);
        let rotation = Rotation::new(record.turns as u8);
        let fits = def.tiles(at, rotation).all(|tile| {
            arcade.plot.has_floor(tile) && arcade.objects.covering(catalog, tile).is_none()
        });
        if !fits {
            continue;
        }
        arcade.objects.restore(
            Some(Placed {
                id: record.id,
                item: item.clone(),
                at,
                rotation,
                uses: record.uses.clamp(0, i64::from(u32::MAX)) as u32,
                earned: record.earned,
                price_step: record.price_step.clamp(-2, 2) as i32,
                level: (record.level.clamp(1, i64::from(MAX_LEVEL))) as u8,
            }),
            save.last_object_id,
        );
    }
    arcade.objects.set_last_id(save.last_object_id);
    // Older saves did not check walls against item footprints or play sides; open any interior
    // wall that splits a restored item or blocks every play tile of a machine.
    for placed in arcade.objects.iter() {
        let Some(def) = catalog.item(&placed.item) else {
            continue;
        };
        let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
        if body.len() > 1 {
            for a in &body {
                for b in &body {
                    if let Some(edge) = Edge::between(*a, *b) {
                        if arcade.plot.is_interior_wall(edge) {
                            arcade.plot.set_interior_wall(edge, false);
                        }
                    }
                }
            }
        }
        if def.behavior() == Some(crate::catalog::Behavior::Decoration) {
            continue;
        }
        let spots = def.interaction_tiles(placed.at, placed.rotation);
        if spots.iter().any(|spot| arcade.plot.open_to(&body, *spot)) {
            continue;
        }
        for spot in spots {
            if !arcade.plot.has_floor(spot) {
                continue;
            }
            for tile in &body {
                if let Some(edge) = Edge::between(*tile, spot) {
                    if arcade.plot.is_interior_wall(edge) {
                        arcade.plot.set_interior_wall(edge, false);
                    }
                }
            }
        }
    }
    arcade.loaner = save.loaner
        && arcade.objects.iter().any(|item| item.item == crate::build::LOANER_ITEM);
    arcade.crowd.vip_ticks = save.vip_ticks;
    arcade.league = save.league.clone();
    arcade.league.validate()?;
    // An empty venue, a cold start or a loss cannot earn from theoretical capacity.
    let can_trade = arcade.objects.iter().any(|placed| {
        catalog.item(&placed.item).is_some_and(|def| def.revenue_per_use > 0)
    });
    if can_trade {
        arcade.ledger.base_income_per_minute = save.income_per_minute;
        arcade.ledger.last_operating_income = save.income_per_minute.max(0);
    }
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
/// earns nothing. `income_per_minute` is the measured base net of the restored arcade.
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
