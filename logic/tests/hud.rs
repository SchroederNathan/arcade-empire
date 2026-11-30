mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::hud::{snapshot, Hud};
use arcade_empire_logic::ui::{Tool, Ui};
use arcade_empire_logic::Arcade;

fn hud(arcade: &Arcade, ui: &Ui, tick: u64) -> Hud {
    snapshot(arcade, ui, &common::catalog(), &common::tuning(), tick, 60)
}

#[test]
fn the_shop_lists_every_item_floor_and_wall_with_its_lock_and_whether_the_player_can_pay() {
    let arcade = Arcade::starter(&common::tuning());
    let shop = hud(&arcade, &Ui::default(), 0).shop;
    let catalog = common::catalog();
    assert_eq!(
        shop.len(),
        catalog.items.len() + catalog.floors.len() + catalog.walls.len()
    );
    let row = |id: &str| shop.iter().find(|row| row.id == id).unwrap();
    let cabinet = row("cabinet_retro");
    assert_eq!(
        (cabinet.name.as_str(), cabinet.category.as_str()),
        ("Retro Cabinet", "arcade")
    );
    assert_eq!(
        (cabinet.price, cabinet.locked, cabinet.affordable),
        (150, false, true)
    );
    let racer = row("racing_sim");
    assert_eq!(
        (racer.level, racer.locked, racer.affordable),
        (7, true, false)
    );
    assert_eq!(row("marble").category, "floor");
    assert_eq!(
        (row("brick").category.as_str(), row("brick").active),
        ("wall", true)
    );
    assert!(!row("neon").active);
}

#[test]
fn the_row_of_the_active_tool_is_marked() {
    let arcade = Arcade::starter(&common::tuning());
    let ui = Ui {
        tool: Tool::Place {
            item: "bench".into(),
            rotation: Rotation::new(0),
        },
        ..Ui::default()
    };
    let hud = hud(&arcade, &ui, 0);
    assert_eq!(hud.tool, "place");
    let active: Vec<&str> = hud
        .shop
        .iter()
        .filter(|row| row.active && row.category != "wall")
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(active, ["bench"]);
}

#[test]
fn the_selected_item_shows_its_condition_takings_and_sale_price() {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade
        .apply(
            &catalog,
            &tuning,
            Command::Place {
                item: "cabinet_retro".into(),
                at: Tile::new(10, 10),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    let id = arcade.objects.iter().next().unwrap().id;
    {
        let placed = arcade.objects.get_mut(id).unwrap();
        placed.condition = 0.636;
        placed.uses = 9;
        placed.earned = 18;
    }
    let none = hud(&arcade, &Ui::default(), 0);
    assert_eq!(none.selected.id, 0);
    assert!(none.can_undo);
    let ui = Ui {
        selected: id,
        ..Ui::default()
    };
    let selected = hud(&arcade, &ui, 0).selected;
    assert_eq!(selected.name, "Retro Cabinet");
    assert_eq!(
        (selected.condition, selected.uses, selected.earned),
        (64, 9, 18)
    );
    assert_eq!(selected.sell_price, 75);
}

#[test]
fn a_toast_shows_for_three_seconds() {
    let arcade = Arcade::starter(&common::tuning());
    let mut ui = Ui::default();
    ui.say("You need $120.", 600);
    assert_eq!(hud(&arcade, &ui, 600).toast, "You need $120.");
    assert_eq!(hud(&arcade, &ui, 779).toast, "You need $120.");
    assert_eq!(hud(&arcade, &ui, 780).toast, "");
    assert!(!hud(&arcade, &Ui::default(), 0).can_undo);
}
