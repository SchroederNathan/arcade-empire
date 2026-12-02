mod common;

use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::iso;
use arcade_empire_logic::scene::Cursor;
use arcade_empire_logic::{Arcade, ArcadeEmpire, Player};
use common::{camera, drag, post, published_number, published_text, screen_of, start, tap_tile};
use exact_game::{Sim, Transform};

fn objects(game: &Sim<ArcadeEmpire>) -> Vec<(String, Tile, Rotation)> {
    game.world()
        .resource::<Arcade>()
        .objects
        .iter()
        .map(|placed| (placed.item.clone(), placed.at, placed.rotation))
        .collect()
}

fn cursor_sprites(game: &Sim<ArcadeEmpire>) -> usize {
    game.world().query::<&Cursor>().iter().count()
}

#[test]
fn choosing_an_item_in_the_shop_and_tapping_a_floor_tile_places_it_and_charges_for_it() {
    let mut game = start();
    assert_eq!(published_number(&game, "cash"), 600.0);
    post(&mut game, "tool place cabinet_retro");
    assert_eq!(published_text(&game, "tool"), "place");
    tap_tile(&mut game, 22, 34);
    assert_eq!(
        objects(&game),
        [(
            "cabinet_retro".to_owned(),
            Tile::new(22, 34),
            Rotation::new(0)
        )]
    );
    assert_eq!(published_number(&game, "cash"), 400.0);
    let drawn = game.world().require::<Transform>("object-1").position;
    assert_eq!(drawn.truncate(), iso::to_world(23.0, 35.0));
}

#[test]
fn the_place_tool_stays_active_so_several_items_can_be_placed() {
    let mut game = start();
    post(&mut game, "tool place plant_palm");
    tap_tile(&mut game, 21, 33);
    tap_tile(&mut game, 23, 33);
    tap_tile(&mut game, 25, 33);
    assert_eq!(objects(&game).len(), 3);
    assert_eq!(
        published_number(&game, "cash"),
        600.0 - (60.0 + 64.0 + 67.0),
        "each copy of a decoration costs 6 percent more"
    );
}

#[test]
fn a_refused_placement_tells_the_player_why_and_the_message_goes_away() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 20, 32);
    assert!(objects(&game).is_empty());
    assert_eq!(published_text(&game, "toast"), "Build floor here first.");
    assert_eq!(published_number(&game, "cash"), 600.0);
    game.run(3200.0);
    assert_eq!(published_text(&game, "toast"), "");
}

#[test]
fn a_locked_item_cannot_be_chosen() {
    let mut game = start();
    post(&mut game, "tool place racing_sim");
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(published_text(&game, "toast"), "Unlocks at level 7.");
}

#[test]
fn the_r_key_turns_the_item_before_it_is_placed() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    game.tap("KeyR");
    game.run(40.0);
    tap_tile(&mut game, 22, 34);
    assert_eq!(objects(&game)[0].2, Rotation::new(1));
}

#[test]
fn tapping_an_item_selects_it_and_selling_it_returns_half_its_price() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "tool inspect");
    assert_eq!(cursor_sprites(&game), 0);
    tap_tile(&mut game, 22, 34);
    assert!(cursor_sprites(&game) >= 2, "the selection is marked");
    post(&mut game, "sell");
    assert!(objects(&game).is_empty());
    assert_eq!(published_number(&game, "cash"), 500.0);
    assert_eq!(published_text(&game, "toast"), "Sold for $100.");
    assert_eq!(cursor_sprites(&game), 0);
}

#[test]
fn a_selected_item_moves_to_the_next_tapped_tile_for_free() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "tool inspect");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "move");
    assert_eq!(published_text(&game, "tool"), "move");
    tap_tile(&mut game, 25, 36);
    assert_eq!(objects(&game)[0].1, Tile::new(25, 36));
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(published_number(&game, "cash"), 400.0);
}

#[test]
fn rotate_turns_the_selected_item_in_place() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "tool inspect");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "rotate");
    assert_eq!(objects(&game)[0].2, Rotation::new(1));
}

