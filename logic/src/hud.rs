//! The record that the world publishes to the Contract HUD.
use crate::arcade::Arcade;
use crate::catalog::{Behavior, Catalog, ItemDef};
use crate::goals::{self, GoalHud};
use crate::grid::Tile;
use crate::perks::{level_of, wages, Perks};
use crate::play;
use crate::tuning::Tuning;
use crate::ui::{Tool, Ui, TOAST_SECONDS};
use exact_game::Data;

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
    /// What a full repair costs now. It is 0 when the item is as new.
    pub repair_cost: i64,
    pub broken: bool,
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
    pub wage: u32,
    pub unlock_level: u32,
    pub locked: bool,
    pub affordable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Hud {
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
    pub drag_label: String,
    pub drag_ok: bool,
    pub can_undo: bool,
    pub land_price: i64,
    pub toast: String,
    pub selected: Selected,
    pub goal: GoalHud,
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
}

fn item_detail(def: &ItemDef) -> String {
    match def.behavior() {
        Some(Behavior::TimedAttraction | Behavior::PrizeRedemption) => {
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
        _ => (String::new(), true),
    }
}

pub fn snapshot(
    arcade: &Arcade,
    ui: &Ui,
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    tick: u64,
    hz: u32,
) -> Hud {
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
    };
    let placing = |id: &str| matches!(&ui.tool, Tool::Place { item, .. } if item == id);
    let flooring = |id: &str| matches!(&ui.tool, Tool::Floor { style } if style == id);
    let mut shop: Vec<ShopRow> = catalog
        .items
        .iter()
        .map(|item| {
            row(
                &item.id,
                &item.name,
                &item.category,
                item_detail(item),
                arcade.item_price(item).clamp(0, i64::from(u32::MAX)) as u32,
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
            floor.price,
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
    let selected = arcade
        .objects
        .get(ui.selected)
        .and_then(|placed| Some((placed, catalog.item(&placed.item)?)))
        .map(|(placed, def)| Selected {
            id: placed.id,
            item_id: def.id.clone(),
            name: def.name.clone(),
            condition: (placed.condition * 100.0).round() as u32,
            uses: placed.uses,
            earned: placed.earned,
            sell_price: arcade.sell_value(catalog, tuning, placed.id),
            price: arcade.price_of(catalog, perks, placed.id),
            price_step: placed.price_step,
            repair_cost: arcade.repair_cost(catalog, placed.id),
            broken: placed.condition <= 0.0,
        })
        .unwrap_or_default();
    let (active_name, active_price) = match &ui.tool {
        Tool::Place { item, .. } => catalog
            .item(item)
            .map(|def| (def.name.clone(), arcade.item_price(def)))
            .unwrap_or_default(),
        Tool::Move { id, .. } => arcade
            .objects
            .get(*id)
            .and_then(|p| catalog.item(&p.item))
            .map(|def| (def.name.clone(), 0))
            .unwrap_or_default(),
        Tool::Floor { style } => catalog
            .floor(style)
            .map(|floor| (floor.name.clone(), i64::from(floor.price)))
            .unwrap_or_default(),
        Tool::Land => ("Expand Land".to_owned(), arcade.land_price(tuning)),
        Tool::Erase => ("Remove Floor".to_owned(), 0),
        Tool::Wall => ("Interior Wall".to_owned(), 0),
        Tool::Door => ("Doorway".to_owned(), 0),
        Tool::Inspect => (String::new(), 0),
    };
    let ghost_ok = play::ghost(arcade, ui, catalog).is_some_and(|g| g.allowed);
    let (drag_label, drag_ok) = drag_summary(arcade, ui, catalog, tuning);
    let toast_shown = !ui.toast.is_empty() && tick < ui.toast_tick + TOAST_SECONDS * u64::from(hz);
    Hud {
        cash: arcade.cash,
        income: (arcade.ledger.last_operating_income - arcade.ledger.last_operating_expense) * 60,
        customers: arcade.crowd.customers.len() as u32,
        satisfaction: arcade.crowd.satisfaction.round() as u32,
        level: arcade.level,
        xp: arcade.xp.floor() as u32,
        xp_next: arcade.xp_needed(tuning).ceil() as u32,
        tool: ui.tool.name().to_owned(),
        active_name,
        active_price,
        ghost_ok,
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
                    wage: perk.wage_per_minute,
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
        upkeep: arcade
            .objects
            .iter()
            .filter_map(|placed| catalog.item(&placed.item))
            .map(|def| i64::from(def.upkeep_per_minute))
            .sum(),
        wages: wages(perks, &arcade.perks),
        repair_all: arcade
            .objects
            .iter()
            .map(|placed| arcade.repair_cost(catalog, placed.id))
            .sum(),
    }
}
