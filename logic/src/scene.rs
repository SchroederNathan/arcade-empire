//! Draws the simulation: one sprite entity for each thing the player sees.
use crate::atlas::{self, Atlas, AtlasSprite};
use crate::catalog::{self, Catalog, ItemDef};
use crate::crowd::{Activity, Emote};
use crate::grid::{Rotation, Side, Tile};
use crate::iso;
use crate::manage::QUICK_FIX_BELOW;
use crate::objects::MAX_LEVEL;
use crate::pick;
use crate::play;
use crate::plot::{Plot, Wall};
use crate::sim::street_for;
use crate::tuning::Tuning;
use crate::ui::Tool;
use crate::{Arcade, Lens, Player};
use exact_game::asset::AlphaMode;
use exact_game::emitter::{Shape, WorldSpace};
use exact_game::*;

pub const CAMERA_Z: f32 = 1000.0;
/// The camera's view height in art pixels before the host reports its canvas size.
pub const DEFAULT_VIEW_HEIGHT: f32 = 844.0;
/// The first and last tile of the neighbourhood around the plot, along each axis.
pub const EXTERIOR_MIN: i32 = crate::sim::EXTERIOR_MIN;
pub const EXTERIOR_MAX: i32 = EDGE + 6;
/// The first row and column outside the plot on its street sides.
const EDGE: i32 = Arcade::PLOT_SIZE;

const GROUND_Z: f32 = -10.0;
const LIP_Z: f32 = GROUND_Z + 0.05;
const DECAL_Z: f32 = GROUND_Z + 0.3;
/// Art pixels that the 3D earth crust drops below the front edges of the world.
const LIP_HEIGHT: f32 = 72.0;
const SHADOW_Z: f32 = GROUND_Z + 0.4;
const GLOW_Z: f32 = GROUND_Z + 0.5;
const COMBO_Z: f32 = GROUND_Z + 0.6;
const MARK_Z: f32 = -9.0;
/// A prop outside the plot stands no farther back than this, so that the ground stays behind
/// it.
const NEAREST_PROP_DEPTH: i32 = -8;
const BACK_WALL_BIAS: f32 = 0.1;
const WALL_GHOST_BIAS: f32 = BACK_WALL_BIAS + 0.02;
const LITTER_BIAS: f32 = 0.2;
const OBJECT_BIAS: f32 = 0.5;
const GHOST_BIAS: f32 = 0.55;
const WALKER_BIAS: f32 = 0.6;
const STAFF_BIAS: f32 = WALKER_BIAS + 0.02;
const CURB_BIAS: f32 = 0.9;
const FX_BIAS: f32 = 1.4;
/// Particles draw in front of every sprite.
const SPARK_Z: f32 = 300.0;
/// Ticks that one animation frame of a person or a machine shows.
const WALK_FRAME_TICKS: u64 = 9;
const WORK_FRAME_TICKS: u64 = 14;
const ACTIVE_FRAME_TICKS: u64 = 15;
const ATTRACT_FRAME_TICKS: u64 = 24;
const POPUP_FRAME_TICKS: u64 = 5;
const POP_FRAME_TICKS: u64 = 5;
const POPUP_TICKS: u64 = 42;
const DROP_TICKS: u64 = 15;
const MAX_POPUPS: usize = 24;
/// Ticks between two bursts of sparkles over the room during a Fever.
const FEVER_BURST_TICKS: u64 = 20;
/// A floor drag marks at most this many tiles.
const MAX_MARKS: usize = 400;

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const SHADOW: [f32; 4] = [0.04, 0.02, 0.08, 0.34];
const BROKEN_TINT: [f32; 4] = [0.55, 0.55, 0.65, 1.0];
const FLICKER_TINT: [f32; 4] = [0.72, 0.72, 0.82, 1.0];
const CROWN_GOLD: [f32; 4] = [1.3, 1.15, 0.5, 1.0];
const JACKPOT_GOLD: [f32; 4] = [1.45, 1.2, 0.4, 1.0];
const LAMP_POOL: [f32; 4] = [1.0, 0.74, 0.32, 0.3];
const LAMP_HALO: [f32; 4] = [1.5, 1.1, 0.45, 0.7];
/// An interior wall with an item behind it lets the item show through.
const WALL_CUTAWAY: [f32; 4] = [1.0, 1.0, 1.0, 0.45];
/// The item that the pointer carries stays this visible where it stood.
const CARRIED_ALPHA: f32 = 0.32;
/// A carried preview floats this many art pixels above the floor.
const CARRY_LIFT: f32 = 6.0;
const WALL_GHOST_OK: &str = "#ffffffb4";
const WALL_GHOST_BAD: &str = "#ff7a7ab4";
const HEADLIGHT: [f32; 4] = [1.45, 1.25, 0.72, 0.34];
const TAILLIGHT: [f32; 4] = [1.60, 0.16, 0.24, 0.55];
const GLOW_ALPHA: f32 = 0.38;
const GLOW_ALPHA_LIT: f32 = 0.55;
const GLOW_BOOST_LIT: f32 = 1.25;

/// The colours of a burst of sparkles.
pub const SPARK_GOLD: u8 = 0;
pub const SPARK_CYAN: u8 = 1;
pub const SPARK_MAGENTA: u8 = 2;
const SPARK_PALETTES: [[[f32; 4]; 2]; 3] = [
    [[1.7, 1.35, 0.4, 1.0], [1.6, 0.8, 0.15, 0.0]],
    [[0.4, 1.5, 1.8, 1.0], [0.2, 0.6, 1.6, 0.0]],
    [[1.8, 0.45, 1.6, 1.0], [1.2, 0.2, 1.5, 0.0]],
];
/// The emitters of each colour. Bursts of one colour take them in turn.
const SPARKLERS: u32 = 3;

/// What a sprite of the plot shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum LayoutKind {
    /// The floor, the lot or the grass of a tile.
    #[default]
    Ground,
    /// The mat outside an entrance (slot 0), or a banner (slots 1 and 2).
    Decal,
    /// A wall on one side of a tile. The slot is the side: `WALL_NORTH` to `WALL_EAST`.
    Wall,
    /// A lamp, a bench, a planter or a tree. The slots 1 and 2 are the lights of a lamp.
    Prop,
}

const WALL_NORTH: u8 = 0;
const WALL_WEST: u8 = 1;
const WALL_SOUTH: u8 = 2;
const WALL_EAST: u8 = 3;

/// A sprite that shows the pointer's tool: a preview, a selection or a drag rectangle.
#[derive(Default, Component)]
pub struct Cursor;

/// One sprite of the plot's ground, walls or props, or of the kerb in front of the plot. After
/// a layout change the scene writes only the sprites whose picture or place changed.
#[derive(Default, Component)]
pub struct LayoutTile {
    pub kind: LayoutKind,
    pub tile: Tile,
    pub slot: u8,
}

/// The sprite of one placed item.
#[derive(Default, Component)]
pub struct ObjectSprite {
    pub object: u32,
}

/// A sprite of the streets and the gardens around the plot. A layout change leaves it alone.
#[derive(Default, Component)]
pub struct Exterior;

/// One sprite of a car on the streets: the body, the light on the road ahead, or the rear
/// light. `Game::present` moves it, so a car is no part of the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct TrafficCar {
    /// The lane in `LANES`.
    pub lane: u8,
    /// `CAR_BODY`, `CAR_HEADLIGHT` or `CAR_TAILLIGHT`.
    pub part: u8,
    /// Where the car is on its lap at tick 0, from 0 to 1.
    pub phase: f32,
    /// Tiles for each second.
    pub speed: f32,
}

pub const CAR_BODY: u8 = 0;
pub const CAR_HEADLIGHT: u8 = 1;
pub const CAR_TAILLIGHT: u8 = 2;

/// The sprite of one customer.
#[derive(Default, Component)]
pub struct Walker {
    pub id: u32,
}

/// The sprite of one member of staff.
#[derive(Default, Component)]
pub struct StaffWalker {
    pub id: u32,
}

/// The emote above a customer.
#[derive(Default, Component)]
pub struct EmoteBadge {
    pub customer: u32,
}

#[derive(Default, Component)]
pub struct PopupSprite {
    pub id: u32,
}

#[derive(Default, Component)]
pub struct AlertBadge {
    pub object: u32,
}

/// The light that an item throws on the floor.
#[derive(Default, Component)]
pub struct GlowPool {
    pub object: u32,
}

/// The shadow under an item or a person. `key` holds who casts it.
#[derive(Default, Component)]
pub struct ContactShadow {
    pub key: u64,
}

/// One star or the crown above a machine of level 2 or more.
#[derive(Default, Component)]
pub struct LevelPip {
    pub key: u64,
}

/// The floor mark under a member of an active combo.
#[derive(Default, Component)]
pub struct ComboMark {
    pub key: u64,
}

/// One tile on the profit map.
#[derive(Default, Component)]
pub struct ProfitMark {
    pub key: u64,
}

#[derive(Default, Component)]
pub struct LitterSprite {
    pub id: u32,
}

/// The star above a machine whose jackpot waits for the player.
#[derive(Default, Component)]
pub struct JackpotSprite {
    pub pop: u32,
}

/// The smoke of a broken machine, or the sparks of one that is close to failing.
#[derive(Default, Component)]
pub struct Trouble {
    pub object: u32,
    pub broken: bool,
}

/// One of the emitters that celebrations burst from.
#[derive(Default, Component)]
pub struct Sparkler {
    pub palette: u8,
    pub slot: u8,
}

/// A sprite that the scene keeps one of for each key it wants.
trait Keyed: Component + Default {
    fn key(&self) -> u64;
    fn keyed(key: u64) -> Self;
}

macro_rules! keyed_by_id {
    ($($name:ident . $field:ident),* $(,)?) => {$(
        impl Keyed for $name {
            fn key(&self) -> u64 {
                u64::from(self.$field)
            }
            fn keyed(key: u64) -> Self {
                Self { $field: key as u32 }
            }
        }
    )*};
}

macro_rules! keyed_by_key {
    ($($name:ident),* $(,)?) => {$(
        impl Keyed for $name {
            fn key(&self) -> u64 {
                self.key
            }
            fn keyed(key: u64) -> Self {
                Self { key }
            }
        }
    )*};
}

keyed_by_id!(
    Walker.id,
    StaffWalker.id,
    EmoteBadge.customer,
    PopupSprite.id,
    AlertBadge.object,
    GlowPool.object,
    LitterSprite.id,
    JackpotSprite.pop,
);
keyed_by_key!(ContactShadow, LevelPip, ComboMark, ProfitMark);

fn layout_key(kind: LayoutKind, tile: Tile, slot: u8) -> u64 {
    ((kind as u64) << 48) | (tile_key(tile) << 8) | u64::from(slot)
}

impl Keyed for LayoutTile {
    fn key(&self) -> u64 {
        layout_key(self.kind, self.tile, self.slot)
    }