#[test]
fn a_drag_with_the_floor_tool_builds_a_rectangle_and_does_not_pan() {
    let mut game = start();
    post(&mut game, "tool floor checker_purple");
    let before = camera(&game);
    let (from, to) = (screen_of(&game, 27, 33), screen_of(&game, 28, 34));
    drag(&mut game, from, to);
    assert_eq!(camera(&game), before);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 40);
    assert_eq!(published_number(&game, "cash"), 560.0);
}

#[test]
fn a_drag_with_the_erase_tool_removes_floor() {
    let mut game = start();
    post(&mut game, "tool erase");
    let (from, to) = (screen_of(&game, 21, 33), screen_of(&game, 22, 33));
    drag(&mut game, from, to);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 34);
}

#[test]
fn the_land_tool_buys_the_tapped_tile() {
    let mut game = start();
    post(&mut game, "tool land");
    assert_eq!(published_number(&game, "land_price"), 120.0);
    tap_tile(&mut game, 29, 34);
    assert!(game
        .world()
        .resource::<Arcade>()
        .plot
        .is_owned(Tile::new(29, 34)));
    assert_eq!(published_number(&game, "cash"), 480.0);
    assert_eq!(published_number(&game, "land_price"), 122.0);
}

#[test]
fn undo_takes_back_the_last_construction_change() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "undo");
    assert!(objects(&game).is_empty());
    assert_eq!(published_number(&game, "cash"), 600.0);
    assert_eq!(published_text(&game, "toast"), "Undone.");
    game.tap("KeyZ");
    game.run(40.0);
    assert_eq!(published_text(&game, "toast"), "Nothing to undo.");
}

#[test]
fn the_place_tool_shows_a_preview_immediately_and_supports_dragging_the_ghost() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    assert!(
        cursor_sprites(&game) >= 3,
        "selecting an item shows its ghost preview immediately on touch screens"
    );
    let ghost_tile = game.world().resource::<arcade_empire_logic::Player>().ui.hover;
    let from = screen_of(&game, ghost_tile.x, ghost_tile.y);
    let target = Tile::new(22, 34);
    let to = screen_of(&game, target.x, target.y);
    let cam_before = camera(&game);
    drag(&mut game, from, to);
    assert_eq!(camera(&game), cam_before, "dragging the ghost does not pan");
    assert_eq!(
        game.world().resource::<arcade_empire_logic::Player>().ui.hover,
        target
    );
    post(&mut game, "confirm");
    assert_eq!(objects(&game).len(), 1);
    assert_eq!(objects(&game)[0].1, target);
    post(&mut game, "deselect");
    assert_eq!(cursor_sprites(&game), 0);
}

#[test]
fn dragging_with_land_and_floor_tools_expands_a_rectangle_in_one_step() {
    let mut game = start();
    game.world_mut().resource_mut::<Arcade>().cash = 5_000;
    post(&mut game, "tool land");
    let before_owned = game.world().resource::<Arcade>().plot.owned_count();
    let (from, to) = (screen_of(&game, 29, 33), screen_of(&game, 30, 34));
    drag(&mut game, from, to);
    assert_eq!(
        game.world().resource::<Arcade>().plot.owned_count(),
        before_owned + 4
    );
    post(&mut game, "undo");
    assert_eq!(
        game.world().resource::<Arcade>().plot.owned_count(),
        before_owned
    );

    post(&mut game, "tool floor checker_purple");
    let before_floor = game.world().resource::<Arcade>().plot.floor_count();
    let (f_from, f_to) = (screen_of(&game, 27, 33), screen_of(&game, 29, 34));
    drag(&mut game, f_from, f_to);
    assert_eq!(
        game.world().resource::<Arcade>().plot.floor_count(),
        before_floor + 6
    );
    assert_eq!(
        game.world().resource::<Arcade>().plot.owned_count(),
        before_owned + 2
    );
    post(&mut game, "undo");
    assert_eq!(
        game.world().resource::<Arcade>().plot.floor_count(),
        before_floor
    );
    assert_eq!(
        game.world().resource::<Arcade>().plot.owned_count(),
        before_owned
    );
}

