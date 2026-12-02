mod common;

use arcade_empire_logic::atlas::Atlas;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::iso;
use arcade_empire_logic::pick::{self, Standing, POP_HOP, POP_RISE, POP_SIZE};
use arcade_empire_logic::play::{tile_of, Feedback, Table};
use arcade_empire_logic::ui::{Tool, Ui};
use arcade_empire_logic::Arcade;
use exact_game::Vec2;

struct Game {
    arcade: Arcade,
    ui: Ui,
    rules: common::Rules,
    atlas: Atlas,
}

impl Game {
    fn new() -> Self {
        let rules = common::rules();
        Self {
            arcade: Arcade::starter(&rules.tuning),
            ui: Ui::default(),
            rules,
            atlas: common::atlas(),
        }
    }

    fn add(&mut self, item: &str, x: i32, y: i32) -> u32 {
        self.arcade.revision += 1;
        self.arcade.objects.add(item, Tile::new(x, y), Rotation::new(0))
    }

    fn catalog(&self) -> &Catalog {
        &self.rules.catalog
    }

    /// Where an item stands, read from an atlas that the test holds, so that the game can
    /// change while the test keeps the answer.
    fn standing<'a>(&self, atlas: &'a Atlas, id: u32) -> Standing<'a> {
        let placed = self.arcade.objects.get(id).unwrap();
        let def = self.catalog().item(&placed.item).unwrap();
        pick::standing(atlas, def, placed.at, placed.rotation).unwrap()
    }

    fn object_at(&self, world: Vec2) -> Option<u32> {
        pick::object_at(world, &self.arcade.objects, self.catalog(), &self.atlas)
    }

    /// The item on the tile under a world point: what a tap found before sprites were tested.
    fn on_tile(&self, world: Vec2) -> Option<u32> {
        let tile = tile_of(iso::to_floor(world));
        let found = self.arcade.objects.covering(self.catalog(), tile);
        found.map(|placed| placed.id)
    }

    fn tap(&mut self, world: Vec2) -> Vec<Feedback> {
        let mut table = Table {
            arcade: &mut self.arcade,
            ui: &mut self.ui,
            catalog: &self.rules.catalog,
            atlas: &self.atlas,
            tuning: &self.rules.tuning,
            perks: &self.rules.perks,
            tick: 0,
            focus: Tile::new(24, 36),
            feedback: Vec::new(),
        };
        table.tap(world, 1.0);
        table.feedback
    }
}

/// The world points of a sprite's pixels, one for every third pixel each way.
fn pixels(standing: &Standing<'_>) -> Vec<Vec2> {
    let (w, h) = (standing.frame.w, standing.frame.h);
    (0..h)
        .step_by(3)
        .flat_map(|up| (0..w).step_by(3).map(move |col| (col, up)))
        .map(|(col, up)| standing.min + Vec2::new(f32::from(col) + 0.5, f32::from(up) + 0.5))
        .collect()
}

#[test]
fn an_item_stands_with_the_south_corner_of_its_footprint_on_the_bottom_edge_of_its_sprite() {
    let atlas = common::atlas();
    let mut game = Game::new();
    let cabinet = game.add("cabinet_retro", 22, 34);
    let standing = game.standing(&atlas, cabinet);
    assert_eq!(standing.south, iso::to_world(23.0, 35.0));
    assert_eq!(standing.min, standing.south - Vec2::new(32.0, 0.0));
    assert_eq!(standing.front, iso::depth(22.0, 34.0));
    assert_eq!((standing.frame.w, standing.frame.h), (64, 102));
    assert_eq!(standing.anchor_x(), 0.5);
    // A machine of 1 by 2 tiles is 96 pixels wide, and a third of it is left of the corner.
    let lane = game.add("skee_ball", 24, 34);
    let standing = game.standing(&atlas, lane);
    assert_eq!(standing.south, iso::to_world(25.0, 36.0));
    assert_eq!(standing.south.x - standing.min.x, 32.0);
    assert_eq!(standing.front, iso::depth(24.0, 35.0));
}

