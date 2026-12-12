mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::iso;
use arcade_empire_logic::pick;
use arcade_empire_logic::play::{self, Feedback, Table};
use arcade_empire_logic::scene::Cursor;
use arcade_empire_logic::ui::{HudMessage, Tool, Ui};
use arcade_empire_logic::{Arcade, ArcadeEmpire, Player};
use common::{
    camera, drag, pointer, post, published_number, published_text, screen_at, screen_of,
    screen_of_floor, start, tap, tap_tile,
};
use exact_game::{PointerPhase, Sim, Sprite, Transform, Vec2};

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
fn a_tap_on_a_frequently_played_machine_only_selects_it() {
    let mut game = with_cabinet();
    game.world_mut().resource_mut::<Arcade>().objects.get_mut(1).unwrap().uses = 10_000;
    let before = cash(&game);
    tap_tile(&mut game, 22, 34);
    assert_eq!(selected(&game), 1);
    assert_eq!(cash(&game), before);
    assert_eq!(game.world().resource::<Arcade>().objects.get(1).unwrap().uses, 10_000);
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
fn retired_maintenance_commands_leave_the_selected_machine_and_cash_alone() {
    let mut game = with_cabinet();
    tap_tile(&mut game, 22, 34);
    let before = cash(&game);
    let placed = game.world().resource::<Arcade>().objects.get(1).unwrap().clone();
    for message in ["quickfix", "repair", "repair all"] {
        post(&mut game, message);
        let arcade = game.world().resource::<Arcade>();
        assert_eq!(arcade.objects.get(1), Some(&placed));
        assert_eq!(arcade.cash, before);
        assert_eq!(selected(&game), 1);
    }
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
    assert!((110.0..=120.0).contains(&left), "{left} seconds of the boost are left");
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
    let atlas = common::atlas();
    let mut ui = arcade_empire_logic::ui::Ui::default();
    let mut table = arcade_empire_logic::play::Table {
        arcade,
        ui: &mut ui,
        catalog: &rules.catalog,
        atlas: &atlas,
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
    let atlas = common::atlas();
    let mut ui = arcade_empire_logic::ui::Ui::default();
    let mut table = arcade_empire_logic::play::Table {
        arcade: &mut arcade,
        ui: &mut ui,
        catalog: &rules.catalog,
        atlas: &atlas,
        tuning: &rules.tuning,
        perks: &rules.perks,
        tick: 0,
        focus: Tile::new(24, 25),
        feedback: Vec::new(),
    };
    table.message(arcade_empire_logic::ui::HudMessage::Place { item: "hoverboard".into() });
    assert!(!ui.hovering, "an unknown item is refused before a tile is sought");
}

fn tool(game: &Sim<ArcadeEmpire>) -> Tool {
    game.world().resource::<Player>().ui.tool.clone()
}

fn ui(game: &Sim<ArcadeEmpire>) -> Ui {
    game.world().resource::<Player>().ui.clone()
}

fn interior(game: &Sim<ArcadeEmpire>, x: i32, y: i32, side: Side) -> bool {
    let arcade = game.world().resource::<Arcade>();
    arcade.plot.is_interior_wall(Edge::new(x, y, side))
}

fn door(game: &Sim<ArcadeEmpire>, x: i32, y: i32, side: Side) -> bool {
    game.world().resource::<Arcade>().plot.has_door(Edge::new(x, y, side))
}

/// The frames and the tints of the cursor sprites that show a part of a brick wall.
fn wall_ghosts(game: &Sim<ArcadeEmpire>) -> Vec<(String, [f32; 4])> {
    let atlas = common::atlas();
    let parts = ["back_n", "back_w", "arch_n", "arch_w"];
    let mut ghosts = Vec::new();
    for (_, sprite) in game.world().query::<&Sprite>().with::<Cursor>().iter() {
        for part in parts {
            let frame = atlas.find(&format!("walls/brick/{part}")).unwrap();
            if sprite.frame == frame.frame() && sprite.texture == atlas.texture(frame.page) {
                ghosts.push((part.to_owned(), sprite.color.0));
            }
        }
    }
    ghosts.sort_by(|a, b| a.0.cmp(&b.0));
    ghosts
}

fn tap_floor(game: &mut Sim<ArcadeEmpire>, x: f32, y: f32) {
    let at = screen_of_floor(game, x, y);
    tap(game, at);
}

#[test]
fn an_edge_is_named_by_the_side_of_the_tool_and_the_nearest_line_of_the_grid() {
    // A north edge is the line between two rows, and a west edge the line between two columns.
    assert_eq!(play::edge_on((23.5, 35.1), Side::North), Edge::new(23, 35, Side::North));
    assert_eq!(play::edge_on((23.5, 34.9), Side::North), Edge::new(23, 35, Side::North));
    assert_eq!(play::edge_on((23.5, 35.6), Side::North), Edge::new(23, 36, Side::North));
    assert_eq!(play::edge_on((23.1, 35.5), Side::West), Edge::new(23, 35, Side::West));
    assert_eq!(play::edge_on((22.9, 35.5), Side::West), Edge::new(23, 35, Side::West));
    assert_eq!(play::edge_on((23.6, 35.5), Side::West), Edge::new(24, 35, Side::West));
    assert_eq!(Side::North.turned(), Side::West);
    assert_eq!(Side::West.turned(), Side::North);
}

#[test]
fn a_wall_run_follows_the_axis_of_the_drag_and_stops_at_24_edges() {
    let row = |y: i32, columns: std::ops::RangeInclusive<i32>| -> Vec<Edge> {
        columns.map(|x| Edge::new(x, y, Side::North)).collect()
    };
    // A drag along x is a run of north edges, whatever side the tool had.
    for side in [Side::North, Side::West] {
        let (turned, run) = play::wall_run((21.5, 35.1), (26.5, 35.4), side);
        assert_eq!((turned, run), (Side::North, row(35, 21..=26)));
    }
    // A drag along y is a run of west edges.
    let (turned, run) = play::wall_run((24.1, 36.5), (23.8, 38.5), Side::North);
    assert_eq!(turned, Side::West);
    let column: Vec<Edge> = (36..=38).map(|y| Edge::new(24, y, Side::West)).collect();
    assert_eq!(run, column);
    // A drag toward the lower coordinates runs back from where it began.
    let (_, run) = play::wall_run((26.5, 35.0), (23.5, 35.0), Side::North);
    let back: Vec<Edge> = (23..=26).rev().map(|x| Edge::new(x, 35, Side::North)).collect();
    assert_eq!(run, back);
    // A drag of half a tile or less is the one edge on the tool's side.
    for side in [Side::North, Side::West] {
        let (turned, run) = play::wall_run((23.5, 35.1), (23.9, 35.3), side);
        assert_eq!((turned, run), (side, vec![play::edge_on((23.5, 35.1), side)]));
    }
    let (_, long) = play::wall_run((2.5, 10.0), (46.5, 10.0), Side::North);
    assert_eq!(long.len(), play::MAX_WALL_RUN);
    assert_eq!(long, row(10, 2..=25));
}

#[test]
fn the_wall_tool_shows_a_wall_at_once_and_rotate_turns_it() {
    let mut game = start();
    post(&mut game, "tool wall");
    assert_eq!(published_text(&game, "tool"), "wall");
    assert_eq!(tool(&game), Tool::Wall { side: Side::North });
    let shown = ui(&game);
    assert!(shown.hovering, "a touch screen has no pointer to hover with");
    assert_eq!(shown.hover_point, [24.5, 36.5], "the middle of the tile in view");
    let ghosts = wall_ghosts(&game);
    assert_eq!(ghosts.len(), 1);
    assert_eq!(ghosts[0].0, "back_n");
    assert!(ghosts[0].1[3] < 0.8, "the preview is translucent: {:?}", ghosts[0].1);
    assert_eq!(ghosts[0].1[..3], [1.0, 1.0, 1.0], "a wall that a tap would build is white");
    post(&mut game, "rotate");
    assert_eq!(tool(&game), Tool::Wall { side: Side::West });
    assert_eq!(wall_ghosts(&game)[0].0, "back_w");
    game.tap("KeyR");
    game.run(40.0);
    assert_eq!(tool(&game), Tool::Wall { side: Side::North });
    assert_eq!(published_text(&game, "tool"), "wall");
    // The confirm button builds the wall that the preview shows.
    post(&mut game, "confirm");
    assert!(interior(&game, 24, 37, Side::North));
    let red = wall_ghosts(&game);
    assert_eq!(red[0].0, "back_n");
    assert!(red[0].1[0] > red[0].1[1], "a wall that a tap would remove is red: {:?}", red[0].1);
    post(&mut game, "confirm");
    assert!(!interior(&game, 24, 37, Side::North));
    post(&mut game, "tool inspect");
    assert!(wall_ghosts(&game).is_empty());
}

#[test]
fn a_tap_with_the_wall_tool_builds_the_edge_on_the_tools_side_and_a_second_tap_removes_it() {
    let mut game = start();
    post(&mut game, "tool wall");
    tap_floor(&mut game, 23.5, 35.1);
    assert!(interior(&game, 23, 35, Side::North));
    assert_eq!(published_number(&game, "cash"), 600.0, "a wall is free");
    tap_floor(&mut game, 23.5, 34.9);
    assert!(!interior(&game, 23, 35, Side::North), "the same edge from its other tile");
    // Near a west edge the north tool still builds a north edge.
    tap_floor(&mut game, 23.1, 35.4);
    assert!(interior(&game, 23, 35, Side::North) && !interior(&game, 23, 35, Side::West));
    post(&mut game, "rotate");
    tap_floor(&mut game, 23.1, 35.4);
    assert!(interior(&game, 23, 35, Side::West));
    post(&mut game, "undo");
    assert!(!interior(&game, 23, 35, Side::West) && interior(&game, 23, 35, Side::North));
    // Outside the room no edge has floor on both sides.
    tap_floor(&mut game, 20.4, 36.5);
    assert_eq!(published_text(&game, "toast"), "A wall needs floor on both sides.");
}

#[test]
fn a_drag_with_the_wall_tool_builds_a_run_with_a_doorway_in_one_step_and_does_not_pan() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 21, 33);
    post(&mut game, "tool wall");
    let before = camera(&game);
    let (from, to) = (screen_of_floor(&game, 21.5, 35.1), screen_of_floor(&game, 26.5, 35.3));
    pointer(&mut game, 1, PointerPhase::Down, from);
    game.run(20.0);
    pointer(&mut game, 1, PointerPhase::Move, to);
    game.run(40.0);
    assert_eq!(published_text(&game, "drag_label"), "6 walls + door");
    assert_eq!(game.world().published("drag_ok").unwrap().as_bool(), Some(true));
    let ghosts = wall_ghosts(&game);
    let parts: Vec<&str> = ghosts.iter().map(|(part, _)| part.as_str()).collect();
    assert_eq!(parts, ["arch_n", "back_n", "back_n", "back_n", "back_n", "back_n"]);
    assert!(!interior(&game, 23, 35, Side::North), "nothing is built before the lift");
    pointer(&mut game, 1, PointerPhase::Up, to);
    game.run(40.0);
    assert_eq!(camera(&game), before, "the drag belongs to the tool");
    for x in 21..=26 {
        assert!(interior(&game, x, 35, Side::North), "{x}");
        assert_eq!(door(&game, x, 35, Side::North), x == 23, "{x}");
    }
    assert_eq!(published_text(&game, "toast"), "A doorway keeps the room open.");
    assert_eq!(published_text(&game, "drag_label"), "");
    // A drag that begins on a wall removes the run, and its doorway with it.
    let (from, to) = (screen_of_floor(&game, 22.5, 35.0), screen_of_floor(&game, 25.5, 35.0));
    pointer(&mut game, 1, PointerPhase::Down, from);
    game.run(20.0);
    pointer(&mut game, 1, PointerPhase::Move, to);
    game.run(40.0);
    assert_eq!(published_text(&game, "drag_label"), "Remove 4 walls");
    assert!(wall_ghosts(&game).iter().all(|(_, tint)| tint[0] > tint[1]));
    pointer(&mut game, 1, PointerPhase::Up, to);
    game.run(40.0);
    let left: Vec<i32> = (21..=26).filter(|x| interior(&game, *x, 35, Side::North)).collect();
    assert_eq!(left, [21, 26]);
    assert!(!door(&game, 23, 35, Side::North));
    // One undo puts the four walls and the doorway back, and one more takes the run away.
    post(&mut game, "undo");
    assert!((21..=26).all(|x| interior(&game, x, 35, Side::North)));
    assert!(door(&game, 23, 35, Side::North));
    post(&mut game, "undo");
    assert!((21..=26).all(|x| !interior(&game, x, 35, Side::North)));
}

