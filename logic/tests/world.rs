mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::iso;
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::scene::{
    self, ComboMark, ContactShadow, Effects, EmoteBadge, Exterior, GlowPool,
    JackpotSprite, LayoutTile, LevelPip, LitterSprite, ObjectSprite, Sparkler, StaffWalker,
    TrafficCar,
};
use arcade_empire_logic::save::decode;
use arcade_empire_logic::tour;
use arcade_empire_logic::{
    Arcade, ArcadeEmpire, AudioGate, Player, COIN_GAP_TICKS, LEVEL_FANFARE,
};
use common::{
    atlas, camera, drag, drawn, pointer, post, published_number, published_text, start, start_at,
    tap, tap_tile, PHONE,
};
use exact_game::{
    Ambient, Camera, Component, Emitter, Entity, Environment, Offset, PointerPhase, Projection,
    Sim, Sprite, ToneMapping, Transform, Vec2, Vec3,
};

fn view_height(game: &Sim<ArcadeEmpire>) -> f32 {
    match game.world().require::<Camera>("camera").projection {
        Projection::Orthographic { height, .. } => height,
        Projection::Perspective => panic!("the camera must be orthographic"),
    }
}

/// The positions of the plot sprites that show any of the named atlas sprites.
fn drawn_any(game: &Sim<ArcadeEmpire>, names: &[String]) -> Vec<Vec3> {
    names.iter().flat_map(|name| drawn(game, name)).collect()
}

fn floor(game: &Sim<ArcadeEmpire>, style: &str) -> Vec<Vec3> {
    drawn_any(game, &scene::floor_names(style))
}

fn grass() -> Vec<String> {
    ["", ".1", ".2", ".3"]
        .iter()
        .map(|variant| format!("ground/grass{variant}"))
        .collect()
}

fn back_wall(game: &Sim<ArcadeEmpire>, part: &str) -> Vec<Vec3> {
    let names: Vec<String> = ["", ".1", ".2"]
        .iter()
        .map(|variant| format!("walls/brick/{part}{variant}"))
        .collect();
    drawn_any(game, &names)
}

/// The positions of the sprites around the plot that show the atlas sprite `name`.
fn outside(game: &Sim<ArcadeEmpire>, name: &str) -> Vec<Vec3> {
    let frame = atlas().find(name).unwrap().frame();
    let page = atlas().texture(atlas().find(name).unwrap().page).to_owned();
    game.world()
        .query::<(&Transform, &Sprite)>()
        .with::<Exterior>()
        .iter()
        .filter(|(_, (_, sprite))| sprite.frame == frame && sprite.texture == page)
        .map(|(_, (transform, _))| transform.position)
        .collect()
}

fn count<C: Component>(game: &Sim<ArcadeEmpire>) -> usize {
    game.world().query::<&C>().iter().count()
}

fn place(game: &mut Sim<ArcadeEmpire>, item: &str, tiles: &[(i32, i32)]) {
    post(game, &format!("tool place {item}"));
    for (x, y) in tiles {
        tap_tile(game, *x, *y);
    }
    post(game, "tool inspect");
}

fn sounds(game: &Sim<ArcadeEmpire>, name: &str) -> usize {
    game.world()
        .journal()
        .iter()
        .filter(|event| event.line.contains(&format!("sfx {name} ")))
        .count()
}

#[test]
fn a_new_game_draws_a_6_by_6_room_on_10_by_10_owned_land_in_a_48_by_48_plot() {
    let game = start();
    assert_eq!(floor(&game, "checker_purple").len(), 36);
    let walkway = drawn(&game, "ground/paver").len();
    assert_eq!(walkway, 9, "a path runs from the door to the street");
    assert_eq!(drawn(&game, "ground/lot").len(), 100 - 36 - 2);
    assert_eq!(drawn_any(&game, &grass()).len(), 48 * 48 - 100 - 7);
}

#[test]
fn floor_and_grass_tiles_take_their_variant_from_the_tile_and_keep_it() {
    let game = start();
    let variants: Vec<usize> = scene::floor_names("checker_purple")
        .iter()
        .map(|name| drawn(&game, name).len())
        .collect();
    assert!(
        variants.iter().filter(|count| **count > 0).count() >= 3,
        "{variants:?}"
    );
    let lawns: Vec<usize> = grass().iter().map(|name| drawn(&game, name).len()).collect();
    assert!(lawns.iter().all(|count| *count > 40), "{lawns:?}");
    let again = start();
    for name in scene::floor_names("checker_purple") {
        assert_eq!(drawn(&game, &name), drawn(&again, &name));
    }
}

#[test]
fn a_mat_lies_outside_the_entrance() {
    let game = start();
    let mat = drawn(&game, "world/mat");
    assert_eq!(mat.len(), 1);
    assert_eq!(mat[0].truncate(), iso::to_world(25.0, 40.0));
    let ground = drawn(&game, "ground/paver");
    assert!(ground.iter().all(|at| mat[0].z > at.z));
    assert!(ground
        .iter()
        .any(|at| at.truncate() == iso::to_world(25.0, 48.0)));
}

#[test]
fn a_floor_tile_is_drawn_with_its_south_corner_where_the_projection_puts_it() {
    let game = start();
    let floor = floor(&game, "checker_purple");
    let south_of_the_first_tile = iso::to_world(22.0, 34.0);
    assert!(floor.iter().any(|at| at.truncate() == south_of_the_first_tile));
    let lowest = floor.iter().map(|at| at.y).fold(f32::INFINITY, f32::min);
    assert_eq!(lowest, iso::to_world(27.0, 39.0).y);
}

#[test]
fn the_room_has_full_walls_at_the_back_curbs_at_the_front_and_one_gate() {
    let game = start();
    assert_eq!(back_wall(&game, "back_n").len(), 6);
    assert_eq!(back_wall(&game, "back_w").len(), 6);
    assert_eq!(drawn(&game, "walls/brick/curb_e").len(), 6);
    assert_eq!(drawn(&game, "walls/brick/curb_s").len(), 5);
    let gate = drawn(&game, "walls/brick/gate_s");
    assert_eq!(gate.len(), 1);
    assert_eq!(gate[0].truncate(), iso::to_world(25.0, 39.0));
}

#[test]
fn a_wall_is_drawn_in_front_of_the_floor_and_a_nearer_wall_in_front_of_a_farther_wall() {
    let game = start();
    let floor_z = floor(&game, "checker_purple")[0].z;
    let back = back_wall(&game, "back_n");
    let curbs = drawn(&game, "walls/brick/curb_s");
    assert!(back.iter().chain(&curbs).all(|wall| wall.z > floor_z));
    let nearest_back = back.iter().map(|at| at.z).fold(f32::MIN, f32::max);
    let farthest_curb = curbs.iter().map(|at| at.z).fold(f32::MAX, f32::min);
    assert!(farthest_curb > nearest_back);
    assert!(camera(&game).z > farthest_curb);
}

#[test]
fn the_camera_starts_over_the_middle_of_the_room() {
    let game = start();
    assert_eq!(camera(&game).truncate(), iso::to_world(24.0, 36.0));
}

#[test]
fn a_phone_starts_at_zoom_1_and_a_desktop_window_starts_closer() {
    assert_eq!(view_height(&start()), PHONE.y);
    let desktop = start_at(Vec2::new(1280.0, 800.0));
    assert_eq!(view_height(&desktop), 800.0 / 2.5);
}

#[test]
fn a_steady_drag_moves_the_floor_with_the_pointer_and_stops_when_held() {
    let mut game = start();
    let before = camera(&game);
    pointer(&mut game, 1, PointerPhase::Down, (200.0, 400.0));
    game.run(20.0);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let at = (200.0 + 60.0 * t, 400.0 - 50.0 * t);
        pointer(&mut game, 1, PointerPhase::Move, at);
        game.run(20.0);
    }
    game.run(200.0);
    pointer(&mut game, 1, PointerPhase::Up, (260.0, 350.0));
    game.run(20.0);
    assert_eq!(camera(&game), before + Vec3::new(-60.0, -50.0, 0.0));
}

#[test]
fn a_fast_flick_glides_and_a_touch_stops_it() {
    let mut game = start();
    let before = camera(&game);
    drag(&mut game, (200.0, 400.0), (260.0, 350.0));
    let at_lift = camera(&game);
    game.run(120.0);
    let after_glide = camera(&game);
    assert!(
        after_glide.x < at_lift.x - 10.0 && at_lift.x <= before.x - 60.0,
        "expected glide past lift: before={before:?} at_lift={at_lift:?} after={after_glide:?}"
    );
    pointer(&mut game, 2, PointerPhase::Down, (200.0, 400.0));
    game.run(20.0);
    let stopped = camera(&game);
    game.run(80.0);
    assert_eq!(camera(&game), stopped);
}