#[test]
fn a_tap_on_the_glass_or_the_marquee_of_a_machine_selects_it_over_the_tile_behind() {
    let atlas = common::atlas();
    for item in ["claw_plush", "cabinet_retro"] {
        let mut game = Game::new();
        let machine = game.add(item, 23, 36);
        let standing = game.standing(&atlas, machine);
        // 24 pixels under the top of the sprite: the glass of a claw machine, the marquee of
        // a cabinet. On the floor that point is two tiles behind the machine.
        let high = standing.top() - Vec2::new(0.0, 24.0);
        assert!(standing.covers(high), "{item}");
        assert_eq!(game.on_tile(high), None, "{item}: no item on the tile behind");
        assert_ne!(tile_of(iso::to_floor(high)), Tile::new(23, 36));
        assert_eq!(game.object_at(high), Some(machine), "{item}");
        let feedback = game.tap(high);
        assert_eq!(game.ui.selected, machine, "{item}");
        assert_eq!(feedback, [Feedback::Selected]);
    }
}

#[test]
fn a_tap_on_a_transparent_corner_of_a_sprite_misses_the_item() {
    let atlas = common::atlas();
    let mut game = Game::new();
    let lamp = game.add("floor_lamp", 23, 35);
    let standing = game.standing(&atlas, lamp);
    let (w, h) = (f32::from(standing.frame.w), f32::from(standing.frame.h));
    let corners = [
        standing.min + Vec2::new(1.5, h - 1.5),
        standing.min + Vec2::new(w - 1.5, h - 1.5),
        standing.min + Vec2::new(4.5, h * 0.6),
    ];
    for corner in corners {
        assert!(!standing.covers(corner), "{corner:?}");
        assert_eq!(game.object_at(corner), None);
        game.tap(corner);
        assert_eq!(game.ui.selected, 0, "{corner:?}");
    }
    // The pole of the lamp is a few pixels wide in a sprite 64 pixels wide.
    let solid = pixels(&standing).into_iter().filter(|at| standing.covers(*at)).count();
    assert!(solid * 3 < pixels(&standing).len(), "{solid} solid samples");
    for outside in [
        standing.min - Vec2::new(1.0, 0.0),
        standing.min - Vec2::new(0.0, 1.0),
        standing.min + Vec2::new(w, 0.0),
        standing.min + Vec2::new(0.0, h),
    ] {
        assert!(!standing.covers(outside));
    }
}

#[test]
fn the_machine_in_front_wins_where_two_sprites_cover_the_point() {
    let atlas = common::atlas();
    let mut game = Game::new();
    let rear = game.add("cabinet_retro", 23, 34);
    let front = game.add("cabinet_retro", 24, 35);
    let (rear_at, front_at) = (game.standing(&atlas, rear), game.standing(&atlas, front));
    let shared: Vec<Vec2> = pixels(&front_at)
        .into_iter()
        .filter(|at| front_at.covers(*at) && rear_at.covers(*at))
        .collect();
    assert!(shared.len() > 20, "the sprites overlap in {} samples", shared.len());
    for at in &shared {
        assert_eq!(game.object_at(*at), Some(front), "{at:?}");
    }
    // The part of the rear machine that shows above the front machine is the rear machine.
    let above: Vec<Vec2> = pixels(&rear_at)
        .into_iter()
        .filter(|at| rear_at.covers(*at) && at.y > front_at.top().y)
        .collect();
    assert!(above.len() > 20, "{} samples of the rear machine show", above.len());
    for at in above {
        assert!(!front_at.covers(at));
        assert_eq!(game.object_at(at), Some(rear), "{at:?}");
    }
    // Of two machines side by side, the one lower on the screen is in front.
    let mut game = Game::new();
    let left = game.add("cabinet_retro", 22, 36);
    let right = game.add("cabinet_retro", 23, 36);
    let (left_at, right_at) = (game.standing(&atlas, left), game.standing(&atlas, right));
    assert!(right_at.front > left_at.front);
    let both = pixels(&right_at)
        .into_iter()
        .find(|at| left_at.covers(*at) && right_at.covers(*at));
    assert_eq!(game.object_at(both.unwrap()), Some(right));
}