#[test]
fn a_drag_along_the_other_axis_turns_the_wall_tool() {
    let mut game = start();
    post(&mut game, "tool wall");
    let (from, to) = (screen_of_floor(&game, 24.1, 35.5), screen_of_floor(&game, 23.9, 37.5));
    drag(&mut game, from, to);
    assert_eq!(tool(&game), Tool::Wall { side: Side::West });
    for y in 35..=37 {
        assert!(interior(&game, 24, y, Side::West), "{y}");
    }
    assert!(!interior(&game, 24, 34, Side::West) && !interior(&game, 24, 38, Side::West));
    // The walls close nothing, so no doorway is opened.
    assert!((35..=37).all(|y| !door(&game, 24, y, Side::West)));
    // A refused run tells the player why.
    let (from, to) = (screen_of_floor(&game, 20.5, 31.0), screen_of_floor(&game, 24.5, 31.0));
    pointer(&mut game, 1, PointerPhase::Down, from);
    game.run(20.0);
    pointer(&mut game, 1, PointerPhase::Move, to);
    game.run(40.0);
    assert_eq!(published_text(&game, "drag_label"), "A wall needs floor on both sides.");
    assert_eq!(game.world().published("drag_ok").unwrap().as_bool(), Some(false));
    let ghosts = wall_ghosts(&game);
    assert_eq!(ghosts.len(), 5, "the edges that were asked for, in red");
    assert!(ghosts.iter().all(|(_, tint)| tint[0] > tint[1]));
    pointer(&mut game, 1, PointerPhase::Up, to);
    game.run(40.0);
    assert_eq!(published_text(&game, "toast"), "A wall needs floor on both sides.");
}