    fn keyed(key: u64) -> Self {
        let kind = match key >> 48 {
            0 => LayoutKind::Ground,
            1 => LayoutKind::Decal,
            2 => LayoutKind::Wall,
            _ => LayoutKind::Prop,
        };
        let (x, y) = ((key >> 24) & 0xffff, (key >> 8) & 0xffff);
        Self {
            kind,
            tile: Tile::new(x as i32 - 64, y as i32 - 64),
            slot: key as u8,
        }
    }
}

/// One sprite that the scene wants.
struct Want {
    key: u64,
    name: Option<String>,
    position: Vec3,
    sprite: Sprite,
}

/// Makes the sprites of one kind match the wanted list. A sprite that already shows what is
/// wanted is not written. The first sprite wanted for a key is the one that is kept.
fn reconcile<C: Keyed>(w: &mut World, wanted: Vec<Want>) {
    let mut shown: Vec<(u64, Entity)> = w
        .query::<&C>()
        .iter()
        .map(|(entity, row)| (row.key(), entity))
        .collect();
    shown.sort_unstable_by_key(|(key, _)| *key);
    let mut kept = vec![false; shown.len()];
    let mut made = std::collections::BTreeSet::new();
    for want in wanted {
        let found = shown.binary_search_by_key(&want.key, |(key, _)| *key).ok();
        if found.is_some_and(|at| kept[at]) || made.contains(&want.key) {
            continue;
        }
        let Some(at) = found else {
            made.insert(want.key);
            let bundle = (
                Transform::at(want.position.x, want.position.y, want.position.z),
                want.sprite,
                C::keyed(want.key),
            );
            match want.name {
                Some(name) => w.spawn_named(name, bundle),
                None => w.spawn(bundle),
            };
            continue;
        };
        kept[at] = true;
        let entity = shown[at].1;
        if w.require::<Transform>(entity).position != want.position {
            w.require_mut::<Transform>(entity).position = want.position;
        }
        let same = {
            let sprite = w.require::<Sprite>(entity);
            sprite.frame == want.sprite.frame
                && sprite.color == want.sprite.color
                && sprite.flip == want.sprite.flip
                && sprite.size == want.sprite.size
                && sprite.anchor == want.sprite.anchor
                && sprite.alpha == want.sprite.alpha
                && sprite.texture == want.sprite.texture
        };
        if !same {
            *w.require_mut::<Sprite>(entity) = want.sprite;
        }
    }
    for (at, (_, entity)) in shown.into_iter().enumerate() {
        if !kept[at] {
            w.despawn(entity);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Popup {
    pub id: u32,
    pub tile: Tile,
    pub sprite: String,
    pub born_tick: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct DropAnim {
    pub object: u32,
    pub born_tick: u64,
}

/// Sparkles that the scene has still to start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Burst {
    pub tile: Tile,
    pub palette: u8,
    pub count: u32,
}

#[derive(Default, Resource)]
pub struct Effects {
    pub popups: Vec<Popup>,
    pub drops: Vec<DropAnim>,
    pub last_popup_id: u32,
    pub bursts: Vec<Burst>,
    /// The emitter of each colour that the next burst takes.
    pub next_sparkler: [u32; 3],
    /// The camera shakes from one tick to the other, by at most this many art pixels.
    pub shake_from_tick: u64,
    pub shake_until_tick: u64,
    pub shake_strength: f32,
}

impl Effects {
    pub fn spawn_popup(&mut self, tile: Tile, sprite: &str, tick: u64) {
        self.last_popup_id += 1;
        self.popups.push(Popup {
            id: self.last_popup_id,
            tile,
            sprite: sprite.to_owned(),
            born_tick: tick,
        });
        if self.popups.len() > MAX_POPUPS {
            let extra = self.popups.len() - MAX_POPUPS;
            self.popups.drain(..extra);
        }
    }

    pub fn trigger_drop(&mut self, object: u32, tick: u64) {
        if object == 0 {
            return;
        }
        self.drops.retain(|d| d.object != object);
        self.drops.push(DropAnim {
            object,
            born_tick: tick,
        });
    }

    /// Asks for a burst of sparkles above a tile.
    pub fn burst(&mut self, tile: Tile, palette: u8, count: u32) {
        self.bursts.push(Burst {
            tile,
            palette: palette.min(SPARK_MAGENTA),
            count: count.clamp(1, 36),
        });
    }

    /// Shakes the camera for some ticks. A stronger shake that still runs is kept.
    pub fn shake(&mut self, tick: u64, strength: f32, ticks: u64) {
        let running = tick < self.shake_until_tick;
        if running && self.shake_strength > strength {
            return;
        }
        self.shake_from_tick = tick;
        self.shake_until_tick = tick + ticks.max(1);
        self.shake_strength = strength.clamp(0.0, 3.0);
    }

    /// The camera's offset in art pixels at a tick.
    pub fn shake_at(&self, tick: u64) -> Vec2 {
        if tick < self.shake_from_tick || tick >= self.shake_until_tick {
            return Vec2::ZERO;
        }
        let length = (self.shake_until_tick - self.shake_from_tick) as f32;
        let left = (self.shake_until_tick - tick) as f32 / length;
        let phase = (tick - self.shake_from_tick) as f32;
        let reach = self.shake_strength * left;
        Vec2::new(
            math::sin(phase * 2.3) * reach,
            math::cos(phase * 1.9) * reach * 0.6,
        )
    }

    pub fn prune(&mut self, tick: u64) -> bool {
        self.popups
            .retain(|p| tick < p.born_tick.saturating_add(POPUP_TICKS));
        self.drops
            .retain(|d| tick < d.born_tick.saturating_add(DROP_TICKS));
        !self.popups.is_empty() || !self.drops.is_empty()
    }
}

/// What the sprites show now. The scene rebuilds a group of sprites only when its key changes.
#[derive(Default, Resource)]
pub struct Shown {
    pub revision: u32,
    pub cursor: String,
    pub exterior: bool,
}

/// A number that depends only on a tile and a salt. It picks the look of a tile.
fn tile_hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut hash = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ salt.wrapping_mul(0xC2B2_AE35);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2C1B_3C6D);
    hash ^= hash >> 12;
    hash = hash.wrapping_mul(0x297A_2D39);
    hash ^ (hash >> 15)
}

/// `name`, or one of its numbered variants when the atlas has it.
fn variant_name(atlas: &Atlas, name: &str, variant: u32) -> String {
    if variant == 0 {
        return name.to_owned();
    }
    let numbered = format!("{name}.{variant}");
    if atlas.find(&numbered).is_some() {
        numbered
    } else {
        name.to_owned()
    }
}

fn grass_name(atlas: &Atlas, tile: Tile) -> String {
    variant_name(atlas, "ground/grass", tile_hash(tile.x, tile.y, 3) % 4)
}

/// The names of the atlas sprites that draw a floor style: the base tile and its variants.
pub fn floor_names(style: &str) -> [String; 4] {
    [
        format!("floors/{style}"),
        format!("floors/{style}.1"),
        format!("floors/{style}.2"),
        format!("floors/{style}.3"),
    ]
}

/// The linear colour of an item's glow, written as `#rrggbb`.
fn glow_rgb(hex: &str) -> Option<[f32; 3]> {
    let digits = hex.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| ((value >> shift) & 0xff) as f32 / 255.0;
    Some(Color::<3>::srgb(channel(16), channel(8), channel(0)).0)
}

/// Keep the underlying floor pattern, wall style and cabinets visible.
fn theme_tint(accent: Option<[f32; 3]>, strength: f32) -> [f32; 4] {
    let Some(rgb) = accent else {
        return WHITE;
    };
    let [r, g, b] = rgb.map(|channel| 1.0 + (channel * 1.4 - 1.0) * strength);
    [r, g, b, 1.0]
}

fn atlas_sprite(atlas: &Atlas, frame: &AtlasSprite, alpha: AlphaMode) -> Sprite {
    Sprite {
        anchor: Vec2::new(0.5, 0.0),
        frame: frame.frame(),
        alpha,
        ..Sprite::new(atlas.texture(frame.page), [f32::from(frame.w), f32::from(frame.h)])
    }
}

/// A soft round light or shadow on the floor.
fn pool_sprite(size: Vec2, color: [f32; 4]) -> Sprite {
    Sprite {
        color: Color(color),
        alpha: AlphaMode::Blend,
        ..Sprite::new(atlas::GLOW_TEXTURE, size)
    }
}

/// One placed item as the scene draws it.
struct Stand {
    id: u32,
    tiles: Vec<Tile>,
    /// The middle of the footprint on the floor, in art pixels.
    centre: Vec2,
    /// The footprint's width plus its depth, in tiles.
    span: f32,
    /// The draw depth of the footprint's front tile.
    front: f32,
    /// How far the top of the item's sprite is above the middle of the footprint.
    height: f32,
    glow: Option<[f32; 3]>,
    condition: f32,
    level: u8,
    levels: bool,
    in_use: bool,
}

fn stands(w: &World) -> Vec<Stand> {
    let arcade = w.resource::<Arcade>();
    let (Ok(atlas), Ok(catalog)) = (
        w.table::<Atlas>(atlas::TABLE),
        w.table::<Catalog>(catalog::TABLE),
    ) else {
        return Vec::new();
    };
    let mut busy: Vec<u32> = arcade
        .crowd
        .customers
        .iter()
        .filter(|customer| customer.path.is_empty())
        .filter_map(|customer| match customer.activity {
            Activity::Using { object, .. } => Some(object),
            _ => None,
        })
        .collect();
    busy.sort_unstable();
    let accent = arcade.theme().and_then(|theme| glow_rgb(theme.accent));
    arcade
        .objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            let turned = def.footprint().rotated(placed.rotation);
            let standing = pick::standing(atlas, def, placed.at, placed.rotation)?;
            let centre = iso::to_world(
                placed.at.x as f32 + turned.width as f32 * 0.5,
                placed.at.y as f32 + turned.depth as f32 * 0.5,
            );
            Some(Stand {
                id: placed.id,
                tiles: def.tiles(placed.at, placed.rotation).collect(),
                centre,
                span: (turned.width + turned.depth) as f32,
                front: standing.front,
                height: standing.top().y - centre.y,
                glow: if accent.is_some() && (arcade.theme_perk(placed.id).is_some()
                    || (def.category == "decor" && !def.glow.is_empty()))
                {
                    accent
                } else {
                    glow_rgb(&def.glow)
                },
                condition: placed.condition,
                level: placed.level.clamp(1, MAX_LEVEL),
                levels: def.earns(),
                in_use: busy.binary_search(&placed.id).is_ok(),
            })
        })
        .collect()
}