#[test]
fn a_tap_does_not_move_the_camera() {
    let mut game = start();
    let before = camera(&game);
    tap(&mut game, (200.0, 400.0));
    assert_eq!(camera(&game), before);
}

#[test]
fn two_contacts_that_move_apart_zoom_in() {
    let mut game = start();
    let before = view_height(&game);
    pointer(&mut game, 1, PointerPhase::Down, (150.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Down, (250.0, 400.0));
    game.run(20.0);
    pointer(&mut game, 1, PointerPhase::Move, (100.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Move, (300.0, 400.0));
    game.run(20.0);
    assert_eq!(view_height(&game), before / 2.0);
    pointer(&mut game, 1, PointerPhase::Up, (100.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Up, (300.0, 400.0));
    game.run(20.0);
    assert_eq!(view_height(&game), before / 2.0);
}

#[test]
fn the_camera_cannot_leave_the_plot() {
    let mut game = start();
    for _ in 0..12 {
        drag(&mut game, (40.0, 100.0), (380.0, 800.0));
    }
    let at = camera(&game);
    assert_eq!(at.x, iso::to_world(0.0, 48.0).x);
    assert_eq!(at.y, 0.0);
}

#[test]
fn the_world_is_lit_for_neon_with_bloom_and_no_tone_curve() {
    let game = start();
    let environment = game.world().resource::<Environment>();
    assert_eq!(environment.tone_mapping, ToneMapping::None);
    assert!(environment.fog.is_none());
    let bloom = environment.bloom.unwrap();
    assert_eq!((bloom.threshold, bloom.intensity, bloom.radius), (1.0, 0.16, 1.4));
}

#[test]
fn streets_pavements_and_gardens_surround_the_plot() {
    let game = start();
    let (first, last) = (scene::EXTERIOR_MIN, scene::EXTERIOR_MAX);
    let side = (last - first + 1) as usize;
    let ground: usize = grass()
        .iter()
        .map(String::as_str)
        .chain([
            "ground/paver",
            "ground/asphalt",
            "ground/road_dash_x",
            "ground/road_dash_y",
            "ground/crosswalk_x",
            "ground/crosswalk_y",
        ])
        .map(|name| outside(&game, name).len())
        .sum();
    assert_eq!(ground, side * side - 48 * 48, "one ground sprite a tile");
    assert_eq!(outside(&game, "ground/crosswalk_x").len(), 3);
    assert_eq!(outside(&game, "ground/crosswalk_y").len(), 3);
    let dashes = outside(&game, "ground/road_dash_x");
    assert_eq!(dashes.len(), side - 5);
    assert!(dashes
        .iter()
        .any(|at| at.truncate() == iso::to_world(11.0, 52.0)));
    assert_eq!(outside(&game, "ground/road_dash_y").len(), side - 5);
    for colour in ["red", "blue", "gold", "mint"] {
        for rot in 0..4 {
            let name = format!("world/car_{colour}.{rot}");
            assert!(outside(&game, &name).is_empty(), "no static car is parked in a lane: {name}");
        }
    }
    assert!(outside(&game, "world/tree_a").len() + outside(&game, "world/tree_b").len() > 40);
    assert_eq!(outside(&game, "world/hedge").len(), 2 * side - 11, "the far side of both streets");
    let south_lips: usize = ["world/lip_grass_s", "world/lip_grass_s.1", "world/lip_paver_s", "world/lip_road_s"]
        .into_iter()
        .map(|name| outside(&game, name).len())
        .sum();
    let east_lips: usize = ["world/lip_grass_e", "world/lip_grass_e.1", "world/lip_paver_e", "world/lip_road_e"]
        .into_iter()
        .map(|name| outside(&game, name).len())
        .sum();
    assert_eq!(south_lips, side, "every front-left edge tile has an earth lip");
    assert_eq!(east_lips, side, "every front-right edge tile has an earth lip");
    assert_eq!(outside(&game, "world/lip_paver_s").len(), 2);
    assert_eq!(outside(&game, "world/lip_paver_e").len(), 2);
    assert_eq!(outside(&game, "world/lip_road_s").len(), 3);
    assert_eq!(outside(&game, "world/lip_road_e").len(), 3);
    assert!(outside(&game, "world/planter").is_empty(), "the park has trees and no planters");
    assert!(drawn(&game, "ground/asphalt").is_empty(), "no street on the plot");
    // The kerb is drawn with the plot, because an entrance clears its walkway.
    for kerb in ["world/lamp", "world/bench_out", "world/bench_out_e"] {
        assert!(outside(&game, kerb).is_empty(), "{kerb}");
    }
    assert_eq!(drawn(&game, "world/lamp").len(), 16 + 2, "8 on each kerb, 2 at the walkway");
    assert_eq!(drawn(&game, "world/bench_out").len(), 4);
    assert_eq!(drawn(&game, "world/bench_out_e").len(), 4);
    assert_eq!(drawn(&game, "world/planter").len(), 5 + 4, "5 corners, 4 at the walkway");
}

/// The tile of a prop that is drawn at a position: the prop's south corner is on it.
fn tile_under(at: Vec3) -> Tile {
    let (x, y) = iso::to_floor(at.truncate());
    Tile::new(x.round() as i32 - 1, y.round() as i32 - 1)
}

/// Every sprite of the game that shows one of the named atlas sprites, on the plot or around it.
fn anywhere(game: &Sim<ArcadeEmpire>, name: &str) -> Vec<Vec3> {
    let mut found = drawn(game, name);
    found.extend(outside(game, name));
    found
}

fn layout_at(game: &Sim<ArcadeEmpire>, name: &str, x: i32, y: i32) -> bool {
    drawn(game, name).iter().any(|at| tile_under(*at) == Tile::new(x, y))
}

#[test]
fn every_bench_stands_on_the_pavement_next_to_the_plot_and_none_on_grass() {
    let mut game = start();
    game.world_mut().resource_mut::<Arcade>().cash = 100_000;
    let edge = Arcade::PLOT_SIZE;
    let check = |game: &Sim<ArcadeEmpire>| {
        let front: Vec<Tile> = anywhere(game, "world/bench_out").into_iter().map(tile_under).collect();
        let side: Vec<Tile> = anywhere(game, "world/bench_out_e").into_iter().map(tile_under).collect();
        assert!(!front.is_empty() && !side.is_empty());
        for bench in &front {
            assert_eq!(bench.y, edge, "{bench:?}");
            assert!(bench.x % 8 == 4 && (0..edge).contains(&bench.x), "{bench:?}");
        }
        for bench in &side {
            assert_eq!(bench.x, edge, "{bench:?}");
            assert!(bench.y % 8 == 4 && (0..edge).contains(&bench.y), "{bench:?}");
        }
        for bench in front.iter().chain(&side) {
            assert_eq!(scene::exterior_ground(bench.x, bench.y), "ground/paver", "{bench:?}");
        }
        // Every grass tile, on the plot and around it, holds a tree, a hedge or nothing.
        for name in ["world/lamp", "world/planter"] {
            for at in outside(game, name) {
                let tile = tile_under(at);
                assert_ne!(scene::exterior_ground(tile.x, tile.y), "ground/grass", "{name}");
            }
        }
    };
    check(&game);
    // More land and a second room change the yard, and the benches stay on the pavement.
    post(&mut game, "tool floor checker_purple");
    let (from, to) = (common::screen_of(&game, 27, 36), common::screen_of(&game, 30, 38));
    drag(&mut game, from, to);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 36 + 12);
    check(&game);
}

#[test]
fn the_row_of_pavement_that_guests_walk_on_and_the_lanes_of_the_streets_are_clear() {
    let game = start();
    let edge = Arcade::PLOT_SIZE;
    for along in scene::EXTERIOR_MIN..=scene::EXTERIOR_MAX {
        for across in edge + 1..=edge + 4 {
            assert_eq!(scene::exterior_prop(along, across), None, "({along}, {across})");
            assert_eq!(scene::exterior_prop(across, along), None, "({across}, {along})");
        }
    }
    // Nothing of the plot's layout stands there either.
    let props = ["world/lamp", "world/planter", "world/bench_out", "world/bench_out_e", "world/hedge"];
    for name in props {
        for at in anywhere(&game, name) {
            let tile = tile_under(at);
            let clear = |along: i32| !(edge + 1..=edge + 4).contains(&along);
            assert!(clear(tile.x) && clear(tile.y), "{name} at {tile:?}");
        }
    }
}

#[test]
fn an_entrance_clears_its_walkway_on_the_kerb_and_gets_planters_and_lamps_beside_it() {
    let mut game = start();
    let edge = Arcade::PLOT_SIZE;
    // The first door is in column 24. The kerb is clear there, with a planter on each side.
    for name in ["world/lamp", "world/planter", "world/bench_out"] {
        assert!(!layout_at(&game, name, 24, edge), "{name}");
    }
    assert!(layout_at(&game, "world/planter", 23, edge) && layout_at(&game, "world/planter", 25, edge));
    // The lot ends at row 40. Planters stand where the walkway leaves it, and lamps follow.
    for x in [23, 25] {
        assert!(layout_at(&game, "world/planter", x, 41), "{x}");
        assert!(layout_at(&game, "world/lamp", x, 43));
        assert!(!layout_at(&game, "world/lamp", x, 47), "the kerb has planters here");
    }
    // Column 26 has a lamp on the kerb until a second door opens there.
    assert!(layout_at(&game, "world/lamp", 26, edge));
    let lights = |game: &Sim<ArcadeEmpire>| -> usize {
        let mut sprites = game.world().query::<&Sprite>().with::<LayoutTile>();
        sprites.iter().filter(|(_, sprite)| sprite.texture == "glow.tex").count()
    };
    assert_eq!(lights(&game), 2 * drawn(&game, "world/lamp").len());
    {
        let (catalog, tuning) = (common::catalog(), common::tuning());
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        let door = Command::SetDoor {
            edge: Edge::new(26, 39, Side::North),
            open: true,
        };
        arcade.apply(&catalog, &tuning, door).unwrap();
    }
    game.run(40.0);
    assert!(!layout_at(&game, "world/lamp", 26, edge), "the walkway crosses the kerb here");
    assert!(layout_at(&game, "world/planter", 25, edge) && layout_at(&game, "world/planter", 27, edge));
    assert!(!layout_at(&game, "world/planter", 24, edge) && !layout_at(&game, "world/planter", 26, edge));
    assert_eq!(lights(&game), 2 * drawn(&game, "world/lamp").len(), "a lamp takes its lights along");
    // A door to the side street clears its row of the side kerb.
    assert!(layout_at(&game, "world/bench_out_e", edge, 36));
    {
        let (catalog, tuning) = (common::catalog(), common::tuning());
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        let door = Command::SetDoor {
            edge: Edge::new(27, 36, Side::West),
            open: true,
        };
        arcade.apply(&catalog, &tuning, door).unwrap();
    }
    game.run(40.0);
    assert!(!layout_at(&game, "world/bench_out_e", edge, 36));
    assert!(layout_at(&game, "world/planter", edge, 35) && layout_at(&game, "world/planter", edge, 37));
}

#[test]
fn earning_the_last_district_adds_its_trophy_and_the_crown_beside_the_entrance() {
    let mut game = start();
    let districts = arcade_empire_logic::empire::DISTRICTS.len();
    let trophy = |game: &Sim<ArcadeEmpire>, i| drawn(game, &format!("trophies/{i}"));
    assert!(drawn(&game, "trophies/crown").is_empty());
    assert!((0..districts).all(|i| trophy(&game, i).is_empty()));

    let rules = common::rules();
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = rules.tuning.max_level;
        arcade.tour.honors = tour::ALL & !1;
        arcade.tour.stage = tour::STAGES - 1;
        arcade.tour.route = tour::HOUSE;
        arcade.tour.bonus = arcade.tour.hud(arcade.location, arcade.level).house_target;
        arcade.revision += 1;
    }
    game.run(40.0);
    assert!(drawn(&game, "trophies/crown").is_empty());
    assert!(trophy(&game, 0).is_empty());
    assert!((1..districts).all(|i| trophy(&game, i).len() == 1));

    let plot = game.world().resource::<Arcade>().plot.clone();
    game.world_mut().resource_mut::<Arcade>()
        .manage(&rules.catalog, &rules.tuning, &rules.perks, Order::ClaimTour).unwrap();
    game.run(40.0);
    assert_eq!(game.world().resource::<Arcade>().plot, plot);
    assert_eq!(count::<ObjectSprite>(&game), 0);
    let case = |game: &Sim<ArcadeEmpire>| {
        let crown = drawn(game, "trophies/crown");
        assert_eq!(crown.len(), 1);
        let mut sites = vec![tile_under(crown[0])];
        for i in 0..districts {
            let crest = trophy(game, i);
            assert_eq!(crest.len(), 1);
            assert!(crest[0].z < crown[0].z);
            sites.push(tile_under(crest[0]));
        }
        for tile in &sites {
            assert!(!game.world().resource::<Arcade>().plot.is_owned(*tile));
            assert!(!layout_at(game, "ground/paver", tile.x, tile.y));
            let props = game.world().query::<&LayoutTile>().iter()
                .filter(|(_, part)| part.tile == *tile && part.kind == scene::LayoutKind::Prop)
                .count();
            assert_eq!(props, 1, "no duplicate prop or stray lamp lights on {tile:?}");
        }
        sites
    };
    let sites = case(&game);
    assert!(sites.contains(&Tile::new(25, 41)), "a trophy replaces a planter");
    assert!(!layout_at(&game, "world/lamp", 25, 43));
    apply(&mut game, Command::SetDoor {
        edge: Edge::new(25, 39, Side::North),
        open: true,
    });
    game.run(40.0);
    assert!(layout_at(&game, "ground/paver", 25, 41));
    assert!(!case(&game).contains(&Tile::new(25, 41)));
}

#[test]
fn the_street_plan_puts_roads_crossings_and_props_where_the_design_says() {
    // The pavement is the first two rows outside the plot, and the road the next three.
    let edge = Arcade::PLOT_SIZE;
    assert_eq!(edge, 48);
    assert_eq!(scene::EXTERIOR_MAX, edge + 6);
    assert_eq!(scene::exterior_ground(5, edge), "ground/paver");
    assert_eq!(scene::exterior_ground(5, edge + 1), "ground/paver");
    assert_eq!(scene::exterior_ground(5, edge + 2), "ground/asphalt");
    assert_eq!(scene::exterior_ground(5, edge + 3), "ground/road_dash_x");
    assert_eq!(scene::exterior_ground(5, edge + 5), "ground/grass");
    assert_eq!(scene::exterior_ground(edge, 5), "ground/paver");
    assert_eq!(scene::exterior_ground(edge + 3, 5), "ground/road_dash_y");
    assert_eq!(scene::exterior_ground(edge + 5, 5), "ground/grass");
    for step in 2..=4 {
        assert_eq!(scene::exterior_ground(edge + step, edge + step), "ground/asphalt");
    }
    assert_eq!(scene::exterior_ground(edge + 1, edge + 3), "ground/crosswalk_x");
    assert_eq!(scene::exterior_ground(edge + 3, edge + 1), "ground/crosswalk_y");
    assert_eq!(scene::exterior_ground(-3, -3), "ground/grass");
    // The kerb: a lamp every 6 tiles, a bench every 8, and a planter at each corner.
    let prop = |x: i32, y: i32| scene::exterior_prop(x, y).map(|(name, _, _)| name);
    for along in [2, 8, 14, 20, 26, 32, 38, 44] {
        assert_eq!(prop(along, edge), Some("world/lamp"), "{along}");
        assert_eq!(prop(edge, along), Some("world/lamp"), "{along}");
    }
    for along in [4, 12, 28, 36] {
        assert_eq!(prop(along, edge), Some("world/bench_out"), "{along}");
        assert_eq!(prop(edge, along), Some("world/bench_out_e"), "{along}");
    }
    for corner in [(0, edge), (edge - 1, edge), (edge, 0), (edge, edge - 1), (edge, edge)] {
        assert_eq!(prop(corner.0, corner.1), Some("world/planter"), "{corner:?}");
    }
    let planters = (scene::EXTERIOR_MIN..=scene::EXTERIOR_MAX)
        .flat_map(|y| (scene::EXTERIOR_MIN..=scene::EXTERIOR_MAX).map(move |x| (x, y)))
        .filter(|(x, y)| prop(*x, *y) == Some("world/planter"))
        .count();
    assert_eq!(planters, 5, "planters stand at the corners of the kerb and nowhere else");
    assert_eq!(prop(-3, edge), None, "the kerb beside the park is bare");
    assert_eq!(scene::exterior_prop(9, edge + 2), None, "no car is parked in a lane");
    assert_eq!(scene::exterior_prop(edge + 2, 16), None);
    assert_eq!(scene::exterior_prop(10, edge + 6), Some(("world/hedge", 1, 1)));
    assert_eq!(scene::exterior_prop(edge + 3, edge + 6), None, "the road stays open");
    // The park behind the plot has trees and nothing else.
    for y in scene::EXTERIOR_MIN..edge {
        for x in scene::EXTERIOR_MIN..edge {
            if x < 0 || y < 0 {
                let tree = prop(x, y);
                assert!(matches!(tree, None | Some("world/tree_a" | "world/tree_b")), "{tree:?}");
            }
        }
    }
    for along in scene::EXTERIOR_MIN..edge {
        assert_eq!(scene::exterior_prop(-1, along), None, "clear of the plot");
        assert_eq!(scene::exterior_prop(along, -1), None, "clear of the plot");
    }
}

#[test]
fn every_lamp_throws_a_warm_pool_of_light_on_the_pavement() {
    let game = start();
    let lamps = drawn(&game, "world/lamp");
    assert_eq!(lamps.len(), 18);
    let pools: Vec<(Vec3, Vec2)> = game
        .world()
        .query::<(&Transform, &Sprite)>()
        .with::<LayoutTile>()
        .iter()
        .filter(|(_, (_, sprite))| sprite.texture == "glow.tex")
        .map(|(_, (transform, sprite))| (transform.position, sprite.size))
        .collect();
    assert_eq!(pools.len(), 2 * lamps.len(), "a pool and a halo each");
    let on_the_ground = pools.iter().filter(|(at, _)| at.z < -9.0).count();
    assert_eq!(on_the_ground, lamps.len());
}

#[test]
fn a_layout_change_leaves_the_neighbourhood_alone() {
    let mut game = start();
    let ring = |game: &Sim<ArcadeEmpire>| -> Vec<Entity> {
        game.world()
            .query::<&Exterior>()
            .iter()
            .map(|(entity, _)| entity)
            .collect()
    };
    let before = ring(&game);
    assert!(before.len() > 800);
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    post(&mut game, "tool floor checker_purple");
    tap_tile(&mut game, 27, 33);
    assert_eq!(ring(&game), before);
}

#[test]
fn a_glowing_machine_lights_the_floor_and_every_item_casts_a_shadow() {
    let mut game = start();
    assert_eq!((count::<GlowPool>(&game), count::<ContactShadow>(&game)), (0, 0));
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    place(&mut game, "plant_palm", &[(24, 36)]);
    assert_eq!(count::<GlowPool>(&game), 1, "a palm does not glow");
    assert_eq!(count::<ContactShadow>(&game), 2);
    let pool = game.world().query::<(&GlowPool, &Transform, &Sprite)>().iter().next().map(
        |(_, (_, transform, sprite))| (transform.position, sprite.size, sprite.color.0),
    );
    let (at, size, color) = pool.unwrap();
    assert_eq!(at.truncate(), iso::to_world(22.5, 34.5));
    assert_eq!(size, Vec2::new(88.0, 44.0));
    assert_eq!(color[3], 0.38);
    assert!(at.z > -10.0 && at.z < -9.0);

    game.world_mut()
        .resource_mut::<Arcade>()
        .hype
        .trigger_fever_now();
    game.run(100.0);
    let lit = game
        .world()
        .query::<(&GlowPool, &Sprite)>()
        .iter()
        .next()
        .map(|(_, (_, sprite))| sprite.color.0)
        .unwrap();
    assert_eq!(lit[3], 0.55);
    assert!(lit[2] > 1.0, "a Fever makes the light bright enough to bloom");
}

#[test]
fn a_frequently_played_machine_keeps_its_light_and_normal_tint() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    game.world_mut().resource_mut::<Arcade>().objects.get_mut(1).unwrap().uses = 10_000;
    game.run(50.0);
    assert_eq!(count::<GlowPool>(&game), 1);
    assert_eq!(game.world().require::<Sprite>("object-1").color.0, [1.0; 4]);
}

