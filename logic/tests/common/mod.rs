#![allow(dead_code)]
use arcade_empire_logic::atlas::Atlas;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::combos::Combos;
use arcade_empire_logic::perks::Perks;
use arcade_empire_logic::scene::LayoutTile;
use arcade_empire_logic::tuning::Tuning;
use arcade_empire_logic::{ArcadeEmpire, Options};
use exact_game::{InputEvent, PointerPhase, Sim, Sprite, Transform, Vec2, Vec3};

pub const PHONE: Vec2 = Vec2::new(390.0, 844.0);

const ATLAS: &str = include_str!("../../../atlas.json");
const ITEMS: &str = include_str!("../../../items.json");
const TUNING: &str = include_str!("../../../tuning.json");
const PERKS: &str = include_str!("../../../perks.json");
const COMBOS: &str = include_str!("../../../combos.json");

pub fn atlas() -> Atlas {
    exact_game::json::from_str(ATLAS).unwrap()
}

pub fn catalog() -> Catalog {
    exact_game::json::from_str(ITEMS).unwrap()
}

pub fn perks() -> Perks {
    exact_game::json::from_str(PERKS).unwrap()
}

pub fn combos() -> Combos {
    exact_game::json::from_str(COMBOS).unwrap()
}

pub fn tuning() -> Tuning {
    exact_game::json::from_str(TUNING).unwrap()
}

/// A new game on a phone-sized canvas, with the art baked in memory and the tables delivered.
pub fn start() -> Sim<ArcadeEmpire> {
    start_at(PHONE)
}

pub fn start_at(viewport: Vec2) -> Sim<ArcadeEmpire> {
    static ART: std::sync::OnceLock<std::collections::BTreeMap<String, Vec<u8>>> =
        std::sync::OnceLock::new();
    let art = ART.get_or_init(|| exact_game_bake::game_art(env!("CARGO_MANIFEST_DIR")).unwrap());
    let tables = std::collections::BTreeMap::from([
        ("atlas.json".to_owned(), ATLAS.to_owned()),
        ("items.json".to_owned(), ITEMS.to_owned()),
        ("tuning.json".to_owned(), TUNING.to_owned()),
        ("perks.json".to_owned(), PERKS.to_owned()),
        ("combos.json".to_owned(), COMBOS.to_owned()),
    ]);
    let tables = exact_game::json::to_string(&tables).unwrap().into_bytes();
    let mut game = Sim::with_assets(Options::default(), |name: &str| {
        if name == exact_game::asset::TABLE_ASSET {
            Ok(tables.clone())
        } else {
            art.get(name)
                .cloned()
                .ok_or_else(|| format!("the bake made no asset named {name}"))
        }
    })
    .unwrap();
    game.viewport(viewport.x, viewport.y);
    game.run(50.0);
    game
}

pub fn pointer(game: &mut Sim<ArcadeEmpire>, id: u64, phase: PointerPhase, at: (f32, f32)) {
    let at_ms = f64::from(game.world().now().seconds()) * 1000.0;
    game.input(InputEvent::Pointer {
        id,
        phase,
        x: at.0,
        y: at.1,
        dx: 0.0,
        dy: 0.0,
        buttons: 0,
        at_ms,
        player: 0,
    });
}

/// Presses at `from`, moves to `to` in steps, and lifts.
pub fn drag(game: &mut Sim<ArcadeEmpire>, from: (f32, f32), to: (f32, f32)) {
    pointer(game, 1, PointerPhase::Down, from);
    game.run(20.0);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        pointer(game, 1, PointerPhase::Move, at);
        game.run(20.0);
    }
    pointer(game, 1, PointerPhase::Up, to);
    game.run(20.0);
}

pub fn tap(game: &mut Sim<ArcadeEmpire>, at: (f32, f32)) {
    pointer(game, 1, PointerPhase::Down, at);
    game.run(20.0);
    pointer(game, 1, PointerPhase::Up, at);
    game.run(20.0);
}