/// Makes the emitters that celebrations burst from. They stay for the whole game.
pub fn spawn_sparklers(w: &mut World) {
    for (palette, color) in SPARK_PALETTES.iter().enumerate() {
        for slot in 0..SPARKLERS {
            w.spawn_named(
                format!("sparkler-{palette}-{slot}"),
                (
                    flat(Vec3::new(0.0, 0.0, SPARK_Z)),
                    Ambient,
                    WorldSpace::default(),
                    Emitter {
                        shape: Shape::Sphere(5.0),
                        rate: 0.0,
                        lifetime: 0.75,
                        speed: 78.0,
                        spread: 2.2,
                        gravity: Vec3::new(0.0, -150.0, 0.0),
                        drag: 1.8,
                        size: [5.0, 0.5],
                        color: *color,
                        additive: true,
                        seed: 97 + palette as u64 * 13 + u64::from(slot),
                        bound: [-90.0, -90.0, -90.0, 90.0, 90.0, 90.0],
                        ..Emitter::default()
                    },
                    Sparkler {
                        palette: palette as u8,
                        slot: slot as u8,
                    },
                ),
            );
        }
    }
}

/// A pose for an emitter. Its particles keep to one draw depth.
fn flat(position: Vec3) -> Transform {
    Transform {
        position,
        scale: Vec3::new(1.0, 1.0, 0.02),
        ..Transform::default()
    }
}

/// Makes the sprites and the camera match the simulation.
pub fn sync(w: &mut World) {
    if w.try_resource::<Shown>().is_none() {
        w.insert_resource(Shown::default());
    }
    if !w.resource::<Shown>().exterior {
        let sprites = exterior_sprites(w);
        if !sprites.is_empty() {
            for sprite in sprites {
                w.spawn(sprite);
            }
            for car in traffic_sprites(w) {
                w.spawn(car);
            }
            w.resource_mut::<Shown>().exterior = true;
        }
    }
    let revision = w.resource::<Arcade>().revision;
    if w.resource::<Shown>().revision != revision {
        let layout = layout_wants(w);
        reconcile::<LayoutTile>(w, layout);
        sync_objects(w);
        w.resource_mut::<Shown>().revision = revision;
    }
    let (key, cursor) = cursor_sprites(w);
    if w.resource::<Shown>().cursor != key {
        let stale: Vec<Entity> = w.query::<&Cursor>().iter().map(|(e, _)| e).collect();
        for entity in stale {
            w.despawn(entity);
        }
        for sprite in cursor {
            w.spawn(sprite);
        }
        w.resource_mut::<Shown>().cursor = key;
    }
    let stands = stands(w);
    animate_objects(w);
    sync_floor_lights(w, &stands);
    sync_walkers(w);
    sync_staff(w);
    sync_shadows(w, &stands);
    sync_machine_overlays(w, &stands);
    sync_profit_map(w, &stands);
    sync_alerts(w, &stands);
    sync_trouble(w, &stands);
    sync_popups(w);
    sync_sparkles(w);
    aim_camera(w);
}

pub fn present(p: &mut Present<'_>) {
    let tick = p.tick();
    let (drops, shake) = p
        .resource::<Effects>()
        .map(|fx| (fx.drops.clone(), fx.shake_at(tick)))
        .unwrap_or_default();
    let hz = p.hz();
    let mut cars: Vec<(Entity, Offset)> = Vec::new();
    p.for_each::<TrafficCar>(|entity, car| cars.push((entity, traffic_offset(car, tick, hz))));
    for (entity, offset) in cars {
        p.insert(entity, offset);
    }
    if !drops.is_empty() {
        let mut animated = Vec::new();
        p.for_each::<ObjectSprite>(|entity, sprite| {
            if let Some(drop) = drops.iter().find(|d| d.object == sprite.object) {
                let age = tick.saturating_sub(drop.born_tick);
                if age < DROP_TICKS {
                    animated.push((entity, age));
                }
            }
        });
        for (entity, age) in animated {
            let t = age as f32 / DROP_TICKS as f32;
            let inv = 1.0 - t;
            let lift = 18.0 * inv * inv;
            let squash = math::sin(t * std::f32::consts::PI) * 0.08 * inv;
            p.insert(
                entity,
                Offset(Transform {
                    position: Vec3::new(0.0, lift, 0.0),
                    scale: Vec3::new(1.0 + squash, 1.0 - squash, 1.0),
                    ..Transform::default()
                }),
            );
        }
    }
    let mut bobs: Vec<(Entity, f32, f32)> = Vec::new();
    p.for_each::<AlertBadge>(|entity, badge| {
        let phase = tick as f32 * 0.12 + badge.object as f32;
        bobs.push((entity, math::sin(phase) * 3.0, 1.0));
    });
    p.for_each::<EmoteBadge>(|entity, badge| {
        let phase = tick as f32 * 0.15 + badge.customer as f32;
        bobs.push((entity, math::sin(phase) * 2.0, 1.0));
    });
    p.for_each::<JackpotSprite>(|entity, star| {
        let phase = tick as f32 * 0.28 + star.pop as f32;
        let hop = math::sin(phase).abs();
        bobs.push((entity, hop * pick::POP_HOP, 1.0 + 0.18 * hop));
    });
    for (entity, lift, scale) in bobs {
        p.insert(
            entity,
            Offset(Transform {
                position: Vec3::new(0.0, lift, 0.0),
                scale: Vec3::new(scale, scale, 1.0),
                ..Transform::default()
            }),
        );
    }
    if shake != Vec2::ZERO {
        if let Some(camera) = p.named("camera") {
            p.insert(camera, Offset(Transform::at(shake.x, shake.y, 0.0)));
        }
    }
}

fn sync_alerts(w: &mut World, stands: &[Stand]) {
    let wanted: Vec<Want> = {
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        let Ok(tuning) = w.table::<Tuning>(crate::tuning::TABLE) else {
            return;
        };
        let lines = w.resource::<Arcade>().crowd.queue_lengths();
        stands
            .iter()
            .filter_map(|stand| {
                let (icon, height) = if stand.condition <= 0.0 {
                    ("fx/wrench", 44.0)
                } else if lines.get(&stand.id).is_some_and(|n| *n >= tuning.max_queue) {
                    ("fx/angry", stand.height + 3.0)
                } else {
                    return None;
                };
                Some(Want {
                    key: u64::from(stand.id),
                    name: None,
                    position: Vec3::new(stand.centre.x, stand.centre.y + height, stand.front + FX_BIAS),
                    sprite: atlas_sprite(atlas, atlas.find(icon)?, AlphaMode::Mask),
                })
            })
            .collect()
    };
    reconcile::<AlertBadge>(w, wanted);
}

/// A solid green, striped red or dashed blue footprint stays readable beside
/// the cabinet. Use the same live window as its inspector, including repairs.
fn sync_profit_map(w: &mut World, stands: &[Stand]) {
    let mut marks = Vec::new();
    if w.resource::<Player>().ui.showing_heatmap() {
        let arcade = w.resource::<Arcade>();
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        for stand in stands.iter().filter(|stand| stand.levels) {
            let name = match arcade.insights.performance(stand.id).profit.signum() {
                1 => "ui/tile_ok",
                -1 => "ui/tile_bad",
                _ => "ui/tile_buy",
            };
            for tile in &stand.tiles {
                let Some((transform, mut sprite)) = tile_sprite(atlas, name, *tile, COMBO_Z + 0.1) else {
                    continue;
                };
                sprite.alpha = AlphaMode::Blend;
                marks.push(Want {
                    key: tile_key(*tile),
                    name: None,
                    position: transform.position,
                    sprite,
                });
            }
        }
    }
    reconcile::<ProfitMark>(w, marks);
}

/// The light pools under the items that glow. A pool is brighter while a customer plays and
/// during a Fever.
fn sync_floor_lights(w: &mut World, stands: &[Stand]) {
    let fever = w.resource::<Arcade>().hype.in_fever();
    let map = w.resource::<Player>().ui.showing_heatmap();
    let wanted: Vec<Want> = stands
        .iter()
        .filter_map(|stand| {
            let color = if map {
                if !stand.levels {
                    return None;
                }
                match w.resource::<Arcade>().insights.performance(stand.id).profit.signum() {
                    1 => [0.15, 1.0, 0.32, 0.9],
                    -1 => [1.0, 0.08, 0.2, 0.9],
                    _ => [0.08, 0.82, 1.0, 0.8],
                }
            } else if stand.condition <= 0.0 {
                return None;
            } else if stand.in_use || fever {
                let [r, g, b] = stand.glow?;
                [
                    r * GLOW_BOOST_LIT,
                    g * GLOW_BOOST_LIT,
                    b * GLOW_BOOST_LIT,
                    GLOW_ALPHA_LIT,
                ]
            } else {
                let [r, g, b] = stand.glow?;
                [r, g, b, GLOW_ALPHA]
            };
            Some(Want {
                key: u64::from(stand.id),
                name: None,
                position: stand.centre.extend(GLOW_Z),
                sprite: pool_sprite(Vec2::new(stand.span * 44.0, stand.span * 22.0), color),
            })
        })
        .collect();
    reconcile::<GlowPool>(w, wanted);
}

const SHADOW_OF_OBJECT: u64 = 0;
const SHADOW_OF_CUSTOMER: u64 = 1 << 32;
const SHADOW_OF_STAFF: u64 = 2 << 32;

fn sync_shadows(w: &mut World, stands: &[Stand]) {
    let wanted: Vec<Want> = {
        let arcade = w.resource::<Arcade>();
        let shadow = |key: u64, at: Vec2, size: Vec2| Want {
            key,
            name: None,
            position: at.extend(SHADOW_Z),
            sprite: pool_sprite(size, SHADOW),
        };
        let person = Vec2::new(24.0, 12.0);
        let under_items = stands.iter().map(|stand| {
            let size = Vec2::new(stand.span * 30.0, stand.span * 15.0);
            shadow(SHADOW_OF_OBJECT | u64::from(stand.id), stand.centre, size)
        });
        let under_customers = arcade.crowd.customers.iter().map(|customer| {
            let at = iso::to_world(customer.x, customer.y);
            let alpha = street_fade(customer.x, customer.y);
            Want {
                key: SHADOW_OF_CUSTOMER | u64::from(customer.id),
                name: None,
                position: at.extend(SHADOW_Z),
                sprite: pool_sprite(
                    person,
                    [SHADOW[0], SHADOW[1], SHADOW[2], SHADOW[3] * alpha],
                ),
            }
        });
        let under_staff = arcade.staff.members.iter().map(|member| {
            let at = iso::to_world(member.x, member.y);
            shadow(SHADOW_OF_STAFF | u64::from(member.id), at, person)
        });
        under_items.chain(under_customers).chain(under_staff).collect()
    };
    reconcile::<ContactShadow>(w, wanted);
}

fn tile_key(tile: Tile) -> u64 {
    (((tile.x + 64) as u64) << 16) | (tile.y + 64) as u64
}