#[test]
fn a_machine_shows_a_star_for_each_level_above_the_first_and_a_crown_at_the_top() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    place(&mut game, "plant_palm", &[(24, 36)]);
    assert_eq!(count::<LevelPip>(&game), 0);
    let level = |game: &mut Sim<ArcadeEmpire>, id: u32, level: u8| {
        game.world_mut()
            .resource_mut::<Arcade>()
            .objects
            .get_mut(id)
            .unwrap()
            .level = level;
        game.run(50.0);
    };
    level(&mut game, 1, 2);
    assert_eq!(count::<LevelPip>(&game), 1);
    level(&mut game, 1, 4);
    assert_eq!(count::<LevelPip>(&game), 3);
    level(&mut game, 1, 5);
    let crown = atlas().find("fx/crown_pip").unwrap().frame();
    let pips: Vec<([u16; 4], [f32; 4])> = game
        .world()
        .query::<(&LevelPip, &Sprite)>()
        .iter()
        .map(|(_, (_, sprite))| (sprite.frame, sprite.color.0))
        .collect();
    assert_eq!(pips, [(crown, [1.3, 1.15, 0.5, 1.0])]);
    level(&mut game, 2, 5);
    assert_eq!(count::<LevelPip>(&game), 1, "a palm has no levels");
}