#[test]
fn the_door_tool_opens_the_nearest_edge_of_the_tile_that_has_a_wall() {
    let mut game = start();
    {
        let (catalog, tuning) = (common::catalog(), common::tuning());
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        let wall = Command::SetInteriorWall {
            edge: Edge::new(23, 35, Side::North),
            present: true,
        };
        arcade.apply(&catalog, &tuning, wall).unwrap();
    }
    post(&mut game, "tool door");
    // The point is nearer to the west edge of the tile, which has no wall.
    assert_eq!(play::nearest_edge((23.3, 35.4)), Edge::new(23, 35, Side::West));
    tap_floor(&mut game, 23.3, 35.4);
    assert!(door(&game, 23, 35, Side::North));
    assert!(!door(&game, 23, 35, Side::West));
    // In the corner of the room both edges are outer walls. The nearer one gets the door.
    tap_floor(&mut game, 21.4, 33.3);
    assert!(door(&game, 21, 33, Side::North) && !door(&game, 21, 33, Side::West));
    assert_eq!(game.world().resource::<Arcade>().plot.entrances().count(), 2);
    // A second tap closes the doorway again.
    tap_floor(&mut game, 23.3, 35.4);
    assert!(!door(&game, 23, 35, Side::North));
    // A tile without a wall has nothing to open.
    tap_floor(&mut game, 23.5, 37.5);
    assert_eq!(published_text(&game, "toast"), "There is no wall here.");
}

