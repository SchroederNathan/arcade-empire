use crate::arcade::Arcade;
use crate::build::LOANER_ITEM;
use crate::catalog::{Behavior, Catalog, ItemDef};
use crate::combos::{self, ComboDef, Combos, PAY_PER_DISCOVERY};
use crate::franchise::PAY_PER_STAR;
use crate::goals::{self, BoardHud, GoalHud};
use crate::grid::Tile;
use crate::hype::FEVER_PAY;
use crate::ledger::INCOME_2X;
use crate::manage::QUICK_FIX_BELOW;
use crate::objects::{Placed, MACHINE_LEVELS, MAX_LEVEL};
use crate::perks::{level_of, wages, Perks};
use crate::play;
use crate::themes::THEMES;
use crate::tuning::Tuning;
use crate::ui::{Tool, Ui, TOAST_SECONDS};
use exact_game::Data;
use std::borrow::Cow;

/// One thing the player can buy: an item, a floor style or a wall style.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ShopRow {
    pub id: String,
    pub name: String,
    /// `arcade`, `food`, `service`, `decor`, `floor` or `wall`.
    pub category: String,
    pub detail: String,
    pub price: u32,
    pub level: u32,
    pub locked: bool,
    pub affordable: bool,
    /// The row's tool is active, or the wall style is in use.
    pub active: bool,
    /// One more of this item, in the right place, completes a combo that is not active now.
    pub combo_hint: bool,
}

/// The selected item. `id` is 0 when nothing is selected.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Selected {
    pub id: u32,
    pub item_id: String,
    pub name: String,
    /// Percent, 0 to 100.
    pub condition: u32,
    pub uses: u32,
    pub earned: i64,
    pub sell_price: i64,
    /// What one use costs a customer now.
    pub price: i64,
    pub price_step: i32,
    pub price_effect: String,
    pub performance: crate::insights::Performance,
    pub waiting: u32,
    /// What a full repair costs now. It is 0 when the item is as new.
    pub repair_cost: i64,
    pub broken: bool,
    /// The machine's level from 1 to `max_level`. Both are 0 for an item without levels.
    pub level: u32,
    pub max_level: u32,
    /// What the machine takes in a minute with half of its places in use, now and at the next
    /// level.
    pub income_per_min: i64,
    pub next_income_per_min: i64,
    /// The price of the next level, or 0 when there is none.
    pub upgrade_cost: i64,
    pub affordable_upgrade: bool,
    /// `broken`, `worn`, `running` or `idle`.
    pub status: String,
    /// A free quick fix is on offer.
    pub quick_fix: bool,
    /// The active combos that the machine is part of, such as `Retro Row +20%`.
    pub synergies: Vec<String>,
}