#[test]
fn the_first_retro_row_is_celebrated_with_marks_notes_sparkles_and_a_banner() {
    let mut game = start();
    game.take_messages();
    // At the top level the combo's experience starts no level fanfare.
    game.world_mut().resource_mut::<Arcade>().level = common::tuning().max_level;
    game.world_mut().resource_mut::<Arcade>().cash = 5_000;
    place(&mut game, "cabinet_retro", &[(21, 33), (22, 33)]);
    assert_eq!(count::<ComboMark>(&game), 0);
    assert_eq!(published_number(&game, "combo_seq"), 0.0);
    place(&mut game, "cabinet_retro", &[(23, 33)]);
    assert_eq!(count::<ComboMark>(&game), 3);
    assert_eq!(published_text(&game, "combo_name"), "Retro Row");
    assert_eq!(published_text(&game, "combo_bonus"), "+20% pay");
    assert_eq!(published_number(&game, "combo_seq"), 1.0);
    assert_eq!(published_number(&game, "combos_found"), 1.0);
    assert_eq!(published_number(&game, "golden_tokens"), 2.0);
    assert!(game.take_messages().contains(&"haptic success".to_owned()));
    game.run(300.0);
    // The combo's three notes play 4 ticks apart. The first plays in the tick of the layout
    // change. The scene writes only the sprites that changed, so the journal keeps the note.
    let note_ticks: Vec<u64> = ["note_c5", "note_e5", "note_g5"]
        .iter()
        .map(|note| {
            assert_eq!(sounds(&game, note), 1, "{note}");
            let journal = game.world().journal();
            let line = journal
                .iter()
                .find(|event| event.line.contains(&format!("sfx {note} ")));
            line.unwrap().tick
        })
        .collect();
    assert_eq!([note_ticks[1] - note_ticks[0], note_ticks[2] - note_ticks[1]], [4, 4]);
    assert_eq!(
        arcade_empire_logic::COMBO_FANFARE,
        [("note_c5", 0), ("note_e5", 4), ("note_g5", 8)]
    );
    assert_eq!(sounds(&game, "note_c6"), 0);
    let sparkles: u64 = game
        .world()
        .query::<(&Sparkler, &Emitter)>()
        .iter()
        .map(|(_, (_, emitter))| emitter.state.bursts)
        .sum();
    assert!(sparkles >= 3, "{sparkles} bursts");
    game.run(4_000.0);
    assert_eq!(count::<ComboMark>(&game), 3, "the marks stay with the combo");
    let shown = game.world().published("combo_show").unwrap();
    assert_eq!(shown.as_bool(), Some(false));
}

#[test]
fn the_sparkle_emitters_are_ambient_and_wait_without_emitting() {
    let game = start();
    let waiting: Vec<(f32, u32)> = game
        .world()
        .query::<(&Sparkler, &Emitter)>()
        .with::<Ambient>()
        .iter()
        .map(|(_, (_, emitter))| (emitter.rate, emitter.state.alive))
        .collect();
    assert_eq!(waiting, [(0.0, 0); 9]);
}