#[test]
fn a_message_the_world_does_not_know_changes_nothing() {
    let mut game = start();
    post(&mut game, "launch rockets");
    assert!(objects(&game).is_empty());
    assert_eq!(published_number(&game, "cash"), 600.0);
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(published_text(&game, "toast"), "");
}

/// A game with one Retro Cabinet at (22, 34) and the inspect tool.
fn with_cabinet() -> Sim<ArcadeEmpire> {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "tool inspect");
    game
}

fn cash(game: &Sim<ArcadeEmpire>) -> i64 {
    game.world().resource::<Arcade>().cash
}

fn selected(game: &Sim<ArcadeEmpire>) -> u32 {
    game.world().resource::<Player>().ui.selected
}

fn leave_jackpot(game: &mut Sim<ArcadeEmpire>, object: u32, tile: Tile, amount: i64) {
    let until_tick = game.world().tick() + 6_000;
    let mut arcade = game.world_mut().resource_mut::<Arcade>();
    arcade.last_pop_id += 1;
    let id = arcade.last_pop_id;
    arcade.pops.push(Pop {
        id,
        object,
        tile,
        amount,
        until_tick,
    });
}

fn wear(game: &mut Sim<ArcadeEmpire>, id: u32, condition: f32) {
    game.world_mut()
        .resource_mut::<Arcade>()
        .objects
        .get_mut(id)
        .unwrap()
        .condition = condition;
}

#[test]
fn a_tap_on_a_machine_with_a_waiting_jackpot_collects_it_for_half_more() {
    let mut game = with_cabinet();
    leave_jackpot(&mut game, 1, Tile::new(22, 35), 100);
    let before = cash(&game);
    tap_tile(&mut game, 22, 34);
    assert_eq!(cash(&game), before + 150);
    assert!(game.world().resource::<Arcade>().pops.is_empty());
    assert_eq!(published_text(&game, "toast"), "Jackpot! +$150.");
    assert_eq!(published_number(&game, "active_pops"), 0.0);
    assert_eq!(published_number(&game, "gain"), 150.0);
    assert_eq!(selected(&game), 0, "the tap went to the jackpot");
}

#[test]
fn a_tap_on_the_tile_of_a_jackpot_collects_it() {
    let mut game = with_cabinet();
    leave_jackpot(&mut game, 1, Tile::new(22, 35), 40);
    leave_jackpot(&mut game, 99, Tile::new(25, 37), 60);
    let before = cash(&game);
    tap_tile(&mut game, 25, 37);
    assert_eq!(cash(&game), before + 90);
    assert_eq!(game.world().resource::<Arcade>().pops.len(), 1);
    tap_tile(&mut game, 22, 35);
    assert_eq!(cash(&game), before + 90 + 60);
    assert!(game.world().resource::<Arcade>().pops.is_empty());
    assert!(game
        .take_messages()
        .contains(&"haptic success".to_owned()));
}

#[test]
fn a_tap_on_a_failing_machine_repairs_it_for_free_pays_a_tip_and_selects_it() {
    let mut game = with_cabinet();
    wear(&mut game, 1, 0.2);
    let before = cash(&game);
    tap_tile(&mut game, 22, 34);
    {
        let arcade = game.world().resource::<Arcade>();
        assert_eq!(arcade.objects.get(1).unwrap().condition, 1.0);
        assert_eq!(arcade.quick_fixes, 1);
    }
    assert_eq!(cash(&game), before + 10, "one play at $10");
    assert_eq!(selected(&game), 1);
    assert_eq!(published_text(&game, "toast"), "Quick fix! +$10 tip.");
}

#[test]
fn a_tap_on_a_broken_machine_opens_it_again() {
    let mut game = with_cabinet();
    wear(&mut game, 1, 0.0);
    tap_tile(&mut game, 22, 34);
    let arcade = game.world().resource::<Arcade>();
    assert_eq!(arcade.objects.get(1).unwrap().condition, 1.0);
    assert_eq!(selected(&game), 1);
}