/// Presses on a screen point until the long press, and leaves the contact down.
fn long_press(game: &mut Sim<ArcadeEmpire>, at: (f32, f32)) {
    pointer(game, 1, PointerPhase::Down, at);
    game.run(300.0);
    assert_eq!(published_text(game, "tool"), "inspect", "300 milliseconds is no long press");
    game.run(100.0);
}

fn glide(game: &mut Sim<ArcadeEmpire>, from: (f32, f32), to: (f32, f32)) {
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        pointer(game, 1, PointerPhase::Move, at);
        game.run(20.0);
    }
}

fn alpha_of(game: &Sim<ArcadeEmpire>, name: &str) -> f32 {
    game.world().require::<Sprite>(name).color.0[3]
}

#[test]
fn a_long_press_lifts_an_item_and_the_same_finger_carries_it_to_a_new_tile() {
    let mut game = with_cabinet();
    game.take_messages();
    let before = camera(&game);
    let (from, to) = (screen_of(&game, 22, 34), screen_of(&game, 25, 36));
    long_press(&mut game, from);
    assert_eq!(published_text(&game, "tool"), "move");
    assert_eq!(tool(&game), Tool::Move { id: 1, rotation: Rotation::new(0) });
    let lifted = ui(&game);
    assert!(lifted.ghost_dragging && lifted.hovering);
    assert_eq!((lifted.selected, lifted.hover), (1, Tile::new(22, 34)));
    assert!(game.take_messages().contains(&"haptic lift".to_owned()));
    assert_eq!(alpha_of(&game, "object-1"), 0.32, "the item is dim where it stood");
    // The preview floats 6 pixels above where the item would stand.
    let ghost_y = |game: &Sim<ArcadeEmpire>| -> Vec<f32> {
        let frame = common::atlas().find("machines/cabinet_retro/idle.0.0").unwrap().frame();
        let mut cursors = game.world().query::<(&Transform, &Sprite)>().with::<Cursor>();
        cursors
            .iter()
            .filter(|(_, (_, sprite))| sprite.frame == frame)
            .map(|(_, (transform, _))| transform.position.y)
            .collect()
    };
    assert_eq!(ghost_y(&game), [iso::to_world(23.0, 35.0).y + 6.0]);
    glide(&mut game, from, to);
    assert_eq!(camera(&game), before, "the finger carries the item and not the camera");
    assert_eq!(ui(&game).hover, Tile::new(25, 36));
    assert_eq!(objects(&game)[0].1, Tile::new(22, 34), "the item moves when the finger lifts");
    assert_eq!(ghost_y(&game), [iso::to_world(26.0, 37.0).y + 6.0]);
    pointer(&mut game, 1, PointerPhase::Up, to);
    game.run(40.0);
    assert_eq!(objects(&game)[0].1, Tile::new(25, 36));
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(selected(&game), 1);
    assert_eq!(alpha_of(&game, "object-1"), 1.0);
    assert_eq!(cash(&game), 400, "a move is free");
    assert_eq!(camera(&game), before);
}