#[test]
fn hired_staff_walk_the_floor_and_leave_when_dismissed() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = 3;
        arcade.cash = 5_000;
    }
    assert_eq!(count::<StaffWalker>(&game), 0);
    post(&mut game, "hire host");
    post(&mut game, "hire cleaner");
    game.run(100.0);
    assert_eq!(count::<StaffWalker>(&game), 2);
    let arcade = game.world().resource::<Arcade>();
    for member in &arcade.staff.members {
        let drawn = game
            .world()
            .require::<Transform>(format!("staff-{}", member.id).as_str())
            .position;
        assert_eq!(drawn.truncate(), iso::to_world(member.x, member.y));
    }
    let atlas = atlas();
    let host = atlas.find("people/host/idle.0.0").unwrap();
    let texture = atlas.texture(host.page).to_owned();
    assert_eq!(game.world().require::<Sprite>("staff-1").texture, texture);
    assert_eq!(count::<ContactShadow>(&game), 3, "the machine and two people");
    drop(arcade);
    post(&mut game, "dismiss host");
    game.run(100.0);
    assert_eq!(count::<StaffWalker>(&game), 1);
}

#[test]
fn a_cleaner_at_work_shows_the_work_frames() {
    let mut game = start();
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = 3;
        arcade.cash = 5_000;
        assert!(arcade.staff.drop_litter(Tile::new(24, 36), 10));
    }
    post(&mut game, "hire cleaner");
    let atlas = atlas();
    let work: Vec<_> = (0..2)
        .flat_map(|back| atlas.frames("people/cleaner", "work", back))
        .map(|frame| frame.frame())
        .collect();
    assert_eq!(work.len(), 4);
    let mut worked = false;
    for _ in 0..200 {
        game.run(100.0);
        let arcade = game.world().resource::<Arcade>();
        if arcade.staff.members[0].is_working() {
            let frame = game.world().require::<Sprite>("staff-1").frame;
            assert!(work.contains(&frame));
            worked = true;
        }
        if arcade.staff.litter.is_empty() {
            break;
        }
    }
    assert!(worked, "the cleaner never reached the litter");
    assert!(game.world().resource::<Arcade>().staff.litter.is_empty());
}

#[test]
fn litter_and_waiting_jackpots_are_drawn_and_a_tap_takes_the_jackpot() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    {
        let until_tick = game.world().tick() + 6_000;
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.staff.drop_litter(Tile::new(24, 36), 10);
        arcade.staff.drop_litter(Tile::new(25, 36), 10);
        arcade.last_pop_id = 1;
        arcade.pops.push(Pop {
            id: 1,
            object: 1,
            tile: Tile::new(22, 35),
            amount: 100,
            until_tick,
        });
    }
    game.run(50.0);
    assert_eq!(count::<LitterSprite>(&game), 2);
    assert_eq!(count::<JackpotSprite>(&game), 1);
    let star = game.world().require::<Sprite>("jackpot-1").color.0;
    assert_eq!(star, [1.45, 1.2, 0.4, 1.0]);
    let above = game.world().require::<Transform>("jackpot-1").position;
    let machine = game.world().require::<Transform>("object-1").position;
    assert!(above.y > machine.y + 40.0 && above.z > machine.z);
    tap_tile(&mut game, 22, 34);
    assert_eq!(count::<JackpotSprite>(&game), 0);
    game.run(300.0);
    for note in ["note_e5", "note_g5", "note_c6"] {
        assert_eq!(sounds(&game, note), 1, "{note}");
    }
    assert!(game.world().resource::<Effects>().shake_strength > 0.0);
}

#[test]
fn a_customer_with_an_emote_has_it_above_the_head() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(21, 33), (23, 33)]);
    let mut seen = 0;
    for _ in 0..90 {
        game.run(1_000.0);
        let tick = game.world().tick();
        let arcade = game.world().resource::<Arcade>();
        let wanted = arcade
            .crowd
            .customers
            .iter()
            .filter(|customer| customer.emote.is_some_and(|(_, until)| tick < until))
            .count();
        assert_eq!(count::<EmoteBadge>(&game), wanted);
        seen += wanted;
    }
    assert!(seen > 0, "no customer showed an emote in 90 seconds");
}

#[test]
fn the_camera_shake_is_small_fades_and_ends() {
    let mut effects = Effects::default();
    assert_eq!(effects.shake_at(10), Vec2::ZERO);
    effects.shake(100, 9.0, 20);
    assert_eq!(effects.shake_strength, 3.0, "never more than 3 pixels");
    let early = effects.shake_at(101).length();
    let late = effects.shake_at(118).length();
    assert!(early > 0.0 && early <= 3.0 && late < 1.0, "{early} then {late}");
    assert_eq!(effects.shake_at(120), Vec2::ZERO);
    assert_eq!(effects.shake_at(99), Vec2::ZERO);
    effects.shake(105, 1.0, 20);
    assert_eq!(effects.shake_strength, 3.0, "a stronger shake is kept");
}

#[test]
fn a_shake_moves_the_drawn_camera_and_not_the_simulated_one() {
    let mut game = start();
    let before = camera(&game);
    let tick = game.world().tick();
    game.world_mut()
        .resource_mut::<Effects>()
        .shake(tick, 3.0, 30);
    game.run(100.0);
    assert_eq!(camera(&game), before);
    let offset = game.world().get::<exact_game::Offset>("camera");
    assert!(offset.is_some_and(|offset| offset.0.position.truncate() != Vec2::ZERO));
    game.run(1_000.0);
    assert!(game.world().get::<exact_game::Offset>("camera").is_none());
}

#[test]
fn coins_tickets_and_pulses_wait_for_their_turn_and_a_fanfare_silences_a_coin() {
    let mut gate = AudioGate::default();
    assert!(gate.admits("coin", 10, false));
    assert!(!gate.admits("coin", 10 + COIN_GAP_TICKS - 1, false));
    assert!(gate.admits("coin", 10 + COIN_GAP_TICKS, false));
    assert!(!gate.admits("coin", 100, true), "a fanfare note plays");
    assert!(gate.admits("coin", 100, false));
    assert!(gate.admits("ticket", 10, false) && !gate.admits("ticket", 21, false));
    assert!(gate.admits("ticket", 22, true));
    assert!(gate.admits("fever_pulse", 30, false) && !gate.admits("fever_pulse", 59, false));
    assert!(gate.admits("fever_pulse", 60, false));
    assert!(gate.admits("place", 5, true) && gate.admits("place", 5, true));

    gate.fanfare(200, &LEVEL_FANFARE);
    assert_eq!(gate.queue.len(), 4);
    assert_eq!(gate.due(199), []);
    assert_eq!(gate.due(200), [("note_c5".to_owned(), 1.0)]);
    assert_eq!(gate.due(204), []);
    assert_eq!(
        gate.due(210),
        [("note_e5".to_owned(), 1.0), ("note_g5".to_owned(), 1.0)]
    );
    assert_eq!(gate.due(215), [("note_c6".to_owned(), 1.0)]);
    assert!(gate.queue.is_empty());
}

#[test]
fn coin_sounds_in_an_open_arcade_are_at_least_six_ticks_apart() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(21, 33), (23, 33), (25, 33), (21, 36)]);
    game.run(120_000.0);
    let coins: Vec<u64> = game
        .world()
        .journal()
        .iter()
        .filter(|event| event.line.contains("sfx coin "))
        .map(|event| event.tick)
        .collect();
    assert!(coins.len() >= 3, "{} coin sounds", coins.len());
    assert!(coins.windows(2).all(|pair| pair[1] - pair[0] >= COIN_GAP_TICKS));
}

#[test]
fn a_new_level_plays_four_notes_five_ticks_apart_and_shows_what_it_unlocks() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(21, 33), (23, 33)]);
    let mut level = 1.0;
    for _ in 0..300 {
        game.run(1_000.0);
        level = published_number(&game, "level");
        if level >= 2.0 {
            break;
        }
    }
    assert_eq!(level, 2.0);
    assert_eq!(published_number(&game, "level_up_seq"), 1.0);
    assert_eq!(published_number(&game, "level_up_to"), 2.0);
    assert!(published_text(&game, "level_up_unlocks").contains("Host"));
    game.run(500.0);
    let notes: Vec<u64> = ["note_c5", "note_e5", "note_g5", "note_c6"]
        .iter()
        .map(|note| {
            let journal = game.world().journal();
            let line = journal
                .iter()
                .rev()
                .find(|event| event.line.contains(&format!("sfx {note} ")));
            line.unwrap_or_else(|| panic!("{note} did not play")).tick
        })
        .collect();
    assert_eq!(
        notes.iter().map(|tick| tick - notes[0]).collect::<Vec<_>>(),
        [0, 5, 10, 15]
    );
    assert!(game.take_messages().contains(&"haptic success".to_owned()));
}