/// The stars of a machine's level, the floor marks of the active combos, the litter and the
/// jackpots that wait.
fn sync_machine_overlays(w: &mut World, stands: &[Stand]) {
    let tick = w.tick();
    let (pips, marks, litter, pops) = {
        let arcade = w.resource::<Arcade>();
        let (Ok(atlas), Ok(catalog)) = (
            w.table::<Atlas>(atlas::TABLE),
            w.table::<Catalog>(catalog::TABLE),
        ) else {
            return;
        };
        let stand_of = |id: u32| stands.iter().find(|stand| stand.id == id);
        let mut pips = Vec::new();
        let (star, crown) = (atlas.find("fx/star_pip"), atlas.find("fx/crown_pip"));
        for stand in stands.iter().filter(|stand| stand.levels && stand.level >= 2) {
            let top = Vec3::new(
                stand.centre.x,
                stand.centre.y + stand.height - 14.0,
                stand.front + FX_BIAS,
            );
            if stand.level >= MAX_LEVEL {
                if let Some(frame) = crown {
                    pips.push(Want {
                        key: u64::from(stand.id) << 8,
                        name: None,
                        position: top,
                        sprite: Sprite {
                            color: Color(CROWN_GOLD),
                            size: Vec2::splat(14.0),
                            ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                        },
                    });
                }
                continue;
            }
            let Some(frame) = star else {
                continue;
            };
            let count = u32::from(stand.level) - 1;
            for index in 0..count {
                let across = (index as f32 - (count - 1) as f32 * 0.5) * 9.0;
                pips.push(Want {
                    key: (u64::from(stand.id) << 8) | u64::from(index),
                    name: None,
                    position: top + Vec3::new(across, 0.0, 0.0),
                    sprite: Sprite {
                        size: Vec2::splat(10.0),
                        ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                    },
                });
            }
        }
        let mut combo_tiles: Vec<Tile> = arcade
            .combos
            .active
            .iter()
            .flat_map(|combo| combo.members.iter())
            .filter_map(|member| stand_of(*member))
            .flat_map(|stand| stand.tiles.iter().copied())
            .collect();
        combo_tiles.sort_unstable();
        combo_tiles.dedup();
        let marks: Vec<Want> = combo_tiles
            .into_iter()
            .filter_map(|tile| {
                let (transform, mut sprite) = tile_sprite(atlas, "ui/tile_combo", tile, COMBO_Z)?;
                sprite.alpha = AlphaMode::Blend;
                Some(Want {
                    key: tile_key(tile),
                    name: None,
                    position: transform.position,
                    sprite,
                })
            })
            .collect();
        let litter: Vec<Want> = atlas
            .find("fx/litter")
            .map(|frame| {
                arcade
                    .staff
                    .litter
                    .iter()
                    .map(|litter| {
                        let (x, y) = (litter.tile.x as f32, litter.tile.y as f32);
                        let at = iso::to_world(x + 0.5, y + 0.5);
                        Want {
                            key: u64::from(litter.id),
                            name: None,
                            position: Vec3::new(at.x, at.y - 6.0, iso::depth(x, y) + LITTER_BIAS),
                            sprite: atlas_sprite(atlas, frame, AlphaMode::Mask),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let stars: Vec<&AtlasSprite> = (0..)
            .map_while(|frame| atlas.find(&format!("fx/star.{frame}")))
            .collect();
        let pops: Vec<Want> = arcade
            .pops
            .iter()
            .filter_map(|pop| {
                let cycle = tick / POP_FRAME_TICKS + u64::from(pop.id);
                let frame = stars.get(cycle as usize % stars.len().max(1))?;
                let (bottom, front) = pick::pop_anchor(pop, &arcade.objects, catalog, atlas);
                Some(Want {
                    key: u64::from(pop.id),
                    name: Some(format!("jackpot-{}", pop.id)),
                    position: bottom.extend(front + FX_BIAS + 0.1),
                    sprite: Sprite {
                        color: Color(JACKPOT_GOLD),
                        size: Vec2::splat(pick::POP_SIZE),
                        ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                    },
                })
            })
            .collect();
        (pips, marks, litter, pops)
    };
    reconcile::<LevelPip>(w, pips);
    reconcile::<ComboMark>(w, marks);
    reconcile::<LitterSprite>(w, litter);
    reconcile::<JackpotSprite>(w, pops);
}

/// Smoke above a broken machine, and sparks above one that is close to failing.
fn sync_trouble(w: &mut World, stands: &[Stand]) {
    let mut shown: Vec<(u32, bool, Entity)> = w
        .query::<&Trouble>()
        .iter()
        .map(|(entity, trouble)| (trouble.object, trouble.broken, entity))
        .collect();
    for stand in stands {
        if !stand.levels || stand.condition >= QUICK_FIX_BELOW {
            continue;
        }
        let broken = stand.condition <= 0.0;
        let position = Vec3::new(
            stand.centre.x,
            stand.centre.y + stand.height - 6.0,
            stand.front + FX_BIAS,
        );
        let found = shown
            .iter()
            .position(|(object, was_broken, _)| *object == stand.id && *was_broken == broken);
        if let Some(at) = found {
            let (_, _, entity) = shown.swap_remove(at);
            if w.require::<Transform>(entity).position != position {
                w.require_mut::<Transform>(entity).position = position;
            }
            continue;
        }
        let emitter = if broken {
            Emitter {
                shape: Shape::Sphere(4.0),
                rate: 4.0,
                lifetime: 1.5,
                speed: 12.0,
                spread: 0.5,
                gravity: Vec3::new(0.0, 9.0, 0.0),
                drag: 0.7,
                size: [5.0, 13.0],
                color: [[0.34, 0.32, 0.4, 0.5], [0.28, 0.27, 0.33, 0.0]],
                additive: false,
                seed: u64::from(stand.id),
                bound: [-30.0, -10.0, -30.0, 30.0, 70.0, 30.0],
                ..Emitter::default()
            }
        } else {
            Emitter {
                rate: 2.5,
                lifetime: 0.4,
                speed: 56.0,
                spread: 1.5,
                gravity: Vec3::new(0.0, -210.0, 0.0),
                size: [3.5, 0.5],
                color: [[1.7, 1.4, 0.5, 1.0], [1.5, 0.5, 0.1, 0.0]],
                additive: true,
                seed: u64::from(stand.id),
                bound: [-40.0, -40.0, -40.0, 40.0, 40.0, 40.0],
                ..Emitter::default()
            }
        };
        w.spawn((
            flat(position),
            Ambient,
            emitter,
            Trouble {
                object: stand.id,
                broken,
            },
        ));
    }
    for (_, _, entity) in shown {
        w.despawn(entity);
    }
}

/// Starts the bursts that the tick asked for, and the sparkles over the room during a Fever.
fn sync_sparkles(w: &mut World) {
    let tick = w.tick();
    if tick % FEVER_BURST_TICKS == 0 {
        let over = {
            let arcade = w.resource::<Arcade>();
            if arcade.hype.in_fever() {
                let floor: Vec<Tile> = arcade
                    .plot
                    .tiles()
                    .filter(|tile| arcade.plot.has_floor(*tile))
                    .collect();
                let roll = tile_hash(tick as i32, (tick >> 32) as i32, 17);
                floor
                    .get(roll as usize % floor.len().max(1))
                    .map(|tile| (*tile, (roll >> 8) % 3))
            } else {
                None
            }
        };
        if let Some((tile, palette)) = over {
            w.resource_mut::<Effects>().burst(tile, palette as u8, 18);
        }
    }
    let bursts = std::mem::take(&mut w.resource_mut::<Effects>().bursts);
    for burst in bursts {
        let palette = usize::from(burst.palette.min(SPARK_MAGENTA));
        let slot = {
            let mut effects = w.resource_mut::<Effects>();
            let slot = effects.next_sparkler[palette] % SPARKLERS;
            effects.next_sparkler[palette] = (slot + 1) % SPARKLERS;
            slot
        };
        let Some(entity) = w.named(&format!("sparkler-{palette}-{slot}")) else {
            continue;
        };
        let at = iso::to_world(burst.tile.x as f32 + 0.5, burst.tile.y as f32 + 0.5);
        w.require_mut::<Transform>(entity).position = Vec3::new(at.x, at.y + 34.0, SPARK_Z);
        let mut emitter = w.require_mut::<Emitter>(entity);
        emitter.state.burst = emitter.state.burst.saturating_add(burst.count);
    }
}

fn sync_popups(w: &mut World) {
    let tick = w.tick();
    let active = w.resource_mut::<Effects>().prune(tick);
    if active {
        w.busy("animating world feedback");
    }
    let wanted: Vec<Want> = {
        let effects = w.resource::<Effects>();
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        effects
            .popups
            .iter()
            .filter_map(|popup| {
                let ticks = tick.saturating_sub(popup.born_tick);
                let count = (0u32..)
                    .take_while(|frame| atlas.find(&format!("{}.{frame}", popup.sprite)).is_some())
                    .count();
                let frame = if count == 0 {
                    atlas.find(&popup.sprite)?
                } else {
                    let index = (ticks / POPUP_FRAME_TICKS) as usize % count;
                    atlas.find(&format!("{}.{index}", popup.sprite))?
                };
                let age = ticks as f32 / POPUP_TICKS as f32;
                let rise = 1.0 - (1.0 - age) * (1.0 - age);
                let alpha = (1.0 - ((age - 0.55) / 0.45).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let at = iso::to_world(popup.tile.x as f32 + 0.5, popup.tile.y as f32 + 0.5);
                let z = iso::depth(popup.tile.x as f32, popup.tile.y as f32) + FX_BIAS + 0.2;
                Some(Want {
                    key: u64::from(popup.id),
                    name: None,
                    position: Vec3::new(at.x, at.y + 34.0 + rise * 26.0, z),
                    sprite: Sprite {
                        color: Color([1.0, 1.0, 1.0, alpha]),
                        ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                    },
                })
            })
            .collect()
    };
    reconcile::<PopupSprite>(w, wanted);
}

/// Shows the active frames on the items that a customer is using, and the idle frames on the
/// others. A broken item is dark, and an item that is close to failing flickers.
fn animate_objects(w: &mut World) {
    let tick = w.tick();
    let frames: Vec<(u32, [u16; 4], [f32; 4])> = {
        let arcade = w.resource::<Arcade>();
        let player = w.resource::<Player>();
        let ui = &player.ui;
        let accent = arcade.theme().and_then(|theme| glow_rgb(theme.accent));
        let base_tint = theme_tint(accent, 0.17);
        let linked_tint = theme_tint(accent, 0.42);
        let carried = match ui.tool {
            Tool::Move { id, .. } if ui.ghost_dragging => id,
            _ => 0,
        };
        let (Ok(atlas), Ok(catalog)) = (
            w.table::<Atlas>(atlas::TABLE),
            w.table::<Catalog>(catalog::TABLE),
        ) else {
            return;
        };
        arcade
            .objects
            .iter()
            .filter_map(|placed| {
                let def = catalog.item(&placed.item)?;
                let rotation = def.drawn_rotation(placed.rotation);
                let id = u64::from(placed.id);
                let broken = placed.condition <= 0.0;
                let failing = def.earns() && placed.condition < QUICK_FIX_BELOW;
                let active = if !broken && arcade.crowd.in_use(placed.id) {
                    atlas.frames(&def.sprite, "active", rotation)
                } else {
                    Vec::new()
                };
                let frame = if !active.is_empty() {
                    active[(tick / ACTIVE_FRAME_TICKS) as usize % active.len()]
                } else if broken {
                    atlas.find(&format!("{}/idle.{rotation}.0", def.sprite))?
                } else {
                    let idle = atlas.frames(&def.sprite, "idle", rotation);
                    let cycle = (tick + id * 11) / ATTRACT_FRAME_TICKS;
                    *idle.get(cycle as usize % idle.len().max(1))?
                };
                let mut tint = if broken {
                    BROKEN_TINT
                } else if failing && (tick / 4 + id * 7) % 16 < 2 {
                    FLICKER_TINT
                } else if arcade.theme_perk(placed.id).is_some() {
                    linked_tint
                } else {
                    base_tint
                };
                if placed.id == carried {
                    tint[3] = CARRIED_ALPHA;
                }
                Some((placed.id, frame.frame(), tint))
            })
            .collect()
    };
    for (_, (shown, sprite)) in w.query::<(&ObjectSprite, &mut Sprite)>().iter() {
        let Some((_, frame, tint)) = frames.iter().find(|(id, _, _)| *id == shown.object) else {
            continue;
        };
        if sprite.frame != *frame {
            sprite.frame = *frame;
        }
        if sprite.color.0 != *tint {
            sprite.color = Color(*tint);
        }
    }
}

/// The frame of a person: `walk`, `work` or `idle`, seen from the front or from the back.
fn person_frame<'a>(
    atlas: &'a Atlas,
    sprite: &str,
    pose: &str,
    back: u8,
    cycle: u64,
) -> Option<&'a AtlasSprite> {
    let frames = atlas.frames(sprite, pose, back);
    match frames.is_empty() {
        true => atlas.find(&format!("{sprite}/idle.{back}.0")),
        false => Some(frames[cycle as usize % frames.len()]),
    }
}

/// Whether a person who faces this way shows the back, and whether the sprite is mirrored.
fn turned(facing: Rotation) -> (u8, bool) {
    let turns = facing.quarter_turns();
    (u8::from(turns == 1 || turns == 2), turns == 3 || turns == 2)
}

fn emote_name(emote: Emote) -> &'static str {
    match emote {
        Emote::Heart => "fx/heart",
        Emote::Hungry => "fx/hungry",
        Emote::Tired => "fx/tired",
        Emote::Angry => "fx/angry",
        Emote::Vip => "fx/vip",
        Emote::NoPrizes => "fx/no_prizes",
        Emote::Ticket => "fx/ticket",
    }
}

/// Opacity of a pedestrian near the outer three tiles of the drawn neighbourhood so guests
/// glide in and out of sight even at minimum zoom.
fn street_fade(x: f32, y: f32) -> f32 {
    let min = EXTERIOR_MIN as f32;
    let max = (EXTERIOR_MAX + 1) as f32;
    ((x - min).min(max - x).min(y - min).min(max - y) / 3.0).clamp(0.0, 1.0)
}

/// Makes one sprite for each customer and moves it to where the customer stands. A customer
/// with an emote has it above the head.
fn sync_walkers(w: &mut World) {
    let tick = w.tick();
    let (walkers, emotes) = {
        let arcade = w.resource::<Arcade>();
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        let mut walkers = Vec::new();
        let mut emotes = Vec::new();
        for customer in &arcade.crowd.customers {
            let (back, mirrored) = turned(customer.facing);
            let pose = if customer.is_walking() { "walk" } else { "idle" };
            let sprite = format!("people/customer_{:02}", customer.look);
            let cycle = tick / WALK_FRAME_TICKS + u64::from(customer.id);
            let Some(frame) = person_frame(atlas, &sprite, pose, back, cycle) else {
                continue;
            };
            let at = iso::to_world(customer.x, customer.y);
            let depth = iso::depth(customer.x - 0.5, customer.y - 0.5);
            let alpha = street_fade(customer.x, customer.y);
            walkers.push(Want {
                key: u64::from(customer.id),
                name: Some(format!("customer-{}", customer.id)),
                position: at.extend(depth + WALKER_BIAS),
                sprite: Sprite {
                    flip: [mirrored, false],
                    color: Color([1.0, 1.0, 1.0, alpha]),
                    ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                },
            });
            let bubble = customer
                .emote
                .filter(|(_, until)| tick < *until)
                .and_then(|(emote, _)| atlas.find(emote_name(emote)));
            if let Some(bubble) = bubble {
                emotes.push(Want {
                    key: u64::from(customer.id),
                    name: None,
                    position: Vec3::new(at.x, at.y + f32::from(frame.h) + 3.0, depth + FX_BIAS),
                    sprite: Sprite {
                        color: Color([1.0, 1.0, 1.0, alpha]),
                        ..atlas_sprite(atlas, bubble, AlphaMode::Blend)
                    },
                });
            }
        }
        (walkers, emotes)
    };
    reconcile::<Walker>(w, walkers);
    reconcile::<EmoteBadge>(w, emotes);
}

/// Makes one sprite for each member of staff: walking, at work or waiting.
fn sync_staff(w: &mut World) {
    let tick = w.tick();
    let wanted: Vec<Want> = {
        let arcade = w.resource::<Arcade>();
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        arcade
            .staff
            .members
            .iter()
            .filter_map(|member| {
                let (back, mirrored) = turned(member.facing);
                let id = u64::from(member.id);
                let (pose, cycle) = if !member.path.is_empty() {
                    ("walk", tick / WALK_FRAME_TICKS + id)
                } else if member.is_working() {
                    ("work", tick / WORK_FRAME_TICKS + id)
                } else {
                    ("idle", 0)
                };
                let sprite = format!("people/{}", member.role.name());
                let frame = person_frame(atlas, &sprite, pose, back, cycle)?;
                let at = iso::to_world(member.x, member.y);
                let depth = iso::depth(member.x - 0.5, member.y - 0.5);
                Some(Want {
                    key: id,
                    name: Some(format!("staff-{}", member.id)),
                    position: at.extend(depth + STAFF_BIAS),
                    sprite: Sprite {
                        flip: [mirrored, false],
                        ..atlas_sprite(atlas, frame, AlphaMode::Blend)
                    },
                })
            })
            .collect()
    };
    reconcile::<StaffWalker>(w, wanted);
}

fn aim_camera(w: &mut World) {
    let (view, viewport) = {
        let lens = w.resource::<Lens>();
        (lens.view, lens.viewport)
    };
    let height = if viewport == Vec2::ZERO {
        DEFAULT_VIEW_HEIGHT
    } else {
        view.visible_height(viewport)
    };
    let position = Vec3::new(view.centre.x, view.centre.y, CAMERA_Z);
    if w.require::<Transform>("camera").position != position {
        w.require_mut::<Transform>("camera").position = position;
    }
    let projection = Projection::Orthographic {
        height,
        integer_scale: false,
    };
    if w.require::<Camera>("camera").projection != projection {
        w.require_mut::<Camera>("camera").projection = projection;
    }
}

/// A sprite of a 1 by 1 tile image whose south corner is on the image's bottom edge.
fn tile_sprite(atlas: &Atlas, name: &str, tile: Tile, z: f32) -> Option<(Transform, Sprite)> {
    let frame = atlas.find(name)?;
    let south = iso::to_world((tile.x + 1) as f32, (tile.y + 1) as f32);
    Some((
        Transform::at(south.x, south.y, z),
        atlas_sprite(atlas, frame, AlphaMode::Mask),
    ))
}

/// A sprite of something that stands on `width` by `depth` tiles with its north corner at
/// `at`.
fn prop_sprite(
    atlas: &Atlas,
    name: &str,
    at: Tile,
    width: i32,
    depth: i32,
) -> Option<(Transform, Sprite)> {
    let frame = atlas.find(name)?;
    let south = iso::to_world((at.x + width) as f32, (at.y + depth) as f32);
    let front = iso::depth((at.x + width - 1) as f32, (at.y + depth - 1) as f32);
    Some((
        Transform::at(south.x, south.y, front + OBJECT_BIAS),
        Sprite {
            anchor: Vec2::new(width as f32 / (width + depth) as f32, 0.0),
            ..atlas_sprite(atlas, frame, AlphaMode::Blend)
        },
    ))
}

/// The ground of a tile outside the plot: the front street along x, the side street along y,
/// their pavements, and grass.
pub fn exterior_ground(x: i32, y: i32) -> &'static str {
    let road = EDGE + 2..=EDGE + 4;
    let on_front_road = road.contains(&y);
    let on_side_road = road.contains(&x);
    let near_crossing = |along: i32| (EDGE..=EDGE + 4).contains(&along);
    let (kerb, middle) = (EDGE + 1, EDGE + 3);
    if on_front_road && on_side_road {
        "ground/asphalt"
    } else if on_front_road {
        if x == kerb {
            "ground/crosswalk_x"
        } else if y == middle && !near_crossing(x) {
            "ground/road_dash_x"
        } else {
            "ground/asphalt"
        }
    } else if on_side_road {
        if y == kerb {
            "ground/crosswalk_y"
        } else if x == middle && !near_crossing(y) {
            "ground/road_dash_y"
        } else {
            "ground/asphalt"
        }
    } else if (EDGE..=kerb).contains(&x) || (EDGE..=kerb).contains(&y) {
        "ground/paver"
    } else {
        "ground/grass"
    }
}

/// Whether a tile is on the row of pavement next to the plot. What stands there depends on
/// the entrances, so it is drawn with the plot.
fn on_kerb_strip(x: i32, y: i32) -> bool {
    (y == EDGE && (0..=EDGE).contains(&x)) || (x == EDGE && (0..EDGE).contains(&y))
}

/// A tree of a grove on a grass tile, when the tile has one. Groves are clusters: one cell of
/// 3 by 3 tiles in four holds a grove, and three tiles in five of a grove hold a tree.
fn grove(x: i32, y: i32) -> Option<&'static str> {
    let cell = tile_hash(x.div_euclid(3), y.div_euclid(3), 7);
    if cell % 4 != 0 || tile_hash(x, y, 11) % 5 >= 3 {
        return None;
    }
    Some(if tile_hash(x, y, 13) % 2 == 0 {
        "world/tree_a"
    } else {
        "world/tree_b"
    })
}

/// What stands on a tile outside the plot, with its footprint, before the entrances clear
/// their walkways. The row of pavement next to the plot has lamps, benches and corner
/// planters. The row beyond it and the roads stay clear. A hedge closes the far side of the
/// streets, and the park behind the plot has groves of trees.
pub fn exterior_prop(x: i32, y: i32) -> Option<(&'static str, i32, i32)> {
    let last = EDGE - 1;
    let strip = |along: i32, bench: &'static str| match along {
        along if !(0..EDGE).contains(&along) => None,
        along if along == 0 || along == last => Some("world/planter"),
        along if along % 6 == 2 => Some("world/lamp"),
        along if along % 8 == 4 => Some(bench),
        _ => None,
    };
    let prop = if (x, y) == (EDGE, EDGE) {
        Some("world/planter")
    } else if y == EDGE {
        strip(x, "world/bench_out")
    } else if x == EDGE {
        strip(y, "world/bench_out_e")
    } else {
        let open = |along: i32| (EDGE..=EDGE + 4).contains(&along);
        let park = (x < 0 || y < 0) && x < EDGE && y < EDGE;
        let clear = x != -1 && y != -1 && x + y >= NEAREST_PROP_DEPTH;
        if (y == EXTERIOR_MAX && !open(x)) || (x == EXTERIOR_MAX && !open(y)) {
            Some("world/hedge")
        } else if park && clear {
            grove(x, y)
        } else {
            None
        }
    };
    prop.map(|name| (name, 1, 1))
}