#[test]
fn a_long_press_and_a_lift_in_place_select_the_item_and_move_nothing() {
    let mut game = with_cabinet();
    let at = screen_of(&game, 22, 34);
    let revision = game.world().resource::<Arcade>().revision;
    long_press(&mut game, at);
    pointer(&mut game, 1, PointerPhase::Up, at);
    game.run(40.0);
    assert_eq!(objects(&game)[0].1, Tile::new(22, 34));
    assert_eq!(game.world().resource::<Arcade>().revision, revision);
    assert_eq!(published_text(&game, "tool"), "inspect");
    assert_eq!(selected(&game), 1, "the lift of a long press is no tap that deselects");
    // A long press on empty floor lifts nothing, and its lift is a tap.
    let empty = screen_of(&game, 25, 37);
    long_press(&mut game, empty);
    assert_eq!(published_text(&game, "tool"), "inspect");
    pointer(&mut game, 1, PointerPhase::Up, empty);
    game.run(40.0);
    assert_eq!(selected(&game), 0);
}

#[test]
fn an_item_lifted_by_its_top_does_not_jump_and_follows_the_finger_tile_by_tile() {
    let mut game = with_cabinet();
    let atlas = common::atlas();
    let catalog = common::catalog();
    let def = catalog.item("cabinet_retro").unwrap();
    let standing = pick::standing(&atlas, def, Tile::new(22, 34), Rotation::new(0)).unwrap();
    // The marquee of the cabinet is over the floor of a tile two rows behind it.
    let marquee = standing.top() - Vec2::new(0.0, 24.0);
    assert_ne!(play::tile_of(iso::to_floor(marquee)), Tile::new(22, 34));
    let from = screen_at(&game, marquee);
    long_press(&mut game, from);
    assert_eq!(published_text(&game, "tool"), "move");
    assert_eq!(ui(&game).hover, Tile::new(22, 34), "the preview stays under the finger");
    // One tile along x is 32 pixels right and 16 pixels down on the screen.
    let one = (from.0 + 32.0, from.1 + 16.0);
    glide(&mut game, from, one);
    assert_eq!(ui(&game).hover, Tile::new(23, 34));
    let three = (from.0 + 96.0, from.1 + 48.0);
    glide(&mut game, one, three);
    assert_eq!(ui(&game).hover, Tile::new(25, 34));
    pointer(&mut game, 1, PointerPhase::Up, three);
    game.run(40.0);
    assert_eq!(objects(&game)[0].1, Tile::new(25, 34));
}