#[test]
fn a_busy_arcade_with_staff_litter_levels_and_a_jackpot_restores_in_a_fresh_process() {
    let mut game = start();
    game.world_mut().resource_mut::<Arcade>().cash = 5_000;
    place(&mut game, "cabinet_retro", &[(21, 33), (22, 33), (23, 33)]);
    place(&mut game, "vending_soda", &[(25, 33)]);
    {
        let until_tick = game.world().tick() + 900;
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = 3;
        arcade.cash = 5_000;
        arcade.objects.get_mut(1).unwrap().level = 3;
        arcade.staff.drop_litter(Tile::new(24, 36), 10);
        arcade.last_pop_id = 1;
        arcade.pops.push(Pop {
            id: 1,
            object: 1,
            tile: Tile::new(21, 34),
            amount: 80,
            until_tick,
        });
        arcade.hype.trigger_fever_now();
    }
    post(&mut game, "hire cleaner");
    post(&mut game, "hire host");
    game.run(8_000.0);
    assert_eq!(count::<StaffWalker>(&game), 2);
    assert!(count::<LevelPip>(&game) == 2 && count::<JackpotSprite>(&game) >= 1);
    let saved = game.save().unwrap();
    let mut fresh = start();
    fresh.restore(&saved).unwrap();
    assert_eq!(fresh.world().hash(), game.world().hash());
    assert_eq!(count::<Exterior>(&fresh), count::<Exterior>(&game));
    game.run(20_000.0);
    fresh.run(20_000.0);
    assert_eq!(fresh.world().hash(), game.world().hash());
    assert_eq!(count::<JackpotSprite>(&fresh), count::<JackpotSprite>(&game));
    assert_eq!(count::<StaffWalker>(&fresh), 2);
}

#[test]
fn the_same_seed_and_the_same_taps_give_the_same_world() {
    let run = || {
        let mut game = start();
        place(&mut game, "cabinet_retro", &[(21, 33), (22, 33), (23, 33)]);
        game.world_mut()
            .resource_mut::<Arcade>()
            .hype
            .trigger_fever_now();
        game.run(30_000.0);
        game.world().hash()
    };
    assert_eq!(run(), run());
}

#[test]
fn an_hour_away_opens_the_welcome_panel_with_the_money_and_a_tip() {
    let noon = 1_795_996_112_395.0_f64;
    let mut first = start();
    post(&mut first, &format!("start {noon}"));
    place(&mut first, "cabinet_retro", &[(22, 34)]);
    first.run(125_000.0);
    let messages = first.take_messages();
    let text = messages
        .iter()
        .rev()
        .find_map(|message| message.strip_prefix("save "))
        .expect("the world sent no save");
    let saved = decode(text).unwrap();
    assert!(saved.income_per_minute > 0);

    let mut soon = start();
    post(&mut soon, &format!("load {} {text}", saved.saved_at_ms + 30_000.0));
    assert!(
        !soon.world().resource::<Player>().ui.cheer.welcome.show,
        "half a minute away is no absence"
    );

    let mut later = start();
    post(&mut later, &format!("load {} {text}", saved.saved_at_ms + 3_600_000.0));
    let welcome = later.world().resource::<Player>().ui.cheer.welcome.clone();
    assert!(welcome.show);
    assert_eq!(welcome.away_minutes, 60);
    assert_eq!(welcome.earned, saved.income_per_minute * 60 / 2);
    assert_eq!(
        welcome.tip,
        "Upgrade your busiest machine to earn more every minute."
    );
    post(&mut later, "dismiss welcome");
    assert!(!later.world().resource::<Player>().ui.cheer.welcome.show);
}

fn apply(game: &mut Sim<ArcadeEmpire>, command: Command) {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = game.world_mut().resource_mut::<Arcade>();
    arcade.apply(&catalog, &tuning, command).unwrap();
}

fn row(y: i32, from: i32, to: i32) -> Vec<Edge> {
    (from..=to).map(|x| Edge::new(x, y, Side::North)).collect()
}

#[test]
fn a_doorway_in_an_interior_wall_is_an_archway_and_the_entrance_keeps_its_door() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(21, 33)]);
    for part in ["arch_n", "arch_w", "door_n", "door_w"] {
        assert!(drawn(&game, &format!("walls/brick/{part}")).is_empty(), "{part}");
    }
    let run = Command::SetInteriorWalls {
        edges: row(35, 21, 26),
        present: true,
        auto_door: true,
    };
    apply(&mut game, run);
    game.run(40.0);
    let arch = drawn(&game, "walls/brick/arch_n");
    assert_eq!(arch.len(), 1);
    assert_eq!(arch[0].truncate(), iso::to_world(24.0, 36.0), "on the tile (23, 35)");
    assert_eq!(back_wall(&game, "back_n").len(), 6 + 5, "the back wall and five of the run");
    assert!(drawn(&game, "walls/brick/door_n").is_empty(), "no heavy door inside the room");
    assert_eq!(drawn(&game, "walls/brick/gate_s").len(), 1, "the entrance is as it was");
    // A doorway in a wall that runs along y is the other archway.
    let column: Vec<Edge> = (33..=34).map(|y| Edge::new(24, y, Side::West)).collect();
    let run = Command::SetInteriorWalls {
        edges: column,
        present: true,
        auto_door: false,
    };
    apply(&mut game, run);
    let door = Command::SetDoor {
        edge: Edge::new(24, 34, Side::West),
        open: true,
    };
    apply(&mut game, door);
    game.run(40.0);
    let arch = drawn(&game, "walls/brick/arch_w");
    assert_eq!(arch.len(), 1);
    assert_eq!(arch[0].truncate(), iso::to_world(25.0, 35.0));
    assert!(drawn(&game, "walls/brick/door_w").is_empty());
    // An entrance in a back wall is a door, as before.
    let back = Command::SetDoor {
        edge: Edge::new(22, 33, Side::North),
        open: true,
    };
    apply(&mut game, back);
    game.run(40.0);
    assert_eq!(drawn(&game, "walls/brick/door_n").len(), 1);
    assert_eq!(drawn(&game, "walls/brick/arch_n").len(), 1);
}

#[test]
fn an_interior_wall_with_an_item_behind_it_lets_the_item_show_through() {
    let mut game = start();
    apply(
        &mut game,
        Command::Place {
            item: "cabinet_retro".into(),
            at: Tile::new(22, 34),
            rotation: Rotation::new(2),
        },
    );
    let run = Command::SetInteriorWalls {
        edges: row(35, 21, 24),
        present: true,
        auto_door: true,
    };
    apply(&mut game, run);
    game.run(40.0);
    let walls = |game: &Sim<ArcadeEmpire>| -> Vec<(Vec2, f32)> {
        let atlas = atlas();
        let frames: Vec<[u16; 4]> = ["", ".1", ".2"]
            .iter()
            .map(|variant| atlas.find(&format!("walls/brick/back_n{variant}")).unwrap().frame())
            .collect();
        // A wall on the north side of a tile of row 35 is drawn at the tile's south corner.
        let mut sprites = game.world().query::<(&Transform, &Sprite)>().with::<LayoutTile>();
        let mut found: Vec<(Vec2, f32)> = sprites
            .iter()
            .filter(|(_, (_, sprite))| frames.contains(&sprite.frame))
            .map(|(_, (transform, sprite))| (transform.position.truncate(), sprite.color.0[3]))
            .filter(|(at, _)| iso::to_floor(*at).1.round() == 36.0)
            .collect();
        found.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        found
    };
    let alphas = |game: &Sim<ArcadeEmpire>| -> Vec<(i32, f32)> {
        let all = walls(game).into_iter();
        all.map(|(at, alpha)| (iso::to_floor(at).0.round() as i32 - 1, alpha)).collect()
    };
    // The wall on the tile (22, 35) stands in front of the cabinet on (22, 34).
    assert_eq!(alphas(&game), [(21, 1.0), (22, 0.45), (23, 1.0), (24, 1.0)]);
    // The cabinet moves one tile, and the cutaway moves with it.
    post(&mut game, "tool inspect");
    tap_tile(&mut game, 22, 34);
    post(&mut game, "move");
    tap_tile(&mut game, 24, 34);
    assert_eq!(alphas(&game), [(21, 1.0), (22, 1.0), (23, 1.0), (24, 0.45)]);
}