fn lip_name(ground: &str, tile: Tile, east: bool) -> &'static str {
    match (ground, east) {
        ("ground/paver", false) => "world/lip_paver_s",
        ("ground/paver", true) => "world/lip_paver_e",
        (
            "ground/asphalt"
            | "ground/road_dash_x"
            | "ground/road_dash_y"
            | "ground/crosswalk_x"
            | "ground/crosswalk_y",
            false,
        ) => "world/lip_road_s",
        (
            "ground/asphalt"
            | "ground/road_dash_x"
            | "ground/road_dash_y"
            | "ground/crosswalk_x"
            | "ground/crosswalk_y",
            true,
        ) => "world/lip_road_e",
        (_, false) if tile_hash(tile.x, tile.y, 19) % 2 == 1 => "world/lip_grass_s.1",
        (_, false) => "world/lip_grass_s",
        (_, true) if tile_hash(tile.x, tile.y, 19) % 2 == 1 => "world/lip_grass_e.1",
        (_, true) => "world/lip_grass_e",
    }
}

fn lip_sprite(atlas: &Atlas, name: &str, tile: Tile) -> Option<(Transform, Sprite)> {
    let frame = atlas.find(name)?;
    let south = iso::to_world((tile.x + 1) as f32, (tile.y + 1) as f32);
    Some((
        Transform::at(south.x, south.y - LIP_HEIGHT, LIP_Z),
        Sprite {
            anchor: Vec2::new(0.5, 0.0),
            ..atlas_sprite(atlas, frame, AlphaMode::Blend)
        },
    ))
}