#[test]
fn a_second_finger_or_a_cancelled_contact_ends_a_carry_and_moves_nothing() {
    for cancelled in [false, true] {
        let mut game = with_cabinet();
        let (from, to) = (screen_of(&game, 22, 34), screen_of(&game, 25, 36));
        let revision = game.world().resource::<Arcade>().revision;
        long_press(&mut game, from);
        glide(&mut game, from, to);
        assert_eq!(ui(&game).hover, Tile::new(25, 36));
        if cancelled {
            pointer(&mut game, 1, PointerPhase::Cancel, to);
        } else {
            pointer(&mut game, 2, PointerPhase::Down, (60.0, 200.0));
        }
        game.run(40.0);
        let after = ui(&game);
        assert!(!after.ghost_dragging, "cancelled: {cancelled}");
        assert_eq!(after.hover, Tile::new(22, 34), "cancelled: {cancelled}");
        assert_eq!(objects(&game)[0].1, Tile::new(22, 34));
        assert_eq!(alpha_of(&game, "object-1"), 1.0);
        if !cancelled {
            pointer(&mut game, 1, PointerPhase::Up, to);
            pointer(&mut game, 2, PointerPhase::Up, (60.0, 200.0));
            game.run(40.0);
        }
        assert_eq!(objects(&game)[0].1, Tile::new(22, 34), "cancelled: {cancelled}");
        assert_eq!(game.world().resource::<Arcade>().revision, revision);
    }
}

#[test]
fn a_carry_at_the_border_of_the_canvas_scrolls_the_camera_and_the_preview_goes_on() {
    let mut game = with_cabinet();
    let from = screen_of(&game, 22, 34);
    long_press(&mut game, from);
    // 10 points from the right border of a canvas 390 points wide.
    let border = (380.0, from.1);
    glide(&mut game, from, border);
    let (camera_then, hover_then) = (camera(&game), ui(&game).hover);
    game.run(1_000.0);
    let (camera_now, hover_now) = (camera(&game), ui(&game).hover);
    let scrolled = camera_now.x - camera_then.x;
    assert!(scrolled > 200.0 && scrolled < 320.0, "{scrolled} pixels in a second");
    assert_eq!(camera_now.y, camera_then.y, "the finger is far from the top and the bottom");
    assert!(
        hover_now.x > hover_then.x && hover_now.y < hover_then.y,
        "the finger holds still and the floor moves under it: {hover_then:?} to {hover_now:?}"
    );
    // In the middle of the canvas the camera stays.
    glide(&mut game, border, (200.0, from.1));
    let still = camera(&game);
    game.run(500.0);
    assert_eq!(camera(&game), still);
    pointer(&mut game, 1, PointerPhase::Cancel, (200.0, from.1));
    game.run(40.0);
    assert_eq!(objects(&game)[0].1, Tile::new(22, 34));
}

struct Bench {
    arcade: Arcade,
    ui: Ui,
    rules: common::Rules,
    atlas: arcade_empire_logic::atlas::Atlas,
}

impl Bench {
    fn new() -> Self {
        let rules = common::rules();
        Self {
            arcade: Arcade::starter(&rules.tuning),
            ui: Ui::default(),
            rules,
            atlas: common::atlas(),
        }
    }

    fn table(&mut self) -> Table<'_> {
        Table {
            arcade: &mut self.arcade,
            ui: &mut self.ui,
            catalog: &self.rules.catalog,
            atlas: &self.atlas,
            tuning: &self.rules.tuning,
            perks: &self.rules.perks,
            tick: 0,
            focus: Tile::new(24, 36),
            feedback: Vec::new(),
        }
    }
}