pub fn camera(game: &Sim<ArcadeEmpire>) -> Vec3 {
    game.world().require::<Transform>("camera").position
}

/// The positions of the plot sprites that show the atlas sprite `name`.
pub fn drawn(game: &Sim<ArcadeEmpire>, name: &str) -> Vec<Vec3> {
    let frame = atlas().find(name).unwrap().frame();
    game.world()
        .query::<(&Transform, &Sprite)>()
        .with::<LayoutTile>()
        .iter()
        .filter(|(_, (_, sprite))| sprite.frame == frame)
        .map(|(_, (transform, _))| transform.position)
        .collect()
}

/// The screen point at the centre of a tile.
pub fn screen_of(game: &Sim<ArcadeEmpire>, x: i32, y: i32) -> (f32, f32) {
    let lens = game.world().resource::<arcade_empire_logic::Lens>();
    let world = arcade_empire_logic::iso::to_world(x as f32 + 0.5, y as f32 + 0.5);
    let screen = lens.view.to_screen(lens.viewport, world);
    (screen.x, screen.y)
}

/// The screen point of a world position.
pub fn screen_at(game: &Sim<ArcadeEmpire>, world: Vec2) -> (f32, f32) {
    let lens = game.world().resource::<arcade_empire_logic::Lens>();
    let screen = lens.view.to_screen(lens.viewport, world);
    (screen.x, screen.y)
}

/// The screen point of a floor point, in tile units.
pub fn screen_of_floor(game: &Sim<ArcadeEmpire>, x: f32, y: f32) -> (f32, f32) {
    screen_at(game, arcade_empire_logic::iso::to_world(x, y))
}

pub fn tap_tile(game: &mut Sim<ArcadeEmpire>, x: i32, y: i32) {
    let at = screen_of(game, x, y);
    tap(game, at);
}

/// Posts a HUD message and runs until the world has read it.
pub fn post(game: &mut Sim<ArcadeEmpire>, message: &str) {
    game.post(message);
    game.run(40.0);
}

pub fn published_number(game: &Sim<ArcadeEmpire>, name: &str) -> f64 {
    game.world().published(name).unwrap().as_number().unwrap()
}

/// A published text value. The engine prints it as `{"Str":["…"]}`.
pub fn published_text(game: &Sim<ArcadeEmpire>, name: &str) -> String {
    let value = game.world().published(name).unwrap();
    let json = exact_game::json::to_string(&value).unwrap();
    let text = json
        .strip_prefix("{\"Str\":[\"")
        .and_then(|rest| rest.strip_suffix("\"]}"))
        .unwrap_or_else(|| panic!("{name} is not text: {json}"));
    assert_eq!(value, exact_game::Value::str(text));
    text.to_owned()
}

/// The four tables that the rules read.
pub struct Rules {
    pub catalog: Catalog,
    pub tuning: Tuning,
    pub perks: Perks,
    pub combos: Combos,
}

pub fn rules() -> Rules {
    Rules {
        catalog: catalog(),
        tuning: tuning(),
        perks: perks(),
        combos: combos(),
    }
}

/// A small seeded generator for the hostless rules tests.
pub struct Lcg(pub u64);

