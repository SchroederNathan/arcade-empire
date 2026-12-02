mod common;

use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::Tile;
use arcade_empire_logic::iso;
use arcade_empire_logic::scene::{
    self, AlertBadge, ComboMark, ContactShadow, Effects, EmoteBadge, Exterior, GlowPool,
    JackpotSprite, LevelPip, LitterSprite, Sparkler, StaffWalker, Trouble,
};
use arcade_empire_logic::save::decode;
use arcade_empire_logic::{
    Arcade, ArcadeEmpire, AudioGate, Player, COIN_GAP_TICKS, LEVEL_FANFARE,
};
use common::{
    atlas, camera, drag, drawn, pointer, post, published_number, published_text, start, start_at,
    tap, tap_tile, PHONE,
};
use exact_game::{
    Ambient, Camera, Component, Emitter, Entity, Environment, PointerPhase, Projection, Sim,
    Sprite, ToneMapping, Transform, Vec2, Vec3,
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
    assert_eq!(outside(&game, "world/lamp").len(), 24, "one every 4 tiles along both streets");
    assert_eq!(outside(&game, "world/car_red_x").len(), 2);
    assert_eq!(outside(&game, "world/car_blue_x").len(), 1);
    assert_eq!(outside(&game, "world/car_gold_y").len(), 2);
    assert_eq!(outside(&game, "world/bench_out").len(), 4);
    assert!(outside(&game, "world/tree_a").len() + outside(&game, "world/tree_b").len() > 10);
    assert!(outside(&game, "world/hedge").len() > 60);
    assert!(drawn(&game, "ground/asphalt").is_empty(), "no street on the plot");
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
    assert_eq!(scene::exterior_prop(6, edge), Some(("world/lamp", 1, 1)));
    assert_eq!(scene::exterior_prop(edge, 10), Some(("world/lamp", 1, 1)));
    assert_eq!(scene::exterior_prop(9, edge + 2), Some(("world/car_blue_x", 2, 1)));
    assert_eq!(scene::exterior_prop(edge + 2, 16), Some(("world/car_gold_y", 1, 2)));
    assert_eq!(scene::exterior_prop(10, edge + 6), Some(("world/hedge", 1, 1)));
    assert_eq!(scene::exterior_prop(edge + 3, edge + 6), None, "the road stays open");
    for along in scene::EXTERIOR_MIN..edge {
        assert_eq!(scene::exterior_prop(-1, along), None, "clear of the plot");
        assert_eq!(scene::exterior_prop(along, -1), None, "clear of the plot");
    }
}

#[test]
fn every_lamp_throws_a_warm_pool_of_light_on_the_pavement() {
    let game = start();
    let lamps = outside(&game, "world/lamp");
    let pools: Vec<(Vec3, Vec2)> = game
        .world()
        .query::<(&Transform, &Sprite)>()
        .with::<Exterior>()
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
fn a_broken_machine_goes_dark_smokes_and_loses_its_light() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    assert_eq!(count::<Trouble>(&game), 0);
    let wear = |game: &mut Sim<ArcadeEmpire>, condition: f32| {
        game.world_mut()
            .resource_mut::<Arcade>()
            .objects
            .get_mut(1)
            .unwrap()
            .condition = condition;
        game.run(50.0);
    };
    wear(&mut game, 0.2);
    assert_eq!((count::<Trouble>(&game), count::<AlertBadge>(&game)), (1, 0));
    assert_eq!(count::<GlowPool>(&game), 1);
    wear(&mut game, 0.0);
    assert_eq!((count::<Trouble>(&game), count::<AlertBadge>(&game)), (1, 1));
    assert_eq!(count::<GlowPool>(&game), 0);
    let smoke = game
        .world()
        .query::<(&Trouble, &Emitter)>()
        .with::<Ambient>()
        .iter()
        .next()
        .map(|(_, (trouble, emitter))| (trouble.broken, emitter.additive))
        .unwrap();
    assert_eq!(smoke, (true, false));
    assert_eq!(
        game.world().require::<Sprite>("object-1").color.0,
        [0.55, 0.55, 0.65, 1.0]
    );
    wear(&mut game, 1.0);
    assert_eq!(count::<Trouble>(&game), 0);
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
    // change, where the scene draws the whole plot again: those lines fill the journal, so the
    // first note is not read from it.
    let note_ticks: Vec<u64> = ["note_e5", "note_g5"]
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
    assert_eq!(note_ticks[1] - note_ticks[0], 4);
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
    post(&mut game, "hire technician");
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
    let technician = atlas.find("people/technician/idle.0.0").unwrap();
    let texture = atlas.texture(technician.page).to_owned();
    assert_eq!(game.world().require::<Sprite>("staff-1").texture, texture);
    assert_eq!(count::<ContactShadow>(&game), 3, "the machine and two people");
    drop(arcade);
    post(&mut game, "dismiss technician");
    game.run(100.0);
    assert_eq!(count::<StaffWalker>(&game), 1);
}

#[test]
fn a_technician_at_work_shows_the_work_frames() {
    let mut game = start();
    place(&mut game, "cabinet_retro", &[(22, 34)]);
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        arcade.level = 2;
        arcade.cash = 5_000;
        arcade.objects.get_mut(1).unwrap().condition = 0.5;
    }
    post(&mut game, "hire technician");
    let work: Vec<[u16; 4]> = (0..2)
        .flat_map(|back| atlas().frames("people/technician", "work", back).into_iter().map(|f| f.frame()).collect::<Vec<_>>())
        .collect();
    assert_eq!(work.len(), 4);
    let mut worked = false;
    for _ in 0..200 {
        game.run(100.0);
        let member = game.world().resource::<Arcade>().staff.members[0].clone();
        let frame = game.world().require::<Sprite>("staff-1").frame;
        if member.is_working() {
            assert!(work.contains(&frame));
            worked = true;
        }
    }
    assert!(worked, "the technician never reached the machine");
    let repaired = game.world().resource::<Arcade>().objects.get(1).unwrap().condition;
    assert!(repaired > 0.9, "{repaired}");
    assert!(sounds(&game, "repair") >= 1);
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
    assert!(published_text(&game, "level_up_unlocks").contains("Technician"));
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
        arcade.objects.get_mut(2).unwrap().condition = 0.0;
        arcade.objects.get_mut(3).unwrap().condition = 0.2;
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
    assert!(count::<StaffWalker>(&game) == 2 && count::<Trouble>(&game) == 2);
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