#[test]
fn a_lift_keeps_the_point_of_the_item_that_the_finger_holds() {
    let mut bench = Bench::new();
    let id = bench.arcade.objects.add("cabinet_retro", Tile::new(22, 34), Rotation::new(1));
    // Empty floor lifts nothing.
    assert!(!bench.table().lift(iso::to_world(25.5, 37.5)));
    assert_eq!(bench.ui.tool, Tool::Inspect);
    // Another tool lifts nothing.
    bench.ui.tool = Tool::Erase;
    assert!(!bench.table().lift(iso::to_world(22.5, 34.5)));
    bench.ui.tool = Tool::Inspect;
    let mut table = bench.table();
    assert!(table.lift(iso::to_world(22.75, 34.25)));
    assert_eq!(table.feedback, [Feedback::Lifted { id }]);
    let rotation = Rotation::new(1);
    assert_eq!(bench.ui.tool, Tool::Move { id, rotation }, "the item keeps its rotation");
    assert_eq!(bench.ui.grab, [0.75, 0.25]);
    assert_eq!((bench.ui.selected, bench.ui.hover), (id, Tile::new(22, 34)));
    assert!(bench.ui.hovering && bench.ui.ghost_dragging);
    // The preview changes tile when the held point is nearer to the next tile.
    let mut table = bench.table();
    table.drag_ghost(iso::to_world(23.2, 34.25));
    assert_eq!(table.ui.hover, Tile::new(22, 34));
    table.drag_ghost(iso::to_world(23.3, 34.8));
    assert_eq!(table.ui.hover, Tile::new(23, 35));
    table.cancel_carry();
    assert!(!bench.ui.ghost_dragging);
    assert_eq!(bench.ui.hover, Tile::new(22, 34));
    assert_eq!(bench.arcade.objects.get(id).unwrap().at, Tile::new(22, 34));
    assert_eq!(bench.ui.tool, Tool::Move { id, rotation }, "the move tool stays for a tap");
    // A drop moves the item to the tile of the preview.
    bench.ui.ghost_dragging = true;
    let mut table = bench.table();
    table.drop_ghost(iso::to_world(24.75, 36.25));
    assert_eq!(bench.arcade.objects.get(id).unwrap().at, Tile::new(24, 36));
    assert_eq!(bench.ui.tool, Tool::Inspect);
    assert!(!bench.ui.ghost_dragging);
}

#[test]
fn a_drag_that_begins_on_the_preview_holds_it_where_the_finger_is() {
    let mut bench = Bench::new();
    bench.table().message(HudMessage::Place { item: "cabinet_retro".into() });
    let at = bench.ui.hover;
    let (catalog, atlas) = (&bench.rules.catalog, &bench.atlas);
    // The marquee of the preview is on its sprite, and far from its tile on the floor.
    let def = catalog.item("cabinet_retro").unwrap();
    let standing = pick::standing(atlas, def, at, Rotation::new(0)).unwrap();
    let marquee = standing.top() - Vec2::new(0.0, 24.0);
    let far = iso::to_world(at.x as f32 + 4.5, at.y as f32 + 0.5);
    assert!(play::point_on_ghost(&bench.arcade, &bench.ui, catalog, atlas, marquee));
    assert!(!play::point_on_ghost(&bench.arcade, &bench.ui, catalog, atlas, far));
    assert!(!play::grab_ghost(&bench.arcade, &mut bench.ui, catalog, atlas, far));
    assert!(!bench.ui.ghost_dragging);
    assert!(play::grab_ghost(&bench.arcade, &mut bench.ui, catalog, atlas, marquee));
    assert!(bench.ui.ghost_dragging);
    let held = iso::to_floor(marquee);
    assert_eq!(bench.ui.grab, [held.0 - at.x as f32, held.1 - at.y as f32]);
    let mut table = bench.table();
    table.drag_ghost(marquee);
    assert_eq!(table.ui.hover, at, "the preview does not jump to the tile under the finger");
    table.drag_ghost(marquee + Vec2::new(32.0, -16.0));
    assert_eq!(table.ui.hover, at.offset(1, 0));
}

