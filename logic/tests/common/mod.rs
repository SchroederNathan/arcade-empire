#![allow(dead_code)]
use arcade_empire_logic::atlas::Atlas;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::combos::Combos;
use arcade_empire_logic::perks::Perks;
use arcade_empire_logic::scene::Layout;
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
        .with::<Layout>()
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
