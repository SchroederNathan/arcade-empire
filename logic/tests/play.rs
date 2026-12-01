mod common;

use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::iso;
use arcade_empire_logic::scene::Cursor;
use arcade_empire_logic::{Arcade, ArcadeEmpire};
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
    assert_eq!(published_number(&game, "cash"), 1000.0);
    post(&mut game, "tool place cabinet_retro");
    assert_eq!(published_text(&game, "tool"), "place");
    tap_tile(&mut game, 10, 10);
    assert_eq!(
        objects(&game),
        [(
            "cabinet_retro".to_owned(),
            Tile::new(10, 10),
            Rotation::new(0)
        )]
    );
    assert_eq!(published_number(&game, "cash"), 850.0);
    let drawn = game.world().require::<Transform>("object-1").position;
    assert_eq!(drawn.truncate(), iso::to_world(11.0, 11.0));
}

#[test]
fn the_place_tool_stays_active_so_several_items_can_be_placed() {
    let mut game = start();
    post(&mut game, "tool place plant_palm");
    tap_tile(&mut game, 9, 9);
    tap_tile(&mut game, 11, 9);
    tap_tile(&mut game, 13, 9);
    assert_eq!(objects(&game).len(), 3);
    assert_eq!(
        published_number(&game, "cash"),
        1000.0 - (60.0 + 64.0 + 67.0),
        "each copy of a decoration costs 6 percent more"
    );
}

#[test]
fn a_refused_placement_tells_the_player_why_and_the_message_goes_away() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 8, 8);
    assert!(objects(&game).is_empty());
    assert_eq!(published_text(&game, "toast"), "Build floor here first.");
    assert_eq!(published_number(&game, "cash"), 1000.0);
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
    tap_tile(&mut game, 10, 10);
    assert_eq!(objects(&game)[0].2, Rotation::new(1));
}

#[test]
fn tapping_an_item_selects_it_and_selling_it_returns_half_its_price() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "tool inspect");
    assert_eq!(cursor_sprites(&game), 0);
    tap_tile(&mut game, 10, 10);
    assert!(cursor_sprites(&game) >= 2, "the selection is marked");
    post(&mut game, "sell");
    assert!(objects(&game).is_empty());
    assert_eq!(published_number(&game, "cash"), 925.0);
    assert_eq!(published_text(&game, "toast"), "Sold for $75.");
    assert_eq!(cursor_sprites(&game), 0);
}

#[test]
fn a_selected_item_moves_to_the_next_tapped_tile_for_free() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "tool inspect");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "move");
    assert_eq!(published_text(&game, "tool"), "move");
    tap_tile(&mut game, 13, 12);
    assert_eq!(objects(&game)[0].1, Tile::new(13, 12));
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(published_number(&game, "cash"), 850.0);
}

#[test]
fn rotate_turns_the_selected_item_in_place() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "tool inspect");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "rotate");
    assert_eq!(objects(&game)[0].2, Rotation::new(1));
}

#[test]
fn a_drag_with_the_floor_tool_builds_a_rectangle_and_does_not_pan() {
    let mut game = start();
    post(&mut game, "tool floor checker_purple");
    let before = camera(&game);
    let (from, to) = (screen_of(&game, 15, 9), screen_of(&game, 16, 10));
    drag(&mut game, from, to);
    assert_eq!(camera(&game), before);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 40);
    assert_eq!(published_number(&game, "cash"), 960.0);
}

#[test]
fn a_drag_with_the_erase_tool_removes_floor() {
    let mut game = start();
    post(&mut game, "tool erase");
    let (from, to) = (screen_of(&game, 9, 9), screen_of(&game, 10, 9));
    drag(&mut game, from, to);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 34);
}

#[test]
fn the_land_tool_buys_the_tapped_tile() {
    let mut game = start();
    post(&mut game, "tool land");
    assert_eq!(published_number(&game, "land_price"), 60.0);
    tap_tile(&mut game, 17, 10);
    assert!(game
        .world()
        .resource::<Arcade>()
        .plot
        .is_owned(Tile::new(17, 10)));
    assert_eq!(published_number(&game, "cash"), 940.0);
    assert_eq!(published_number(&game, "land_price"), 61.0);
}

#[test]
fn undo_takes_back_the_last_construction_change() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 10, 10);
    post(&mut game, "undo");
    assert!(objects(&game).is_empty());
    assert_eq!(published_number(&game, "cash"), 1000.0);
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
    let target = Tile::new(10, 10);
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
    let (from, to) = (screen_of(&game, 17, 9), screen_of(&game, 18, 10));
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
    let (f_from, f_to) = (screen_of(&game, 15, 9), screen_of(&game, 17, 10));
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
    assert_eq!(published_number(&game, "cash"), 1000.0);
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(published_text(&game, "toast"), "");
}