#[test]
fn the_answer_for_the_preview_is_kept_until_the_layout_the_tool_the_tile_or_the_money_changes() {
    let mut bench = Bench::new();
    let catalog = common::catalog();
    bench.ui.tool = Tool::Place {
        item: "vending_soda".into(),
        rotation: Rotation::new(0),
    };
    bench.ui.hover = Tile::new(22, 34);
    bench.ui.hovering = true;
    let allowed = |bench: &Bench| play::ghost(&bench.arcade, &bench.ui, &catalog).unwrap().allowed;
    assert!(allowed(&bench));
    assert!(!bench.ui.ghost.known);
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    let kept = bench.ui.ghost.clone();
    assert!(kept.known && kept.allowed && kept.affordable);
    assert_eq!((kept.revision, kept.hover), (bench.arcade.revision, Tile::new(22, 34)));
    // A second tick with nothing new writes nothing.
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    assert_eq!(bench.ui.ghost, kept);
    // The kept answer is the answer: a wrong one shows that no search ran.
    bench.ui.ghost.allowed = false;
    assert!(!allowed(&bench));
    // Each part of the key asks the arcade again.
    bench.ui.hover = Tile::new(23, 34);
    assert!(allowed(&bench), "another tile");
    bench.ui.hover = Tile::new(22, 34);
    bench.ui.tool = Tool::Place {
        item: "vending_soda".into(),
        rotation: Rotation::new(1),
    };
    assert!(allowed(&bench), "another rotation");
    bench.ui.tool = kept.tool.clone();
    bench.arcade.revision += 1;
    assert!(allowed(&bench), "another layout");
    bench.arcade.revision -= 1;
    assert!(!allowed(&bench));
    bench.arcade.cash = 10;
    assert!(!allowed(&bench), "no money");
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    assert!(bench.ui.ghost.known && !bench.ui.ghost.affordable && !bench.ui.ghost.allowed);
    bench.arcade.cash = 600;
    assert!(allowed(&bench), "the money came back");
    // Without a preview nothing is kept.
    bench.ui.tool = Tool::Inspect;
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    assert!(!bench.ui.ghost.known);
}

#[test]
fn the_plan_of_the_wall_tool_is_kept_until_the_layout_or_the_edges_change() {
    let mut bench = Bench::new();
    let catalog = common::catalog();
    assert!(play::wall_preview(&bench.arcade, &bench.ui, &catalog).is_none());
    bench.table().message(HudMessage::Wall);
    let plan = play::wall_preview(&bench.arcade, &bench.ui, &catalog).unwrap().into_owned();
    let edge = Edge::new(24, 37, Side::North);
    assert_eq!((plan.asked.clone(), plan.edges.clone(), plan.present), (vec![edge], vec![edge], true));
    assert!(plan.refusal.is_empty() && plan.door.is_none());
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    assert_eq!(bench.ui.wall, plan);
    bench.ui.wall.refusal = "kept".into();
    let kept = play::wall_preview(&bench.arcade, &bench.ui, &catalog).unwrap();
    assert_eq!(kept.refusal, "kept", "no quote ran");
    bench.ui.hover_point = [24.5, 35.5];
    let moved = play::wall_preview(&bench.arcade, &bench.ui, &catalog).unwrap();
    assert_eq!(moved.asked, [Edge::new(24, 36, Side::North)]);
    assert!(moved.refusal.is_empty());
    // A run: the drag is the plan.
    bench.ui.dragging = true;
    bench.ui.drag_start = [21.5, 35.1];
    bench.ui.drag_end = [26.5, 35.2];
    let run = play::wall_preview(&bench.arcade, &bench.ui, &catalog).unwrap();
    assert_eq!(run.edges.len(), 6);
    // The plan of another tool is dropped.
    bench.ui.tool = Tool::Inspect;
    play::remember(&bench.arcade, &mut bench.ui, &catalog);
    assert!(!bench.ui.wall.known);
}

#[test]
fn the_last_tour_claim_crowns_the_career_once_and_keeps_the_arcade_playable() {
    use arcade_empire_logic::tour::{ALL, STAGES};

    let mut game = start();
    post(&mut game, "start 100000");
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = 25;
        arcade.tour.honors = ALL & !1;
        arcade.tour.stage = STAGES - 1;
    }
    post(&mut game, "tour spotlight");
    let prize = {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        let status = arcade.tour.hud(arcade.location, arcade.level);
        assert!(status.open && !status.ready && status.target > 0);
        arcade.tour.score = status.target;
        arcade.golden_tokens + status.tokens
    };
    post(&mut game, "tour claim");
    assert!(published_text(&game, "toast").contains("Empire Crown"));
    assert_eq!(game.world().resource::<Arcade>().tour.honors, ALL);
    post(&mut game, "tour claim");
    assert_eq!(game.world().resource::<Arcade>().golden_tokens, prize);
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 22, 34);
    assert_eq!(objects(&game).len(), 1);
    assert_eq!(game.world().resource::<Arcade>().tour.honors, ALL);
}