/// The sprites of the neighbourhood around the plot. They are made once.
fn exterior_sprites(w: &World) -> Vec<(Transform, Sprite, Exterior)> {
    let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
        return Vec::new();
    };
    let size = Arcade::PLOT_SIZE;
    let mut sprites = Vec::new();
    for y in EXTERIOR_MIN..=EXTERIOR_MAX {
        for x in EXTERIOR_MIN..=EXTERIOR_MAX {
            if (0..size).contains(&x) && (0..size).contains(&y) {
                continue;
            }
            let tile = Tile::new(x, y);
            let surface = exterior_ground(x, y);
            let ground = match surface {
                "ground/grass" => grass_name(atlas, tile),
                other => other.to_owned(),
            };
            if let Some((transform, sprite)) = tile_sprite(atlas, &ground, tile, GROUND_Z) {
                sprites.push((transform, sprite, Exterior));
            }
            if y == EXTERIOR_MAX {
                if let Some((transform, sprite)) =
                    lip_sprite(atlas, lip_name(surface, tile, false), tile)
                {
                    sprites.push((transform, sprite, Exterior));
                }
            }
            if x == EXTERIOR_MAX {
                if let Some((transform, sprite)) =
                    lip_sprite(atlas, lip_name(surface, tile, true), tile)
                {
                    sprites.push((transform, sprite, Exterior));
                }
            }
            if on_kerb_strip(x, y) {
                continue;
            }
            let Some((name, width, depth)) = exterior_prop(x, y) else {
                continue;
            };
            let Some((transform, sprite)) = prop_sprite(atlas, name, tile, width, depth) else {
                continue;
            };
            sprites.push((transform, sprite, Exterior));
        }
    }
    sprites
}

/// One lane of a street. Cars keep to the right: the lane next to the plot runs toward the
/// lower coordinates on the front street, and toward the higher ones on the side street.
struct Lane {
    /// The row of a lane of the front street, or the column of a lane of the side street.
    line: i32,
    along_x: bool,
    /// Whether the cars go toward the higher coordinates.
    forward: bool,
    /// The rotation of the car sprites: 0 faces +x, and each next one is a quarter turn.
    facing: u8,
}

const LANES: [Lane; 4] = [
    Lane {
        line: EDGE + 2,
        along_x: true,
        forward: false,
        facing: 2,
    },
    Lane {
        line: EDGE + 4,
        along_x: true,
        forward: true,
        facing: 0,
    },
    Lane {
        line: EDGE + 2,
        along_x: false,
        forward: true,
        facing: 1,
    },
    Lane {
        line: EDGE + 4,
        along_x: false,
        forward: false,
        facing: 3,
    },
];

/// The colours of the two cars of each lane.
const CAR_COLOURS: [[&str; 2]; 4] = [
    ["red", "gold"],
    ["blue", "mint"],
    ["mint", "red"],
    ["gold", "blue"],
];

pub const CARS_IN_A_LANE: usize = 2;
/// Tiles that a car drives in a second.
pub const TRAFFIC_SPEED: f32 = 3.2;
/// A car is not drawn in the first and the last tiles of its lap, where it goes back to the
/// start of the lane.
pub const LANE_MARGIN: f32 = 1.5;
/// The length of a lap in tiles: the drawn street and a margin at each end.
pub const LANE_SPAN: f32 = (EXTERIOR_MAX + 1 - EXTERIOR_MIN) as f32 + 2.0 * LANE_MARGIN;
/// Half the length of a car, in tiles.
pub const CAR_HALF_LENGTH: f32 = 1.0;
/// The floor coordinate of the middle of the crossing of the two streets, on both axes.
pub const CROSSING_MIDDLE: f32 = EDGE as f32 + 3.5;

/// Where the cars of a lane are on their lap at tick 0. A car of the front street is in the
/// middle of the crossing when the cars of the side street are a quarter of a lap away from
/// it, so two cars never meet there.
fn lane_phase(lane: &Lane, car: usize) -> f32 {
    let start = EXTERIOR_MIN as f32 - LANE_MARGIN;
    let to_crossing = if lane.forward {
        CROSSING_MIDDLE - start
    } else {
        start + LANE_SPAN - CROSSING_MIDDLE
    };
    let quarter = if lane.along_x { 0.0 } else { 0.25 };
    let phase = to_crossing / LANE_SPAN - quarter + car as f32 / CARS_IN_A_LANE as f32;
    phase.rem_euclid(1.0)
}

/// The cars of the streets: the lane, the place on the lap at tick 0 and the speed of each.
pub fn traffic_plan() -> Vec<TrafficCar> {
    let mut cars = Vec::new();
    for (lane, row) in LANES.iter().enumerate() {
        for car in 0..CARS_IN_A_LANE {
            cars.push(TrafficCar {
                lane: lane as u8,
                part: CAR_BODY,
                phase: lane_phase(row, car),
                speed: TRAFFIC_SPEED,
            });
        }
    }
    cars
}

/// The floor point of the middle of a car at a tick, and whether this part of the car is drawn.
pub fn traffic_at(car: &TrafficCar, tick: u64, hz: u32) -> (f32, f32, bool) {
    let lane = &LANES[usize::from(car.lane) % LANES.len()];
    let lap_ticks = (LANE_SPAN / car.speed.max(0.01) * hz as f32).round().max(1.0) as u64;
    let lap = (tick % lap_ticks) as f32 / lap_ticks as f32;
    let raw = (car.phase + lap).rem_euclid(1.0) * LANE_SPAN;
    let start = EXTERIOR_MIN as f32 - LANE_MARGIN;
    let along = if lane.forward {
        start + raw
    } else {
        start + LANE_SPAN - raw
    };
    let across = lane.line as f32 + 0.5;
    let dir = if lane.forward { 1.0 } else { -1.0 };
    let on_road = match car.part {
        CAR_HEADLIGHT => {
            let beam = along + dir * 2.1;
            (EXTERIOR_MIN as f32 + 0.7..=EXTERIOR_MAX as f32 + 0.3).contains(&beam)
        }
        CAR_TAILLIGHT => {
            let rear = along - dir * 0.95;
            (EXTERIOR_MIN as f32 + 0.2..=EXTERIOR_MAX as f32 + 0.8).contains(&rear)
        }
        _ => true,
    };
    let shown = (LANE_MARGIN..=LANE_SPAN - LANE_MARGIN).contains(&raw) && on_road;
    if lane.along_x {
        (along, across, shown)
    } else {
        (across, along, shown)
    }
}

/// How far a part of a car is drawn from where its sprite stands: the way the car has driven
/// from its place at tick 0. A car that is not drawn has no size, so the renderer shows nothing
/// of it between the tick where it leaves the street and the tick where it comes back.
fn traffic_offset(car: &TrafficCar, tick: u64, hz: u32) -> Offset {
    let (home_x, home_y, _) = traffic_at(car, 0, hz);
    let (x, y, shown) = traffic_at(car, tick, hz);
    let moved = iso::to_world(x - home_x, y - home_y);
    let nearer = if car.part == CAR_HEADLIGHT {
        0.0
    } else {
        iso::depth(x - home_x, y - home_y)
    };
    Offset(Transform {
        position: moved.extend(nearer),
        scale: if shown { Vec3::ONE } else { Vec3::ZERO },
        ..Transform::default()
    })
}