#[test]
fn a_tap_on_the_tile_of_a_low_item_selects_it_where_its_sprite_is_clear() {
    let atlas = common::atlas();
    let mut game = Game::new();
    let bench = game.add("bench", 23, 35);
    let standing = game.standing(&atlas, bench);
    // The points of the bench's tile that its sprite leaves clear.
    let clear: Vec<Vec2> = (1..10)
        .flat_map(|i| (1..10).map(move |j| (i as f32 / 10.0, j as f32 / 10.0)))
        .map(|(i, j)| iso::to_world(23.0 + i, 35.0 + j))
        .filter(|at| !standing.covers(*at))
        .collect();
    assert!(!clear.is_empty(), "a bench leaves a part of its tile clear");
    for at in clear {
        assert_eq!(game.object_at(at), None);
        game.ui.selected = 0;
        game.tap(at);
        assert_eq!(game.ui.selected, bench, "{at:?}");
    }
    // A tap on empty floor selects nothing.
    game.tap(iso::to_world(26.5, 37.5));
    assert_eq!(game.ui.selected, 0);
}

fn jackpot(game: &mut Game, id: u32, object: u32, tile: Tile) {
    game.arcade.last_pop_id = id;
    game.arcade.pops.push(Pop {
        id,
        object,
        tile,
        amount: 100,
        until_tick: 6_000,
    });
}

#[test]
fn a_tap_on_the_star_that_floats_above_a_machine_collects_its_jackpot() {
    let atlas = common::atlas();
    let mut game = Game::new();
    let machine = game.add("cabinet_retro", 23, 36);
    jackpot(&mut game, 1, machine, Tile::new(23, 37));
    let top = game.standing(&atlas, machine).top();
    let star = top + Vec2::new(0.0, POP_RISE + POP_SIZE * 0.5);
    let pop_at = |game: &Game, at: Vec2, pad: f32| {
        pick::pop_at(at, &game.arcade, game.catalog(), &game.atlas, pad)
    };
    assert_eq!(pop_at(&game, star, 0.0), Some(1));
    // The star is above the sprite, over floor that is three tiles behind the machine.
    assert_eq!(game.object_at(star), None);
    assert_eq!(game.on_tile(star), None);
    // The top of the hop is on the star, and so is the margin, and no more.
    let hop = top + Vec2::new(0.0, POP_RISE + POP_SIZE + POP_HOP - 0.5);
    assert_eq!(pop_at(&game, hop, 0.0), Some(1));
    assert_eq!(pop_at(&game, hop + Vec2::new(0.0, 4.0), 0.0), None);
    assert_eq!(pop_at(&game, hop + Vec2::new(0.0, 4.0), 6.0), Some(1));
    let beside = star + Vec2::new(POP_SIZE * 0.5 + 5.0, 0.0);
    assert_eq!(pop_at(&game, beside, 0.0), None);
    assert_eq!(pop_at(&game, beside, 6.0), Some(1));
    let cash = game.arcade.cash;
    let feedback = game.tap(star);
    assert!(game.arcade.pops.is_empty());
    assert_eq!(game.arcade.cash, cash + 150, "a jackpot taken early pays half more");
    assert_eq!(feedback, [Feedback::Collected { tile: Tile::new(23, 37) }]);
    assert_eq!(game.ui.selected, 0, "the tap took the jackpot and selected nothing");
    assert_eq!(game.ui.tool, Tool::Inspect);
}

#[test]
fn a_star_without_its_machine_floats_above_its_tile_and_the_star_in_front_wins() {
    let mut game = Game::new();
    jackpot(&mut game, 1, 0, Tile::new(23, 35));
    jackpot(&mut game, 2, 0, Tile::new(24, 36));
    let pop_at = |at: Vec2| pick::pop_at(at, &game.arcade, game.catalog(), &game.atlas, 0.0);
    let above = |x: f32, y: f32| iso::to_world(x, y) + Vec2::new(0.0, 40.0 + POP_SIZE * 0.5);
    assert_eq!(pop_at(above(23.5, 35.5)), Some(1));
    assert_eq!(pop_at(above(24.5, 36.5)), Some(2));
    assert_eq!(pop_at(iso::to_world(23.5, 35.5)), None, "the star is above the tile");
    // The two stars are 32 pixels apart on the screen. A point 16 pixels under the middle of
    // the far star is on both stars' hops when the stars take 10 pixels more.
    let between = above(23.5, 35.5) - Vec2::new(0.0, 16.0);
    let padded = pick::pop_at(between, &game.arcade, game.catalog(), &game.atlas, 10.0);
    assert_eq!(padded, Some(2), "the star nearer to the viewer");
}