#[test]
fn border_entrance_clears_its_kerb_prop_and_places_flanking_planters() {
    let mut game = start();
    game.world_mut().resource_mut::<Arcade>().cash = 50_000_000;
    // Expand floor to the front street border covering column 20 (which normally holds a bench).
    apply(
        &mut game,
        Command::ExpandFloor {
            from: Tile::new(19, 39),
            to: Tile::new(22, 47),
            style: Arcade::START_FLOOR.into(),
        },
    );
    apply(
        &mut game,
        Command::SetDoor {
            edge: Edge::new(20, 48, Side::North),
            open: true,
        },
    );
    game.run(40.0);
    let kerb_tile = Tile::new(20, 48);
    for prop in ["world/bench_out", "world/lamp", "world/planter"] {
        let on_crossing = drawn(&game, prop)
            .into_iter()
            .any(|at| tile_under(at) == kerb_tile);
        assert!(!on_crossing, "{prop} must not block the border entrance at (20, 48)");
    }
    let planters: Vec<Tile> = drawn(&game, "world/planter")
        .into_iter()
        .map(tile_under)
        .collect();
    assert!(planters.contains(&Tile::new(19, 48)));
    assert!(planters.contains(&Tile::new(21, 48)));
}

fn cars(game: &Sim<ArcadeEmpire>) -> Vec<(Entity, TrafficCar)> {
    let mut cars = game.world().query::<&TrafficCar>();
    cars.iter().map(|(entity, car)| (entity, *car)).collect()
}

#[test]
fn eight_cars_drive_on_four_lanes_and_keep_to_the_right() {
    let edge = Arcade::PLOT_SIZE as f32;
    let plan = scene::traffic_plan();
    assert_eq!(plan.len(), 8);
    let hz = 60;
    for (index, car) in plan.iter().enumerate() {
        assert_eq!(usize::from(car.lane), index / 2, "two cars to a lane");
        assert_eq!(car.speed, scene::TRAFFIC_SPEED);
        let (x0, y0, _) = scene::traffic_at(car, 100, hz);
        let (x1, y1, _) = scene::traffic_at(car, 101, hz);
        let step = scene::TRAFFIC_SPEED / hz as f32;
        let moved = (x1 - x0, y1 - y0);
        let (row, column, wanted) = match car.lane {
            0 => (Some(edge + 2.5), None, (-step, 0.0)),
            1 => (Some(edge + 4.5), None, (step, 0.0)),
            2 => (None, Some(edge + 2.5), (0.0, step)),
            _ => (None, Some(edge + 4.5), (0.0, -step)),
        };
        assert!(row.is_none_or(|row| y0 == row && y1 == row), "lane {}", car.lane);
        assert!(column.is_none_or(|column| x0 == column && x1 == column), "lane {}", car.lane);
        // A car that goes back to the start of its lane at this tick moves by a lap less.
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3 || (a - b).abs() > scene::LANE_SPAN - 1.0;
        assert!(near(moved.0, wanted.0) && near(moved.1, wanted.1), "lane {}: {moved:?}", car.lane);
    }
    // The two cars of a lane are half a lap apart.
    for pair in plan.chunks(2) {
        let apart = (pair[0].phase - pair[1].phase).abs();
        assert!((apart - 0.5).abs() < 1e-6, "{apart}");
    }
}

#[test]
fn cars_of_the_two_streets_never_meet_at_the_crossing() {
    let plan = scene::traffic_plan();
    let hz = 60;
    let lap_ticks = (scene::LANE_SPAN / scene::TRAFFIC_SPEED * hz as f32).round() as u64;
    assert_eq!(lap_ticks, 1_200, "a lap is 20 seconds");
    let middle = scene::CROSSING_MIDDLE;
    // The crossing is 3 tiles wide. A car is in it when its middle is nearer than this.
    let reach = 1.5 + scene::CAR_HALF_LENGTH;
    let mut crossings = [0u32; 2];
    let mut nearest = f32::MAX;
    for tick in 0..2 * lap_ticks {
        let places: Vec<(u8, f32, f32)> = plan
            .iter()
            .map(|car| (car.lane, scene::traffic_at(car, tick, hz)))
            .map(|(lane, (x, y, _))| (lane, x, y))
            .collect();
        let front = places.iter().filter(|(lane, x, _)| *lane < 2 && (x - middle).abs() < reach);
        let side = places.iter().filter(|(lane, _, y)| *lane >= 2 && (y - middle).abs() < reach);
        let (front, side) = (front.count(), side.count());
        assert!(front == 0 || side == 0, "tick {tick}: {front} and {side} cars in the crossing");
        crossings[0] += u32::from(front > 0);
        crossings[1] += u32::from(side > 0);
        // No two cars overlap anywhere: each is 2 tiles long and less than 1 tile wide.
        for (a, first) in places.iter().enumerate() {
            for second in &places[a + 1..] {
                let half = |lane: u8| if lane < 2 { (1.0, 0.5) } else { (0.5, 1.0) };
                let (first_half, second_half) = (half(first.0), half(second.0));
                let gap_x = (first.1 - second.1).abs() - first_half.0 - second_half.0;
                let gap_y = (first.2 - second.2).abs() - first_half.1 - second_half.1;
                nearest = nearest.min(gap_x.max(gap_y));
            }
        }
    }
    assert!(crossings[0] > 100 && crossings[1] > 100, "both streets use the crossing");
    assert!(nearest >= 0.0, "two cars overlap by {nearest} tiles");
    // The cars of one street cross a quarter of a lap after the cars of the other street.
    let in_crossing = |car: &TrafficCar| -> u64 {
        let best = (0..lap_ticks / 2).min_by(|a, b| {
            let off = |tick: u64| {
                let (x, y, _) = scene::traffic_at(car, tick, hz);
                (if car.lane < 2 { x } else { y } - middle).abs()
            };
            off(*a).total_cmp(&off(*b))
        });
        best.unwrap()
    };
    let front = in_crossing(&plan[0]) as i64;
    let side = in_crossing(&plan[4]) as i64;
    let apart = (front - side).rem_euclid(lap_ticks as i64 / 2);
    assert_eq!(apart, lap_ticks as i64 / 4, "front at tick {front}, side at tick {side}");
}

#[test]
fn a_car_has_no_size_while_it_goes_back_to_the_start_of_its_lane() {
    let plan = scene::traffic_plan();
    let hz = 60;
    let lap_ticks = 1_200;
    let first = scene::EXTERIOR_MIN as f32;
    let last = scene::EXTERIOR_MAX as f32 + 1.0;
    for car in &plan {
        let mut hidden = 0;
        let mut before = scene::traffic_at(car, 0, hz);
        for tick in 1..=lap_ticks {
            let now = scene::traffic_at(car, tick, hz);
            let along = |place: (f32, f32, bool)| if car.lane < 2 { place.0 } else { place.1 };
            // A shown car is on the part of the street that is drawn.
            if now.2 {
                assert!((first..=last).contains(&along(now)), "lane {}: {}", car.lane, along(now));
            }
            hidden += u32::from(!now.2);
            // The jump from one end of the lane to the other is between two hidden ticks, so
            // the renderer has no car to draw on the way.
            if (along(now) - along(before)).abs() > 1.0 {
                assert!(!now.2 && !before.2, "lane {} jumps at tick {tick}", car.lane);
            }
            before = now;
        }
        let margin_ticks = (2.0 * scene::LANE_MARGIN / scene::TRAFFIC_SPEED * hz as f32) as u32;
        assert!(hidden.abs_diff(margin_ticks) <= 2, "{hidden} hidden ticks, {margin_ticks} wanted");
    }
}