/// The three sprites of each car, where the car is at tick 0.
fn traffic_sprites(w: &World) -> Vec<(Transform, Sprite, Ambient, TrafficCar)> {
    let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
        return Vec::new();
    };
    let hz = w.hz();
    let mut sprites = Vec::new();
    for (index, car) in traffic_plan().into_iter().enumerate() {
        let lane = &LANES[usize::from(car.lane)];
        let colour = CAR_COLOURS[usize::from(car.lane)][index % CARS_IN_A_LANE];
        let name = format!("world/car_{colour}.{}", lane.facing);
        let Some(frame) = atlas.find(&name) else {
            continue;
        };
        let (x, y, _) = traffic_at(&car, 0, hz);
        let (ahead_x, ahead_y) = match (lane.along_x, lane.forward) {
            (true, true) => (1.0, 0.0),
            (true, false) => (-1.0, 0.0),
            (false, true) => (0.0, 1.0),
            (false, false) => (0.0, -1.0),
        };
        let (half_x, half_y) = if lane.along_x {
            (CAR_HALF_LENGTH, 0.5)
        } else {
            (0.5, CAR_HALF_LENGTH)
        };
        let south = iso::to_world(x + half_x, y + half_y);
        let depth = iso::depth(x + half_x - 1.0, y + half_y - 1.0) + OBJECT_BIAS;
        let part = |part: u8| TrafficCar { part, ..car };
        sprites.push((
            Transform::at(south.x, south.y, depth),
            Sprite {
                anchor: Vec2::new(half_x / (half_x + half_y), 0.0),
                ..atlas_sprite(atlas, frame, AlphaMode::Blend)
            },
            Ambient,
            part(CAR_BODY),
        ));
        let road = iso::to_world(x + ahead_x * 2.1, y + ahead_y * 2.1);
        sprites.push((
            Transform::at(road.x, road.y, GLOW_Z),
            pool_sprite(Vec2::new(92.0, 46.0), HEADLIGHT),
            Ambient,
            part(CAR_HEADLIGHT),
        ));
        // The rear of a car that drives toward the viewer is behind its body.
        let behind = if lane.forward { -0.01 } else { 0.01 };
        let rear = iso::to_world(x - ahead_x * 0.95, y - ahead_y * 0.95);
        sprites.push((
            Transform::at(rear.x, rear.y + 9.0, depth + behind),
            pool_sprite(Vec2::splat(12.0), TAILLIGHT),
            Ambient,
            part(CAR_TAILLIGHT),
        ));
    }
    sprites
}

/// The path from an entrance to its street.
struct Walkway {
    /// The tiles from the tile outside the door to the tile on the plot's border, without the
    /// tiles that have floor.
    tiles: Vec<Tile>,
    /// Whether the path runs to the front street, along y. Otherwise it runs to the side
    /// street, along x.
    to_front: bool,
    /// Column (for the front kerb) or row (for the side kerb) where this entrance meets the street.
    crossing: i32,
}

/// The paths from the entrances to the streets, their tiles in order, and the tile outside each
/// entrance. A path runs south or east from a door that faces a street.
fn walkways(arcade: &Arcade) -> (Vec<Walkway>, Vec<Tile>, Vec<Tile>) {
    let plot = &arcade.plot;
    let mut ways = Vec::new();
    let mut path = Vec::new();
    let mut mats = Vec::new();
    for door in plot.entrances() {
        let (street, inner) = street_for(arcade, door);
        let outside = if door.near() == inner {
            door.far()
        } else {
            door.near()
        };
        if plot.contains(outside) {
            mats.push(outside);
        }
        let faces_street = !plot.has_floor(door.near());
        if faces_street {
            let tiles: Vec<Tile> = if plot.contains(outside) {
                Tile::rectangle(outside, street)
                    .filter(|tile| !plot.has_floor(*tile))
                    .collect()
            } else {
                Vec::new()
            };
            path.extend(&tiles);
            let to_front = door.side == Side::North;
            ways.push(Walkway {
                tiles,
                to_front,
                crossing: if to_front { street.x } else { street.y },
            });
        }
    }
    path.sort_unstable();
    path.dedup();
    mats.sort_unstable();
    mats.dedup();
    (ways, path, mats)
}

/// The planters and lamps beside the walkways, on the plot. A pair of planters stands where a
/// walkway leaves the owned lot, and a pair of lamps every 4 tiles from there to the street.
/// The last tile before the kerb has none, because the kerb has its own planters there.
fn walkway_props(plot: &Plot, ways: &[Walkway]) -> Vec<(Tile, &'static str)> {
    let mut props = Vec::new();
    for way in ways {
        let beyond_the_lot = way.tiles.iter().filter(|tile| !plot.is_owned(**tile));
        for (step, tile) in beyond_the_lot.enumerate() {
            let prop = match step {
                0 => "world/planter",
                step if step % 4 == 2 && way.tiles.last() != Some(tile) => "world/lamp",
                _ => continue,
            };
            let sides = if way.to_front {
                [tile.offset(-1, 0), tile.offset(1, 0)]
            } else {
                [tile.offset(0, -1), tile.offset(0, 1)]
            };
            props.extend(sides.map(|side| (side, prop)));
        }
    }
    props.sort_unstable();
    props.dedup_by_key(|(tile, _)| *tile);
    props
}

fn ground_name(atlas: &Atlas, plot: &Plot, path: &[Tile], tile: Tile) -> String {
    match plot.floor(tile) {
        Some(style) => {
            let variant = tile_hash(tile.x, tile.y, 1) % 4;
            variant_name(atlas, &format!("floors/{style}"), variant)
        }
        None if path.binary_search(&tile).is_ok() => "ground/paver".to_owned(),
        None if plot.is_owned(tile) => "ground/lot".to_owned(),
        None => grass_name(atlas, tile),
    }
}

/// The name of a back wall segment. Three in ten carry a poster or a piece of art.
fn back_wall_name(atlas: &Atlas, style: &str, part: &str, tile: Tile) -> String {
    let variant = match tile_hash(tile.x, tile.y, 5) % 20 {
        0..=13 => 0,
        14..=16 => 1,
        _ => 2,
    };
    variant_name(atlas, &format!("walls/{style}/{part}"), variant)
}

fn lamp_lights(tile: Tile, position: Vec3, sprite: &Sprite) -> [(Vec3, Sprite); 2] {
    let foot = iso::to_world(tile.x as f32 + 0.5, tile.y as f32 + 0.5);
    let lantern = position + Vec3::new(0.0, sprite.size.y - 22.0, 0.01);
    [
        (
            foot.extend(GLOW_Z),
            pool_sprite(Vec2::new(150.0, 75.0), LAMP_POOL),
        ),
        (lantern, pool_sprite(Vec2::splat(34.0), LAMP_HALO)),
    ]
}

/// A tree on a tile of the plot that the player does not own. The groves grow in the park at
/// the back of the plot, away from the streets.
fn yard_prop(tile: Tile) -> Option<&'static str> {
    (tile.x <= 5 || tile.y <= 5)
        .then(|| grove(tile.x, tile.y))
        .flatten()
}

/// Every sprite of the plot's ground, walls and props, and of the kerb in front of the plot.
fn layout_wants(w: &World) -> Vec<Want> {
    let arcade = w.resource::<Arcade>();
    let plot = &arcade.plot;
    let (Ok(atlas), Ok(catalog)) = (
        w.table::<Atlas>(atlas::TABLE),
        w.table::<Catalog>(catalog::TABLE),
    ) else {
        return Vec::new();
    };
    let (ways, path, mats) = walkways(&arcade);
    let theme = arcade.theme();
    let accent = theme.and_then(|theme| glow_rgb(theme.accent));
    let floor_tint = theme_tint(accent, 0.32);
    let wall_tint = theme_tint(accent, 0.53);
    let rug = theme.map(|theme| format!("themes/{}/rug", theme.id));
    let covered = arcade.objects.covered(catalog, None);
    let mut wants = Vec::new();
    let mut want = |kind: LayoutKind, tile: Tile, slot: u8, position: Vec3, sprite: Sprite| {
        wants.push(Want {
            key: layout_key(kind, tile, slot),
            name: None,
            position,
            sprite,
        });
    };
    for tile in plot.tiles() {
        let name = ground_name(atlas, plot, &path, tile);
        if let Some((at, mut sprite)) = tile_sprite(atlas, &name, tile, GROUND_Z) {
            if plot.has_floor(tile) {
                sprite.color = Color(floor_tint);
            }
            want(LayoutKind::Ground, tile, 0, at.position, sprite);
        }
    }
    for tile in mats {
        let name = rug.as_deref().unwrap_or("world/mat");
        if let Some((at, sprite)) = tile_sprite(atlas, name, tile, DECAL_Z) {
            want(LayoutKind::Decal, tile, 0, at.position, sprite);
        }
    }
    let style = &plot.wall_style;
    for (edge, wall, door) in plot.walls() {
        let doorway = wall == Wall::Interior && door;
        let (tile, slot, part, bias) = match (plot.has_floor(edge.near()), edge.side, door) {
            (true, Side::North, _) if doorway => (edge.near(), WALL_NORTH, "arch_n", BACK_WALL_BIAS),
            (true, Side::West, _) if doorway => (edge.near(), WALL_WEST, "arch_w", BACK_WALL_BIAS),
            (true, Side::North, false) => (edge.near(), WALL_NORTH, "back_n", BACK_WALL_BIAS),
            (true, Side::North, true) => (edge.near(), WALL_NORTH, "door_n", BACK_WALL_BIAS),
            (true, Side::West, false) => (edge.near(), WALL_WEST, "back_w", BACK_WALL_BIAS),
            (true, Side::West, true) => (edge.near(), WALL_WEST, "door_w", BACK_WALL_BIAS),
            (false, Side::North, false) => (edge.far(), WALL_SOUTH, "curb_s", CURB_BIAS),
            (false, Side::North, true) => (edge.far(), WALL_SOUTH, "gate_s", CURB_BIAS),
            (false, Side::West, false) => (edge.far(), WALL_EAST, "curb_e", CURB_BIAS),
            (false, Side::West, true) => (edge.far(), WALL_EAST, "gate_e", CURB_BIAS),
        };
        let z = iso::depth(tile.x as f32, tile.y as f32) + bias;
        let name = match part {
            "back_n" | "back_w" => back_wall_name(atlas, style, part, tile),
            _ => format!("walls/{style}/{part}"),
        };
        let Some((at, mut sprite)) = tile_sprite(atlas, &name, tile, z) else {
            continue;
        };
        let hides_an_item = wall == Wall::Interior
            && !door
            && covered.binary_search(&edge.far()).is_ok();
        sprite.color = Color(wall_tint);
        if hides_an_item {
            sprite.alpha = AlphaMode::Blend;
            sprite.color.0[3] = WALL_CUTAWAY[3];
        }
        want(LayoutKind::Wall, tile, slot, at.position, sprite);
        if let Some(theme) = theme.filter(|_| wall == Wall::Exterior && !door) {
            let face = match part {
                "back_n" if tile.x % 3 == 1 => "banner_n",
                "back_w" if tile.y % 3 == 1 => "banner_w",
                _ => continue,
            };
            let name = format!("themes/{}/{face}", theme.id);
            if let Some((at, banner)) = tile_sprite(atlas, &name, tile, z + 0.01) {
                want(LayoutKind::Decal, tile, slot + 1, at.position, banner);
            }
        }
    }
    let mut prop = |tile: Tile, name: &str| {
        let Some((at, sprite)) = prop_sprite(atlas, name, tile, 1, 1) else {
            return;
        };
        if name == "world/lamp" {
            let lights = lamp_lights(tile, at.position, &sprite);
            for (slot, (light_at, light)) in lights.into_iter().enumerate() {
                want(LayoutKind::Prop, tile, slot as u8 + 1, light_at, light);
            }
        }
        want(LayoutKind::Prop, tile, 0, at.position, sprite);
    };
    let beside_walkways = walkway_props(plot, &ways);
    for tile in plot.tiles() {
        if plot.is_owned(tile) || path.binary_search(&tile).is_ok() {
            continue;
        }
        let beside = beside_walkways
            .binary_search_by_key(&tile, |(at, _)| *at)
            .ok()
            .map(|at| beside_walkways[at].1);
        if let Some(name) = beside.or_else(|| yard_prop(tile)) {
            prop(tile, name);
        }
    }
    let crossings = |to_front: bool| -> Vec<i32> {
        ways.iter()
            .filter(|way| way.to_front == to_front)
            .map(|way| way.crossing)
            .collect()
    };
    let (columns, rows) = (crossings(true), crossings(false));
    for along in 0..=EDGE {
        let corner = along == EDGE;
        for (front, tile, crossings) in [
            (true, Tile::new(along, EDGE), &columns),
            (false, Tile::new(EDGE, along), &rows),
        ] {
            // The corner tile is on both rows of pavement. It is drawn once.
            if (corner && !front) || crossings.contains(&along) {
                continue;
            }
            let beside = !corner
                && (crossings.contains(&(along - 1)) || crossings.contains(&(along + 1)));
            let planned = exterior_prop(tile.x, tile.y).map(|(name, _, _)| name);
            if let Some(name) = if beside { Some("world/planter") } else { planned } {
                prop(tile, name);
            }
        }
    }
    wants
}