#[test]
fn a_tap_on_a_machine_in_good_condition_only_selects_it() {
    let mut game = with_cabinet();
    wear(&mut game, 1, 0.6);
    let before = cash(&game);
    tap_tile(&mut game, 22, 34);
    assert_eq!(selected(&game), 1);
    assert_eq!(cash(&game), before);
    let arcade = game.world().resource::<Arcade>();
    assert_eq!(arcade.objects.get(1).unwrap().condition, 0.6);
    assert_eq!(arcade.quick_fixes, 0);
}

#[test]
fn the_upgrade_message_buys_the_next_level_of_the_selected_machine() {
    let mut game = with_cabinet();
    tap_tile(&mut game, 22, 34);
    let before = cash(&game);
    post(&mut game, "upgrade");
    assert_eq!(cash(&game), before - 200);
    assert_eq!(game.world().resource::<Arcade>().objects.get(1).unwrap().level, 2);
    assert_eq!(published_text(&game, "toast"), "Upgraded to level 2.");
    game.world_mut().resource_mut::<Arcade>().cash = 0;
    post(&mut game, "upgrade");
    assert_eq!(published_text(&game, "toast"), "You need $400.");
    assert_eq!(game.world().resource::<Arcade>().objects.get(1).unwrap().level, 2);
}

#[test]
fn the_quickfix_message_repairs_the_selected_machine_only_when_it_is_failing() {
    let mut game = with_cabinet();
    tap_tile(&mut game, 22, 34);
    post(&mut game, "quickfix");
    assert_eq!(
        published_text(&game, "toast"),
        "Only a failing machine needs a quick fix."
    );
    wear(&mut game, 1, 0.1);
    post(&mut game, "quickfix");
    assert_eq!(
        game.world().resource::<Arcade>().objects.get(1).unwrap().condition,
        1.0
    );
    assert_eq!(published_text(&game, "toast"), "Quick fix! +$10 tip.");
}

#[test]
fn a_grant_gives_tokens_once_and_a_boost_spends_them() {
    let mut game = start();
    post(&mut game, "grant welcome_tokens");
    assert_eq!(published_number(&game, "golden_tokens"), 10.0);
    post(&mut game, "grant welcome_tokens");
    assert_eq!(published_text(&game, "toast"), "You already have this.");
    assert_eq!(published_number(&game, "golden_tokens"), 10.0);

    post(&mut game, "boost income_2x");
    assert_eq!(published_number(&game, "golden_tokens"), 5.0);
    let left = published_number(&game, "boost_2x_left");
    assert!((290.0..=300.0).contains(&left), "{left} seconds of the boost are left");
    post(&mut game, "boost fever_now");
    assert_eq!(published_number(&game, "golden_tokens"), 2.0);
    assert!(game.world().resource::<Arcade>().hype.in_fever());
    post(&mut game, "boost fever_now");
    assert_eq!(published_text(&game, "toast"), "A Fever is already running.");
    post(&mut game, "boost moon");
    assert_eq!(published_text(&game, "toast"), "That boost is not on the list.");
}

#[test]
fn the_franchise_message_is_refused_before_level_10_and_150_000_dollars() {
    let mut game = start();
    post(&mut game, "franchise");
    let locked = "A franchise opens at level 10 with $150,000 earned.";
    assert_eq!(published_text(&game, "toast"), locked);
    game.world_mut().resource_mut::<Arcade>().ledger.lifetime_earned = 150_000;
    post(&mut game, "franchise");
    assert_eq!(published_text(&game, "toast"), locked, "the earnings alone do not open it");
    assert_eq!(game.world().resource::<Arcade>().location, 0);
    game.world_mut().resource_mut::<Arcade>().level = 10;
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "franchise");
    let arcade = game.world().resource::<Arcade>();
    assert_eq!((arcade.franchise_stars, arcade.location), (3, 1));
    assert!(arcade.objects.is_empty());
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(
        published_text(&game, "toast"),
        "A new location opens. You hold 3 franchise stars."
    );
}

#[test]
fn dismiss_welcome_hides_the_welcome_panel() {
    let mut game = start();
    game.world_mut()
        .resource_mut::<Player>()
        .ui
        .cheer
        .welcome
        .show = true;
    post(&mut game, "dismiss welcome");
    assert!(!game.world().resource::<Player>().ui.cheer.welcome.show);
}