impl arcade_empire_logic::sim::Dice for Lcg {
    fn roll(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A die that always shows the same face.
pub struct Loaded(pub f32);

impl arcade_empire_logic::sim::Dice for Loaded {
    fn roll(&mut self) -> f32 {
        self.0
    }
}

/// The arcade as a format 4 save wrote it on the plot of 24 by 24 tiles: every tile, edge and
/// item stands 12 tiles to the left and 24 tiles to the back of its place now. The arcade must
/// lie on the part of the plot that the old plot moved to.
pub fn save_v4(arcade: &arcade_empire_logic::Arcade, saved_at_ms: f64) -> arcade_empire_logic::save::SaveV4 {
    use arcade_empire_logic::grid::{Side, Tile};
    use arcade_empire_logic::plot::Wall;
    const SIZE: i32 = 24;
    const MOVED: (i32, i32) = (12, 24);
    let plot = &arcade.plot;
    for tile in plot.tiles().filter(|tile| plot.is_owned(*tile)) {
        let old = (tile.x - MOVED.0, tile.y - MOVED.1);
        assert!(
            (0..SIZE).contains(&old.0) && (0..SIZE).contains(&old.1),
            "{tile:?} is not on the old plot"
        );
    }
    let mut floors: Vec<String> = Vec::new();
    let mut tiles = String::new();
    for tile in Tile::rectangle(Tile::new(0, 0), Tile::new(SIZE - 1, SIZE - 1)) {
        let now = tile.offset(MOVED.0, MOVED.1);
        tiles.push(match plot.floor(now) {
            Some(style) => {
                let index = floors.iter().position(|known| known == style).unwrap_or_else(|| {
                    floors.push(style.to_owned());
                    floors.len() - 1
                });
                (b'a' + index as u8) as char
            }
            None if plot.is_owned(now) => '_',
            None => '.',
        });
    }
    let edges = |wanted: &dyn Fn(Wall, bool) -> bool| -> Vec<i32> {
        plot.walls()
            .into_iter()
            .filter(|(_, wall, door)| wanted(*wall, *door))
            .flat_map(|(edge, _, _)| {
                [edge.x - MOVED.0, edge.y - MOVED.1, i32::from(edge.side == Side::West)]
            })
            .collect()
    };
    let mut items: Vec<String> = Vec::new();
    let mut objects = Vec::new();
    for placed in arcade.objects.iter() {
        let index = items.iter().position(|known| *known == placed.item).unwrap_or_else(|| {
            items.push(placed.item.clone());
            items.len() - 1
        });
        objects.extend([
            i64::from(placed.id),
            index as i64,
            i64::from(placed.at.x - MOVED.0),
            i64::from(placed.at.y - MOVED.1),
            i64::from(placed.rotation.quarter_turns()),
            (placed.condition * 1000.0).round() as i64,
            i64::from(placed.uses),
            placed.earned,
            i64::from(placed.price_step),
            i64::from(placed.level.max(1)),
        ]);
    }
    let ledger = &arcade.ledger;
    arcade_empire_logic::save::SaveV4 {
        version: 4,
        saved_at_ms,
        cash: arcade.cash,
        level: arcade.level,
        xp: arcade.xp,
        goal_step: 0,
        satisfaction: arcade.crowd.satisfaction,
        served: arcade.crowd.served,
        income_per_minute: ledger.base_income_per_minute,
        plot_size: SIZE,
        wall_style: plot.wall_style.clone(),
        floors,
        tiles,
        walls: edges(&|wall, _| wall == Wall::Interior),
        doors: edges(&|_, door| door),
        items,
        objects,
        last_object_id: arcade.objects.last_id(),
        perks: arcade.perks.iter().map(|perk| perk.id.clone()).collect(),
        perk_levels: arcade.perks.iter().map(|perk| perk.level).collect(),
        lifetime_earned: ledger.lifetime_earned,
        jackpots: arcade.jackpots,
        fevers: arcade.hype.fevers_triggered,
        tickets_redeemed: arcade.tickets_redeemed,
        vips: arcade.vips_served,
        fixes: arcade.quick_fixes,
        hype: arcade.hype.charge.round() as u32,
        combos: arcade.discovered_combos.iter().cloned().collect(),
        golden_tokens: arcade.golden_tokens,
        franchise_stars: arcade.franchise_stars,
        stars_awarded: arcade.stars_awarded,
        location: arcade.location,
        boosts: ledger.boosts.iter().map(|boost| boost.kind.clone()).collect(),
        boost_seconds: ledger.boosts.iter().map(|boost| boost.remaining_seconds).collect(),
        cosmetics: arcade.cosmetics.clone(),
        equipped: arcade.equipped.clone(),
        entitlements: ledger.entitlements.clone(),
    }
}