/// The sprite of an item whose rotated footprint has its north corner at `at`.
fn item_sprite(
    atlas: &Atlas,
    def: &ItemDef,
    at: Tile,
    rotation: Rotation,
    bias: f32,
) -> Option<(Transform, Sprite)> {
    let standing = pick::standing(atlas, def, at, rotation)?;
    Some((
        Transform::at(standing.south.x, standing.south.y, standing.front + bias),
        Sprite {
            anchor: Vec2::new(standing.anchor_x(), 0.0),
            ..atlas_sprite(atlas, standing.frame, AlphaMode::Blend)
        },
    ))
}

/// Makes one sprite for each placed item, and moves the sprite of an item that moved. The
/// frame and the tint of a sprite are left to `animate_objects`.
fn sync_objects(w: &mut World) {
    let wanted: Vec<(u32, Transform, Sprite)> = {
        let arcade = w.resource::<Arcade>();
        let (Ok(atlas), Ok(catalog)) = (
            w.table::<Atlas>(atlas::TABLE),
            w.table::<Catalog>(catalog::TABLE),
        ) else {
            return;
        };
        arcade
            .objects
            .iter()
            .filter_map(|placed| {
                let def = catalog.item(&placed.item)?;
                let (transform, sprite) =
                    item_sprite(atlas, def, placed.at, placed.rotation, OBJECT_BIAS)?;
                Some((placed.id, transform, sprite))
            })
            .collect()
    };
    let mut shown: Vec<(u32, Entity)> = w
        .query::<&ObjectSprite>()
        .iter()
        .map(|(entity, row)| (row.object, entity))
        .collect();
    for (id, transform, sprite) in wanted {
        let Some(at) = shown.iter().position(|(object, _)| *object == id) else {
            let object = ObjectSprite { object: id };
            w.spawn_named(format!("object-{id}"), (transform, sprite, object));
            continue;
        };
        let (_, entity) = shown.swap_remove(at);
        if w.require::<Transform>(entity).position != transform.position {
            w.require_mut::<Transform>(entity).position = transform.position;
        }
        let same = {
            let now = w.require::<Sprite>(entity);
            now.size == sprite.size && now.anchor == sprite.anchor && now.texture == sprite.texture
        };
        if !same {
            *w.require_mut::<Sprite>(entity) = sprite;
        }
    }
    for (_, entity) in shown {
        w.despawn(entity);
    }
}

/// The cursor sprites and a key that changes when they must be rebuilt.
fn cursor_sprites(w: &World) -> (String, Vec<(Transform, Sprite, Cursor)>) {
    let arcade = w.resource::<Arcade>();
    let player = w.resource::<Player>();
    let ui = &player.ui;
    let (Ok(atlas), Ok(catalog), Ok(tuning)) = (
        w.table::<Atlas>(atlas::TABLE),
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(crate::tuning::TABLE),
    ) else {
        return (String::new(), Vec::new());
    };
    let mut marks: Vec<(&str, Tile)> = Vec::new();
    let mut sprites = Vec::new();
    let ghost = play::ghost(&arcade, ui, catalog);
    if let Some(ghost) = &ghost {
        if let Some(def) = catalog.item(&ghost.item) {
            let mark = if ghost.allowed {
                "ui/tile_ok"
            } else {
                "ui/tile_bad"
            };
            if let Some(preview) = &ui.ghost.preview {
                for (ids, highlight) in [
                    (&preview.lost, "ui/tile_bad"),
                    (&preview.gained, "ui/tile_ok"),
                ] {
                    for placed in ids.iter().filter_map(|id| arcade.objects.get(*id)) {
                        if matches!(ui.tool, Tool::Move { id, .. } if id == placed.id) {
                            continue;
                        }
                        if let Some(item) = catalog.item(&placed.item) {
                            marks.extend(item.tiles(placed.at, placed.rotation).map(|tile| (highlight, tile)));
                        }
                    }
                }
            }
            marks.extend(def.tiles(ghost.at, ghost.rotation).map(|tile| (mark, tile)));
            let spots = def.interaction_tiles(ghost.at, ghost.rotation);
            marks.extend(spots.into_iter().map(|tile| ("ui/tile_use", tile)));
            if let Some((mut transform, mut sprite)) =
                item_sprite(atlas, def, ghost.at, ghost.rotation, GHOST_BIAS)
            {
                if ui.ghost_dragging && matches!(ui.tool, Tool::Move { .. }) {
                    transform.position.y += CARRY_LIFT;
                }
                sprite.alpha = AlphaMode::Blend;
                sprite.color = Color::hex(if ghost.allowed {
                    "#ffffffc8"
                } else {
                    "#ff7a7ac8"
                });
                sprites.push((transform, sprite, Cursor));
            }
        }
    }
    match &ui.tool {
        Tool::Inspect => {
            let selected = arcade.objects.get(ui.selected);
            if let Some((placed, def)) = selected.and_then(|p| Some((p, catalog.item(&p.item)?))) {
                let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
                marks.extend(body.iter().map(|tile| ("ui/tile_select", *tile)));
                let spots = def.interaction_tiles(placed.at, placed.rotation);
                marks.extend(
                    spots
                        .into_iter()
                        .filter(|tile| arcade.plot.open_to(&body, *tile))
                        .map(|tile| ("ui/tile_use", tile)),
                );
            }
        }
        Tool::Floor { style } if ui.dragging => {
            let quote = arcade.expand_floor_quote(catalog, tuning, ui.drag_from, ui.drag_to, style);
            match &quote {
                Ok(q) if q.total_cost() <= arcade.cash => {
                    for tile in Tile::rectangle(ui.drag_from, ui.drag_to).take(MAX_MARKS) {
                        let mark = if arcade.plot.is_owned(tile) {
                            "ui/tile_ok"
                        } else {
                            "ui/tile_buy"
                        };
                        marks.push((mark, tile));
                    }
                }
                _ => {
                    marks.extend(
                        Tile::rectangle(ui.drag_from, ui.drag_to)
                            .take(MAX_MARKS)
                            .map(|tile| ("ui/tile_bad", tile)),
                    );
                }
            }
        }
        Tool::Erase if ui.dragging => marks.extend(
            Tile::rectangle(ui.drag_from, ui.drag_to)
                .take(MAX_MARKS)
                .map(|tile| ("ui/tile_bad", tile)),
        ),
        Tool::Land if ui.dragging => {
            let quote = arcade.land_rect_quote(tuning, ui.drag_from, ui.drag_to);
            match &quote {
                Ok((_, price)) if *price <= arcade.cash => {
                    for tile in Tile::rectangle(ui.drag_from, ui.drag_to).take(MAX_MARKS) {
                        let mark = if arcade.plot.is_owned(tile) {
                            "ui/tile_ok"
                        } else {
                            "ui/tile_buy"
                        };
                        marks.push((mark, tile));
                    }
                }
                _ => {
                    marks.extend(
                        Tile::rectangle(ui.drag_from, ui.drag_to)
                            .take(MAX_MARKS)
                            .map(|tile| ("ui/tile_bad", tile)),
                    );
                }
            }
        }
        Tool::Land if ui.hovering => {
            let buyable = arcade.plot.contains(ui.hover)
                && !arcade.plot.is_owned(ui.hover)
                && ui
                    .hover
                    .neighbours()
                    .iter()
                    .any(|tile| arcade.plot.is_owned(*tile));
            marks.push((
                if buyable {
                    "ui/tile_buy"
                } else {
                    "ui/tile_bad"
                },
                ui.hover,
            ));
        }
        Tool::Floor { .. } | Tool::Erase | Tool::Door if ui.hovering => {
            marks.push(("ui/tile_select", ui.hover));
        }
        _ => {}
    }
    let wall = play::wall_preview(&arcade, ui, catalog);
    if let Some(plan) = &wall {
        let refused = !plan.refusal.is_empty();
        let tint = if refused || !plan.present {
            WALL_GHOST_BAD
        } else {
            WALL_GHOST_OK
        };
        let style = &arcade.plot.wall_style;
        for edge in if refused { &plan.asked } else { &plan.edges } {
            let part = match (edge.side, plan.door == Some(*edge)) {
                (Side::North, false) => "back_n",
                (Side::North, true) => "arch_n",
                (Side::West, false) => "back_w",
                (Side::West, true) => "arch_w",
            };
            let tile = edge.near();
            let z = iso::depth(tile.x as f32, tile.y as f32) + WALL_GHOST_BIAS;
            let name = format!("walls/{style}/{part}");
            if let Some((transform, mut sprite)) = tile_sprite(atlas, &name, tile, z) {
                sprite.alpha = AlphaMode::Blend;
                sprite.color = Color::hex(tint);
                sprites.push((transform, sprite, Cursor));
            }
        }
    }
    for (name, tile) in &marks {
        if let Some((transform, mut sprite)) = tile_sprite(atlas, name, *tile, MARK_Z) {
            sprite.alpha = AlphaMode::Blend;
            sprites.push((transform, sprite, Cursor));
        }
    }
    let carried = ui.ghost_dragging;
    let key = format!("{} {ghost:?} {carried} {marks:?} {wall:?}", arcade.revision);
    (key, sprites)
}