/// The tile that the shop offers for a new item when the player looks at `focus`.
fn offered(arcade: &mut Arcade, item: &str, focus: Tile) -> Tile {
    let rules = common::rules();
    let mut ui = arcade_empire_logic::ui::Ui::default();
    let mut table = arcade_empire_logic::play::Table {
        arcade,
        ui: &mut ui,
        catalog: &rules.catalog,
        tuning: &rules.tuning,
        perks: &rules.perks,
        tick: 0,
        focus,
        feedback: Vec::new(),
    };
    table.message(arcade_empire_logic::ui::HudMessage::Place { item: item.into() });
    assert!(ui.hovering);
    ui.hover
}

#[test]
fn a_new_item_is_offered_at_the_nearest_tile_that_takes_it() {
    let mut arcade = Arcade::starter(&common::tuning());
    let room = Arcade::START_ROOM;
    // The tile in view when it is free.
    assert_eq!(offered(&mut arcade, "plant_palm", Tile::new(23, 35)), Tile::new(23, 35));
    // The nearest floor tile when the player looks at the yard or far away.
    assert_eq!(offered(&mut arcade, "plant_palm", Tile::new(19, 31)), room.0);
    assert_eq!(offered(&mut arcade, "plant_palm", Tile::new(47, 47)), room.1);
    // Of two tiles as near, the one farther back, then the one farther left.
    arcade.objects.add("plant_palm", Tile::new(23, 35), Rotation::new(0));
    assert_eq!(offered(&mut arcade, "plant_palm", Tile::new(23, 35)), Tile::new(23, 34));
    arcade.objects.add("plant_palm", Tile::new(23, 34), Rotation::new(0));
    assert_eq!(offered(&mut arcade, "plant_palm", Tile::new(23, 35)), Tile::new(22, 35));
    // A machine is not offered where a guest could not stand in front of it.
    assert_eq!(
        offered(&mut arcade, "cabinet_retro", Tile::new(24, 38)),
        Tile::new(24, 37),
        "the tile inside the door stays free"
    );
}

#[test]
fn a_new_item_is_offered_on_a_48_by_48_floor_with_400_items() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    for tile in arcade.plot.tiles().collect::<Vec<_>>() {
        arcade.plot.own(tile);
        arcade.plot.set_floor(tile, Some(Arcade::START_FLOOR));
    }
    // The whole plot is one room, with a door to the front street.
    let door = arcade_empire_logic::grid::Edge::new(24, 48, arcade_empire_logic::grid::Side::North);
    assert!(arcade.plot.set_door(door, true));
    // Rows of palms around the middle of the plot, with a free row between two rows.
    let mut placed = 0;
    'rows: for y in (11..40).step_by(2) {
        for x in 8..40 {
            if placed == 400 {
                break 'rows;
            }
            arcade.objects.add("plant_palm", Tile::new(x, y), Rotation::new(0));
            placed += 1;
        }
    }
    assert_eq!(arcade.objects.len(), 400);
    arcade.revision += 1;
    assert_eq!(
        offered(&mut arcade, "plant_palm", Tile::new(24, 25)),
        Tile::new(24, 24),
        "the free row behind the palm in view"
    );
    assert_eq!(
        offered(&mut arcade, "cabinet_retro", Tile::new(24, 25)),
        Tile::new(24, 34),
        "a cabinet between two rows of palms has no place in front: the first row past the palms"
    );
    // No tile takes an item that is not in the catalogue: the tile in view is offered.
    let mut ui = arcade_empire_logic::ui::Ui::default();
    let mut table = arcade_empire_logic::play::Table {
        arcade: &mut arcade,
        ui: &mut ui,
        catalog: &rules.catalog,
        tuning: &rules.tuning,
        perks: &rules.perks,
        tick: 0,
        focus: Tile::new(24, 25),
        feedback: Vec::new(),
    };
    table.message(arcade_empire_logic::ui::HudMessage::Place { item: "hoverboard".into() });
    assert!(!ui.hovering, "an unknown item is refused before a tile is sought");
}