/// One combo for the combo book.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ComboRow {
    pub id: String,
    pub name: String,
    pub riddle: String,
    pub recipe: String,
    pub bonus: String,
    pub discovered: bool,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ThemeRow {
    pub id: String,
    pub name: String,
    pub accent: String,
    pub description: String,
    pub cost: u32,
    pub requirement: String,
    pub owned: bool,
    pub active: bool,
    pub available: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct FeverHud {
    /// Percent, 0 to 100.
    pub charge: u32,
    pub active: bool,
    pub seconds_left: u32,
    /// What a Fever multiplies takings by.
    pub mult: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct WelcomeHud {
    pub show: bool,
    pub away_minutes: u32,
    pub earned: i64,
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct FranchiseHud {
    pub unlocked: bool,
    /// The number of the present location, from 1.
    pub location: u32,
    pub stars: u32,
    /// The stars that a franchise would pay now.
    pub pending_stars: u32,
    /// The percent that the stars add to all takings, now and after a franchise.
    pub bonus_pct: u32,
    pub next_bonus_pct: u32,
    pub lifetime: i64,
}

/// One staff role or upgrade.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct PerkRow {
    pub id: String,
    pub name: String,
    /// `staff` or `upgrade`.
    pub kind: String,
    pub description: String,
    pub level: u32,
    pub max_level: u32,
    /// The price of the next level, or 0 at the top level.
    pub price: i64,
    /// What the next person of a staff role draws each minute, or the last person at the top.
    pub wage: u32,
    pub unlock_level: u32,
    pub locked: bool,
    pub affordable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Hud {
    pub branches: Vec<crate::empire::Branch>,
    pub plan: crate::blueprint::PlanHud,
    pub league: crate::league::LeagueHud,
    pub testing: bool,
    pub cash: i64,
    /// Takings less upkeep, per hour, at the last whole minute's rate.
    pub income: i64,
    pub customers: u32,
    /// Percent, 0 to 100.
    pub satisfaction: u32,
    pub level: u32,
    pub xp: u32,
    pub xp_next: u32,
    pub tool: String,
    pub active_name: String,
    pub active_price: i64,
    pub ghost_ok: bool,
    pub preview_gains: String,
    pub preview_losses: String,
    pub heatmap: bool,
    pub queue_status: String,
    pub guest_feedback: String,
    pub drag_label: String,
    pub drag_ok: bool,
    pub can_undo: bool,
    pub land_price: i64,
    pub toast: String,
    pub selected: Selected,
    /// The featured contract: the first that can be claimed, else the nearest to its target.
    pub goal: GoalHud,
    /// The contract of every lane, and the chapter.
    pub board: BoardHud,
    pub shop: Vec<ShopRow>,
    pub perks: Vec<PerkRow>,
    /// Numbers for the Manage panel.
    pub items: u32,
    pub floor_tiles: u32,
    pub owned_tiles: u32,
    pub served: u32,
    pub upkeep: i64,
    pub wages: i64,
    pub repair_all: i64,
    pub has_worn: bool,
    pub golden_tokens: u32,
    pub fever: FeverHud,
    pub boost_2x_left: u32,
    pub gain: i64,
    pub gain_seq: u32,
    pub level_up_seq: u32,
    pub level_up_to: u32,
    pub level_up_unlocks: String,
    pub level_up_show: bool,
    pub combo_seq: u32,
    pub combo_name: String,
    pub combo_bonus: String,
    pub combo_show: bool,
    pub combos_found: u32,
    pub combos_bonus_pct: u32,
    pub combos_total: u32,
    pub combos_active: u32,
    pub combos: Vec<ComboRow>,
    pub themes: Vec<ThemeRow>,
    pub theme_name: String,
    pub theme_games: u32,
    pub franchise: FranchiseHud,
    pub welcome: WelcomeHud,
    pub active_pops: u32,
}

fn percent(share: f32) -> i32 {
    (share * 100.0).round() as i32
}

/// What a combo gives its members, such as `+25% pay · +1% jackpot`.
pub fn bonus_text(combo: &ComboDef) -> String {
    let mut parts = Vec::new();
    if combo.pay != 0.0 {
        parts.push(format!("{:+}% pay", percent(combo.pay)));
    }
    if combo.jackpot != 0.0 {
        parts.push(format!("{:+}% jackpot", percent(combo.jackpot)));
    }
    if combo.mood != 0.0 {
        parts.push(format!("{:+} mood", combo.mood.round() as i32));
    }
    if combo.ticket_value != 0.0 {
        parts.push(format!("{:+}% ticket value", percent(combo.ticket_value)));
    }
    if combo.hype != 0.0 {
        parts.push(format!("{:+}% Hype", percent(combo.hype)));
    }
    if combo.play_time != 0.0 {
        parts.push(format!("{:+}% play time", percent(combo.play_time)));
    }
    parts.join(" · ")
}

/// The names of the items, staff, districts and themes unlocked by a level.
pub fn unlocks_at(catalog: &Catalog, perks: &Perks, level: u32) -> String {
    let items = catalog.items.iter().map(|item| (item.unlock_level, &item.name));
    let floors = catalog.floors.iter().map(|floor| (floor.unlock_level, &floor.name));
    let walls = catalog.walls.iter().map(|wall| (wall.unlock_level, &wall.name));
    let staff = perks.perks.iter().map(|perk| (perk.unlock_level, &perk.name));
    let names: Vec<&str> = items
        .chain(floors)
        .chain(walls)
        .chain(staff)
        .filter(|(unlock, _)| *unlock == level)
        .map(|(_, name)| name.as_str())
        .chain(crate::league::TIERS.iter().filter(|t| t.0 == level).map(|t| t.1))
        .chain(crate::empire::DISTRICTS.iter()
            .filter(|(_, unlock, _)| *unlock == level && level > 1)
            .map(|(name, _, _)| *name))
        .chain(THEMES.iter().filter(|theme| theme.level == level).map(|theme| theme.name))
        .collect();
    names.join(", ")
}

fn repairable(def: &ItemDef, placed: &Placed) -> bool {
    placed.condition < 1.0 && (def.repair_cost > 0 || def.wear_per_use > 0.0)
}

/// One thing the player can do next, for the welcome-back panel.
pub fn welcome_tip(arcade: &Arcade, catalog: &Catalog, perks: &Perks) -> String {
    let machines = || {
        arcade
            .objects
            .iter()
            .filter_map(|placed| Some((placed, catalog.item(&placed.item)?)))
            .filter(|(placed, def)| def.earns() && repairable(def, placed))
    };
    let hired = |id: &str| level_of(&arcade.perks, id) > 0;
    let open = |id: &str| {
        perks
            .get(id)
            .is_some_and(|perk| perk.unlock_level <= arcade.level)
    };
    if machines().any(|(placed, _)| placed.condition <= 0.0) {
        "A machine broke down. Tap it to repair it for free.".into()
    } else if machines().any(|(placed, _)| placed.condition < QUICK_FIX_BELOW) {
        "A machine is worn. Tap it for a free quick fix and a tip.".into()
    } else if open("technician") && !hired("technician") {
        "Hire a technician to keep the machines running while you are away.".into()
    } else if open("manager") && !hired("manager") {
        "Hire a manager to earn more while you are away.".into()
    } else if arcade.objects.is_empty() {
        "Place a machine to bring in guests.".into()
    } else {
        "Upgrade your busiest machine to earn more every minute.".into()
    }
}

fn income_per_minute(arcade: &Arcade, def: &ItemDef, placed: &Placed, price_now: i64, level: u8) -> i64 {
    if placed.condition <= 0.0 || def.duration_seconds <= 0.0 {
        return 0;
    }
    let now = placed.stats();
    let then = MACHINE_LEVELS[usize::from(level.clamp(1, MAX_LEVEL)) - 1];
    let duration = def.duration_seconds * arcade.theme_duration_mult(placed.id);
    let plays = 60.0 / duration * then.speed * def.capacity as f32;
    (0.5 * plays * price_now as f32 * then.pay / now.pay).round() as i64
}

fn item_detail(def: &ItemDef, tuning: &Tuning) -> String {
    match def.behavior() {
        Some(Behavior::PrizeRedemption) => format!("${:.2}/ticket", tuning.ticket_value),
        Some(Behavior::TimedAttraction) => {
            if def.capacity > 1 {
                format!("${}/play · {}P", def.revenue_per_use, def.capacity)
            } else {
                format!("${}/play", def.revenue_per_use)
            }
        }
        Some(Behavior::FoodService) => {
            format!("${} · +{} food", def.revenue_per_use, def.gives_food as u32)
        }
        Some(Behavior::Seating | Behavior::Restroom) => {
            format!("+{} rest", def.gives_rest as u32)
        }
        Some(Behavior::Decoration) => format!("+{} decor", def.decoration),
        None => String::new(),
    }
}

fn price_effect(def: &ItemDef, placed: &Placed) -> String {
    if def.revenue_per_use == 0 {
        return String::new();
    }
    let attraction = def.behavior() == Some(Behavior::TimedAttraction);
    match (attraction, placed.price_step) {
        (true, 0) => "Higher prices lower interest and mood".into(),
        (false, 0) => "Higher prices lower mood".into(),
        (true, _) => format!(
            "{:+}% interest · {:+} mood",
            percent(placed.price_desire() - 1.0),
            placed.price_mood() as i32
        ),
        (false, _) => format!("{:+} mood", placed.price_mood() as i32),
    }
}

fn recipe(combo: &ComboDef, catalog: &Catalog) -> String {
    let parts: Vec<String> = combo.needs.iter().map(|need| {
        let names = if need.any == ["arcade"] {
            "any arcade machine".to_owned()
        } else {
            catalog.items.iter()
                .filter(|item| need.met_by(item))
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        };
        format!("{}× {names}", need.count)
    }).collect();
    format!("{} · Radius {} tiles", parts.join(" + "), combo.radius)
}

fn guest_feedback(feedback: crate::insights::Reactions) -> String {
    let labels: Vec<_> = [
        (feedback.happy, "left happy"),
        (feedback.hungry, "left hungry"),
        (feedback.tired, "left tired"),
        (feedback.no_prizes, "wanted prizes"),
        (feedback.no_plays, "left without playing"),
        (feedback.lost_patience, "gave up waiting"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, label)| format!("{count} {label}"))
    .collect();
    if labels.is_empty() {
        "No feedback yet".to_owned()
    } else {
        labels.join(" · ")
    }
}

fn preview_text(ids: &[String], combos: &Combos, show_bonus: bool) -> String {
    ids.iter().filter_map(|id| combos.get(id)).map(|combo| {
        if show_bonus {
            format!("{} · {}", combo.name, bonus_text(combo))
        } else {
            combo.name.clone()
        }
    }).collect::<Vec<_>>().join(", ")
}

fn drag_summary(arcade: &Arcade, ui: &Ui, catalog: &Catalog, tuning: &Tuning) -> (String, bool) {
    if !ui.dragging {
        return (String::new(), true);
    }
    match &ui.tool {
        Tool::Land => match arcade.land_rect_quote(tuning, ui.drag_from, ui.drag_to) {
            Ok((tiles, price)) => {
                let n = tiles.len();
                let word = if n == 1 { "tile" } else { "tiles" };
                (format!("+{n} land {word} · ${price}"), price <= arcade.cash)
            }
            Err(refusal) => (refusal.message(), false),
        },
        Tool::Floor { style } => {
            match arcade.expand_floor_quote(catalog, tuning, ui.drag_from, ui.drag_to, style) {
                Ok(q) => {
                    let cost = q.total_cost();
                    let label = if q.land_tiles.is_empty() {
                        let f = q.floor_tiles.len();
                        let word = if f == 1 { "tile" } else { "tiles" };
                        format!("+{f} floor {word} · ${cost}")
                    } else {
                        format!(
                            "+{} floor, +{} land · ${cost}",
                            q.floor_tiles.len(),
                            q.land_tiles.len()
                        )
                    };
                    (label, cost <= arcade.cash)
                }
                Err(refusal) => (refusal.message(), false),
            }
        }
        Tool::Erase => {
            let count = Tile::rectangle(ui.drag_from, ui.drag_to)
                .filter(|tile| arcade.plot.has_floor(*tile))
                .count();
            let word = if count == 1 { "tile" } else { "tiles" };
            (format!("Remove {count} floor {word}"), count > 0)
        }
        Tool::Wall { .. } => match play::wall_preview(arcade, ui, catalog) {
            Some(plan) if plan.refusal.is_empty() => {
                let count = plan.edges.len();
                let word = if count == 1 { "wall" } else { "walls" };
                let label = match (plan.present, plan.door) {
                    (false, _) => format!("Remove {count} {word}"),
                    (true, Some(_)) => format!("{count} {word} + door"),
                    (true, None) => format!("{count} {word}"),
                };
                (label, true)
            }
            Some(plan) => (plan.refusal.clone(), false),
            None => (String::new(), true),
        },
        _ => (String::new(), true),
    }
}

pub fn snapshot(
    arcade: &Arcade,
    ui: &Ui,
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
    tick: u64,
    hz: u32,
) -> Hud {
    let hints: Cow<'_, [String]> = if arcade.combos.revision == arcade.revision {
        Cow::Borrowed(&arcade.combos.hints)
    } else {
        Cow::Owned(combos::hints(
            combos,
            catalog,
            &arcade.objects,
            &arcade.combos.active,
        ))
    };
    let row = |id: &str,
               name: &str,
               category: &str,
               detail: String,
               price: u32,
               level: u32,
               active: bool| ShopRow {
        id: id.to_owned(),
        name: name.to_owned(),
        category: category.to_owned(),
        detail,
        price,
        level,
        locked: level > arcade.level,
        affordable: i64::from(price) <= arcade.cash,
        active,
        combo_hint: level <= arcade.level && hints.iter().any(|hinted| hinted == id),
    };
    let placing = |id: &str| matches!(&ui.tool, Tool::Place { item, .. } if item == id);
    let flooring = |id: &str| matches!(&ui.tool, Tool::Floor { style } if style == id);
    let mut shop: Vec<ShopRow> = catalog
        .items
        .iter()
        .map(|item| {
            let price = arcade.offer_price(catalog, item);
            row(
                &item.id,
                &item.name,
                &item.category,
                if item.id == LOANER_ITEM && price == 0 {
                    "Loaner · No resale".to_owned()
                } else {
                    item_detail(item, tuning)
                },
                price.clamp(0, i64::from(u32::MAX)) as u32,
                item.unlock_level,
                placing(&item.id),
            )
        })
        .collect();
    shop.extend(catalog.floors.iter().map(|floor| {
        row(
            &floor.id,
            &floor.name,
            "floor",
            if floor.decoration > 0 {
                format!("+{} decor", floor.decoration)
            } else {
                "Base floor".to_owned()
            },
            arcade.next_floor_price(floor),
            floor.unlock_level,
            flooring(&floor.id),
        )
    }));
    shop.extend(catalog.walls.iter().map(|wall| {
        row(
            &wall.id,
            &wall.name,
            "wall",
            if wall.decoration > 0 {
                format!("+{} decor", wall.decoration)
            } else {
                "Classic".to_owned()
            },
            wall.price,
            wall.unlock_level,
            arcade.plot.wall_style == wall.id,
        )
    }));
    let lines = arcade.crowd.queue_lengths();
    let queue_status = lines.iter()
        .max_by_key(|(_, count)| **count)
        .and_then(|(id, count)| {
            let def = catalog.item(&arcade.objects.get(*id)?.item)?;
            let status = if *count >= tuning.max_queue { "Full line" } else { "Longest line" };
            Some(format!("{status} · {} · {count} waiting", def.name))
        })
        .unwrap_or_else(|| "No lines right now".to_owned());
    let selected = arcade
        .objects
        .get(ui.selected)
        .and_then(|placed| Some((placed, catalog.item(&placed.item)?)))
        .map(|(placed, def)| {
            let price = arcade.price_of(catalog, perks, placed.id);
            let level = placed.level.clamp(1, MAX_LEVEL);
            let upgrade_cost = arcade.upgrade_price(catalog, placed.id).unwrap_or(0);
            let status = if placed.condition <= 0.0 {
                "broken"
            } else if placed.condition < QUICK_FIX_BELOW {
                "worn"
            } else if arcade.crowd.in_use(placed.id) {
                "running"
            } else {
                "idle"
            };
            let mut synergies: Vec<String> = arcade
                .combos
                .active
                .iter()
                .filter(|combo| combo.members.contains(&placed.id))
                .map(|combo| match combos.get(&combo.id) {
                    Some(def) if def.pay != 0.0 => {
                        format!("{} {:+}%", combo.name, percent(def.pay))
                    }
                    Some(def) => format!("{} {}", combo.name, bonus_text(def)),
                    None => combo.name.clone(),
                })
                .collect();
            if let Some(theme) = arcade.theme().filter(|_| {
                placed.condition > 0.0 && arcade.theme_perk(placed.id).is_some()
            }) {
                synergies.push(theme.name.to_owned());
            }
            Selected {
                id: placed.id,
                item_id: def.id.clone(),
                name: if arcade.is_loaner(placed.id) {
                    format!("{} · Loaner", def.name)
                } else {
                    def.name.clone()
                },
                condition: (placed.condition * 100.0).round() as u32,
                uses: placed.uses,
                earned: placed.earned,
                sell_price: arcade.sell_value(catalog, tuning, placed.id),
                price,
                price_step: placed.price_step,
                price_effect: price_effect(def, placed),
                performance: arcade.insights.performance(placed.id),
                waiting: lines.get(&placed.id).copied().unwrap_or(0),
                repair_cost: arcade.repair_cost(catalog, placed.id),
                broken: placed.condition <= 0.0,
                level: if def.earns() { u32::from(level) } else { 0 },
                max_level: if def.earns() { u32::from(MAX_LEVEL) } else { 0 },
                income_per_min: income_per_minute(arcade, def, placed, price, level),
                next_income_per_min: if def.earns() {
                    income_per_minute(arcade, def, placed, price, (level + 1).min(MAX_LEVEL))
                } else {
                    0
                },
                upgrade_cost,
                affordable_upgrade: upgrade_cost > 0 && upgrade_cost <= arcade.cash,
                status: status.to_owned(),
                quick_fix: placed.condition < QUICK_FIX_BELOW && repairable(def, placed),
                synergies,
            }
        })
        .unwrap_or_default();
    let (active_name, active_price) = match &ui.tool {
        Tool::Place { item, .. } => catalog
            .item(item)
            .map(|def| {
                let price = arcade.offer_price(catalog, def);
                let name = if def.id == LOANER_ITEM && price == 0 {
                    "Retro loaner".to_owned()
                } else {
                    def.name.clone()
                };
                (name, price)
            })
            .unwrap_or_default(),
        Tool::Move { id, .. } => arcade
            .objects
            .get(*id)
            .and_then(|p| catalog.item(&p.item))
            .map(|def| (def.name.clone(), 0))
            .unwrap_or_default(),
        Tool::Floor { style } => catalog
            .floor(style)
            .map(|floor| (floor.name.clone(), i64::from(arcade.next_floor_price(floor))))
            .unwrap_or_default(),
        Tool::Land => ("Expand Land".to_owned(), arcade.land_price(tuning)),
        Tool::Erase => ("Remove Floor".to_owned(), 0),
        Tool::Wall { .. } => ("Interior Wall".to_owned(), 0),
        Tool::Door => ("Doorway".to_owned(), 0),
        Tool::Inspect => (String::new(), 0),
    };
    let ghost_ok = play::ghost(arcade, ui, catalog).is_some_and(|g| g.allowed);
    let preview = ui.ghost.preview.as_ref().filter(|_| ghost_ok);
    let (drag_label, drag_ok) = drag_summary(arcade, ui, catalog, tuning);
    let toast_shown = !ui.toast.is_empty() && tick < ui.toast_tick + TOAST_SECONDS * u64::from(hz);
    let cheer = &ui.cheer;
    let star_bonus = |stars: u32| percent(PAY_PER_STAR * stars as f32).max(0) as u32;
    let pending_stars = arcade.stars_available();
    Hud {
        branches: Vec::new(),
        plan: crate::blueprint::PlanHud::default(),
        league: arcade.league.hud(arcade.level),
        testing: false,
        cash: arcade.cash,
        income: (arcade.ledger.last_operating_income - arcade.ledger.last_operating_expense) * 60,
        customers: arcade.guests_here() as u32,
        satisfaction: arcade.crowd.satisfaction.round() as u32,
        level: arcade.level,
        xp: arcade.xp.floor() as u32,
        xp_next: arcade.xp_needed(tuning).ceil() as u32,
        tool: ui.tool.name().to_owned(),
        active_name,
        active_price,
        ghost_ok,
        preview_gains: preview.map(|p| preview_text(&p.gains, combos, true)).unwrap_or_default(),
        preview_losses: preview.map(|p| preview_text(&p.losses, combos, false)).unwrap_or_default(),
        heatmap: ui.showing_heatmap(),
        queue_status,
        guest_feedback: guest_feedback(arcade.insights.feedback),
        drag_label,
        drag_ok,
        can_undo: !arcade.undo.is_empty(),
        land_price: arcade.land_price(tuning),
        toast: if toast_shown {
            ui.toast.clone()
        } else {
            String::new()
        },
        selected,
        goal: goals::current(arcade, catalog, perks),
        board: goals::board_hud(arcade, catalog, perks),
        shop,
        perks: perks
            .perks
            .iter()
            .map(|perk| {
                let price = arcade.perk_price(perks, &perk.id).unwrap_or(0);
                PerkRow {
                    id: perk.id.clone(),
                    name: perk.name.clone(),
                    kind: perk.kind.clone(),
                    description: perk.description.clone(),
                    level: level_of(&arcade.perks, &perk.id),
                    max_level: perk.max_level,
                    price,
                    wage: perk.wage_of(level_of(&arcade.perks, &perk.id).min(perk.max_level.saturating_sub(1))) as u32,
                    unlock_level: perk.unlock_level,
                    locked: perk.unlock_level > arcade.level,
                    affordable: price <= arcade.cash,
                }
            })
            .collect(),
        items: arcade.objects.len() as u32,
        floor_tiles: arcade.plot.floor_count() as u32,
        owned_tiles: arcade.plot.owned_count() as u32,
        served: arcade.crowd.served,
        upkeep: arcade.upkeep_per_minute(catalog),
        wages: wages(perks, &arcade.perks),
        repair_all: arcade
            .objects
            .iter()
            .map(|placed| arcade.repair_cost(catalog, placed.id))
            .sum(),
        has_worn: arcade
            .objects
            .iter()
            .any(|placed| arcade.worn(catalog, placed.id)),
        golden_tokens: arcade.golden_tokens,
        fever: FeverHud {
            charge: arcade.hype.charge.round().clamp(0.0, 100.0) as u32,
            active: arcade.hype.in_fever(),
            seconds_left: arcade.hype.fever_ticks.div_ceil(hz.max(1)),
            mult: FEVER_PAY,
        },
        boost_2x_left: arcade.ledger.boost_seconds(INCOME_2X),
        gain: cheer.gain,
        gain_seq: cheer.gain_seq,
        level_up_seq: cheer.level_up_seq,
        level_up_to: cheer.level_up_to,
        level_up_unlocks: cheer.level_up_unlocks.clone(),
        level_up_show: cheer.level_up_shown(tick),
        combo_seq: cheer.combo_seq,
        combo_name: cheer.combo_name.clone(),
        combo_bonus: cheer.combo_bonus.clone(),
        combo_show: cheer.combo_shown(tick),
        combos_found: arcade.discovered_combos.len() as u32,
        combos_bonus_pct: (arcade.discovered_combos.len() as f32 * PAY_PER_DISCOVERY * 100.0)
            .round() as u32,
        combos_total: combos.combos.len() as u32,
        combos_active: arcade.combos.active.len() as u32,
        combos: combos
            .combos
            .iter()
            .map(|combo| ComboRow {
                id: combo.id.clone(),
                name: combo.name.clone(),
                riddle: combo.riddle.clone(),
                recipe: if arcade.discovered_combos.contains(&combo.id) {
                    recipe(combo, catalog)
                } else {
                    String::new()
                },
                bonus: bonus_text(combo),
                discovered: arcade.discovered_combos.contains(&combo.id),
                active: arcade.combos.is_active(&combo.id),
            })
            .collect(),
        theme_name: arcade.theme().map_or("Original", |theme| theme.name).to_owned(),
        theme_games: arcade.working_theme_games() as u32,
        themes: THEMES
            .iter()
            .map(|theme| {
                let owned = arcade.owns_theme(theme);
                let mut needs = Vec::new();
                if !owned && arcade.level < theme.level {
                    needs.push(format!("LV {}", theme.level));
                }
                if !owned && !arcade.discovered_combos.contains(theme.discovery) {
                    if let Some(combo) = combos.get(theme.discovery) {
                        needs.push(format!("Discover {}", combo.name));
                    }
                }
                ThemeRow {
                    id: theme.id.to_owned(),
                    name: theme.name.to_owned(),
                    accent: theme.accent.to_owned(),
                    description: theme.description.to_owned(),
                    cost: theme.cost,
                    owned,
                    active: owned && arcade.equipped == theme.id,
                    available: owned || (needs.is_empty() && arcade.golden_tokens >= theme.cost),
                    requirement: needs.join(" · "),
                }
            })
            .collect(),
        franchise: FranchiseHud {
            unlocked: arcade.franchise_unlocked(),
            location: crate::empire::district(arcade.location) as u32 + 1,
            stars: arcade.franchise_stars,
            pending_stars,
            bonus_pct: star_bonus(arcade.franchise_stars),
            next_bonus_pct: star_bonus(arcade.franchise_stars + pending_stars),
            lifetime: arcade.ledger.lifetime_earned,
        },
        welcome: WelcomeHud {
            show: cheer.welcome.show,
            away_minutes: cheer.welcome.away_minutes,
            earned: cheer.welcome.earned,
            tip: cheer.welcome.tip.clone(),
        },
        active_pops: arcade.pops.len() as u32,
    }
}