#[test]
fn the_cars_are_drawn_where_they_drive_and_the_simulation_rests() {
    let mut game = start();
    let all = cars(&game);
    assert_eq!(all.len(), 24, "a body, a headlight and a rear light for each of 8 cars");
    for part in [scene::CAR_BODY, scene::CAR_HEADLIGHT, scene::CAR_TAILLIGHT] {
        assert_eq!(all.iter().filter(|(_, car)| car.part == part).count(), 8);
    }
    assert!(all.iter().all(|(entity, _)| game.world().has::<Ambient>(*entity)));
    // The lights are bright enough to bloom.
    let tints = |part: u8| -> Vec<[f32; 4]> {
        let of_part = all.iter().filter(|(_, car)| car.part == part);
        of_part.map(|(entity, _)| game.world().require::<Sprite>(*entity).color.0).collect()
    };
    assert_eq!(tints(scene::CAR_HEADLIGHT), [[1.45, 1.25, 0.72, 0.34]; 8]);
    assert_eq!(tints(scene::CAR_TAILLIGHT), [[1.60, 0.16, 0.24, 0.55]; 8]);
    // Each body shows a car that faces the way its lane goes.
    let atlas = atlas();
    for (entity, car) in all.iter().filter(|(_, car)| car.part == scene::CAR_BODY) {
        let facing = [2, 0, 1, 3][usize::from(car.lane)];
        let frame = game.world().require::<Sprite>(*entity).frame;
        let colours = ["red", "blue", "gold", "mint"];
        let shows = |colour: &&str| {
            let name = format!("world/car_{colour}.{facing}");
            atlas.find(&name).unwrap().frame() == frame
        };
        assert!(colours.iter().any(shows), "lane {}", car.lane);
    }
    let poses = |game: &Sim<ArcadeEmpire>| -> Vec<(Vec3, Offset)> {
        let poses = all.iter().map(|(entity, _)| {
            let at = game.world().require::<Transform>(*entity).position;
            (at, *game.world().get::<Offset>(*entity).unwrap())
        });
        poses.collect()
    };
    let before = poses(&game);
    let tick_before = game.world().tick();
    game.run(1_000.0);
    let after = poses(&game);
    let tick = game.world().tick();
    assert!(tick > tick_before);
    let mut moved = 0;
    for (index, (entity, car)) in all.iter().enumerate() {
        assert_eq!(after[index].0, before[index].0, "the simulation leaves the car alone");
        let (x, y, shown) = scene::traffic_at(car, tick, 60);
        let (home_x, home_y, _) = scene::traffic_at(car, 0, 60);
        let offset = after[index].1 .0;
        let wanted = iso::to_world(x - home_x, y - home_y);
        assert_eq!(offset.position.truncate(), wanted, "{entity:?}");
        assert_eq!(offset.scale, if shown { Vec3::ONE } else { Vec3::ZERO });
        // The light on the road keeps its depth, and the body takes the depth of its place.
        let depth = if car.part == scene::CAR_HEADLIGHT { 0.0 } else { (x - home_x) + (y - home_y) };
        assert_eq!(offset.position.z, depth);
        moved += usize::from(after[index].1 != before[index].1);
    }
    assert_eq!(moved, 24, "every part of every car moved in a second");
    // The cars are no reason for the simulation to stay awake: they report no work, and no
    // component of theirs changes. The arcade's own clock is the one thing that still runs.
    let settled = game.settle();
    let why = game.world().journal().iter().last().map(|event| event.line.clone());
    let only_the_arcade = why
        .as_deref()
        .is_some_and(|line| line.ends_with("settle exhausted: resource.Arcade"));
    assert!(settled || only_the_arcade, "{why:?}");
    // Headlights and taillights hide before shining past the road drop-off into empty space.
    let min_road = scene::EXTERIOR_MIN as f32;
    let max_road = (scene::EXTERIOR_MAX + 1) as f32;
    for (_, car) in all.iter().filter(|(_, car)| car.part == scene::CAR_HEADLIGHT) {
        for sample in 0..1_200 {
            let (x, y, shown) = scene::traffic_at(car, sample, 60);
            if !shown {
                continue;
            }
            let (hx, hy) = match car.lane {
                0 => (x - 2.1, y),
                1 => (x + 2.1, y),
                2 => (x, y + 2.1),
                _ => (x, y - 2.1),
            };
            assert!(
                (min_road..=max_road).contains(&hx) && (min_road..=max_road).contains(&hy),
                "headlight shone past the world edge at ({hx}, {hy}) on lane {}",
                car.lane,
            );
        }
    }
}

#[test]
fn a_layout_change_writes_the_sprites_that_changed_and_leaves_the_others() {
    let mut game = start();
    let layout = |game: &Sim<ArcadeEmpire>| -> Vec<Entity> {
        let mut tiles = game.world().query::<&LayoutTile>();
        tiles.iter().map(|(entity, _)| entity).collect()
    };
    let journal_from = |game: &Sim<ArcadeEmpire>, tick: u64| -> usize {
        let journal = game.world().journal();
        let lines = journal.iter().filter(|event| event.tick >= tick);
        lines.filter(|event| event.line.contains("spawn #")).count()
    };
    let before = layout(&game);
    assert!(before.len() > 48 * 48, "{} sprites of the plot", before.len());
    // One more floor tile changes its ground and the walls around it.
    let tick = game.world().tick();
    post(&mut game, "tool floor checker_purple");
    tap_tile(&mut game, 27, 33);
    assert_eq!(game.world().resource::<Arcade>().plot.floor_count(), 37);
    let after = layout(&game);
    let kept = after.iter().filter(|entity| before.contains(entity)).count();
    let (made, gone) = (after.len() - kept, before.len() - kept);
    assert!(made <= 4 && gone <= 4, "{made} made and {gone} gone of {}", before.len());
    assert!(journal_from(&game, tick) <= 8, "{} spawns and despawns", journal_from(&game, tick));
    // An item is one sprite of its own, and the plot's sprites stay.
    let tick = game.world().tick();
    let before = layout(&game);
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    assert_eq!(layout(&game), before);
    assert_eq!(count::<ObjectSprite>(&game), 1);
    let cabinet = game.world().named("object-1").unwrap();
    place(&mut game, "plant_palm", &[(24, 36)]);
    assert_eq!(game.world().named("object-1"), Some(cabinet), "the first item keeps its sprite");
    assert_eq!(count::<ObjectSprite>(&game), 2);
    // A moved item moves its sprite.
    tap_tile(&mut game, 22, 34);
    post(&mut game, "move");
    tap_tile(&mut game, 25, 34);
    assert_eq!(game.world().named("object-1"), Some(cabinet));
    let at = game.world().require::<Transform>("object-1").position;
    assert_eq!(at.truncate(), iso::to_world(26.0, 35.0));
    post(&mut game, "sell");
    assert_eq!(count::<ObjectSprite>(&game), 1);
    assert!(game.world().named("object-1").is_none());
    assert_eq!(layout(&game), before);
    // The whole of this play wrote a few lines, where one rebuild of the plot wrote thousands.
    let lines = journal_from(&game, tick);
    assert!(lines < 150, "{lines} spawns and despawns");
}

#[test]
fn the_diffed_layout_draws_the_same_plot_as_a_fresh_world() {
    let pictures = |game: &Sim<ArcadeEmpire>| -> Vec<(String, [u16; 4], [f32; 4])> {
        let mut sprites = game.world().query::<(&Transform, &Sprite)>().with::<LayoutTile>();
        let mut found: Vec<(String, [u16; 4], [f32; 4])> = sprites
            .iter()
            .map(|(_, (transform, sprite))| {
                (format!("{:?}", transform.position), sprite.frame, sprite.color.0)
            })
            .collect();
        found.sort_by(|a, b| a.partial_cmp(b).unwrap());
        found
    };
    // Many edits, one after the other.
    let mut game = start();
    game.world_mut().resource_mut::<Arcade>().cash = 100_000;
    post(&mut game, "tool floor checker_purple");
    let (from, to) = (common::screen_of(&game, 27, 34), common::screen_of(&game, 29, 37));
    drag(&mut game, from, to);
    place(&mut game, "cabinet_retro", &[(21, 33), (25, 33)]);
    apply(&mut game, Command::SetInteriorWalls { edges: row(35, 21, 26), present: true, auto_door: true });
    apply(&mut game, Command::SetDoor { edge: Edge::new(30, 36, Side::West), open: true });
    apply(&mut game, Command::SetDoor { edge: Arcade::START_DOOR, open: false });
    apply(&mut game, Command::RemoveFloor { from: Tile::new(26, 38), to: Tile::new(26, 38) });
    game.run(100.0);
    // The same arcade in a world that draws it in one step.
    let saved = arcade_empire_logic::save::encode(&game.world().resource::<Arcade>(), 0.0);
    let mut fresh = start();
    post(&mut fresh, &format!("load 0 {saved}"));
    assert_eq!(
        fresh.world().resource::<Arcade>().plot,
        game.world().resource::<Arcade>().plot
    );
    let (edited, loaded) = (pictures(&game), pictures(&fresh));
    assert_eq!(edited.len(), loaded.len());
    assert_eq!(edited, loaded);
}
