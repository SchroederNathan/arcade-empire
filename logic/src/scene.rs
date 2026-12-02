//! Draws the simulation: one sprite entity for each thing the player sees.
use crate::atlas::{self, Atlas, AtlasSprite};
use crate::catalog::{self, Catalog, ItemDef};
use crate::crowd::{Activity, Emote};
use crate::grid::{Rotation, Side, Tile};
use crate::iso;
use crate::manage::QUICK_FIX_BELOW;
use crate::objects::MAX_LEVEL;
use crate::play;
use crate::plot::Plot;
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
const DECAL_Z: f32 = GROUND_Z + 0.3;
const SHADOW_Z: f32 = GROUND_Z + 0.4;
const GLOW_Z: f32 = GROUND_Z + 0.5;
const COMBO_Z: f32 = GROUND_Z + 0.6;
const MARK_Z: f32 = -9.0;
/// A prop outside the plot stands no farther back than this, so that the ground stays behind
/// it.
const NEAREST_PROP_DEPTH: i32 = -8;
const BACK_WALL_BIAS: f32 = 0.1;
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

/// What a sprite of the plot shows. The scene replaces these sprites after a layout change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum LayoutKind {
    #[default]
    Ground,
    Wall,
    Object,
}

/// A sprite that shows the pointer's tool: a preview, a selection or a drag rectangle.
#[derive(Default, Component)]
pub struct Cursor;

#[derive(Default, Component)]
pub struct Layout {
    pub kind: LayoutKind,
    pub tile: Tile,
    /// The placed item's id, or 0 for the ground and the walls.
    pub object: u32,
}

/// A sprite of the streets and the gardens around the plot. A layout change leaves it alone.
#[derive(Default, Component)]
pub struct Exterior;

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
keyed_by_key!(ContactShadow, LevelPip, ComboMark);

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
    let mut made: Vec<u64> = Vec::new();
    for want in wanted {
        let found = shown.binary_search_by_key(&want.key, |(key, _)| *key).ok();
        if found.is_some_and(|at| kept[at]) || made.contains(&want.key) {
            continue;
        }
        let Some(at) = found else {
            made.push(want.key);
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
    arcade
        .objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            let turned = def.footprint().rotated(placed.rotation);
            let name = format!("{}/idle.{}.0", def.sprite, def.drawn_rotation(placed.rotation));
            let south = iso::to_world(
                (placed.at.x + turned.width) as f32,
                (placed.at.y + turned.depth) as f32,
            );
            let centre = iso::to_world(
                placed.at.x as f32 + turned.width as f32 * 0.5,
                placed.at.y as f32 + turned.depth as f32 * 0.5,
            );
            let height = atlas.find(&name).map_or(48.0, |frame| f32::from(frame.h));
            Some(Stand {
                id: placed.id,
                tiles: def.tiles(placed.at, placed.rotation).collect(),
                centre,
                span: (turned.width + turned.depth) as f32,
                front: iso::depth(
                    (placed.at.x + turned.width - 1) as f32,
                    (placed.at.y + turned.depth - 1) as f32,
                ),
                height: height - (centre.y - south.y),
                glow: glow_rgb(&def.glow),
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
            w.resource_mut::<Shown>().exterior = true;
        }
    }
    let revision = w.resource::<Arcade>().revision;
    if w.resource::<Shown>().revision != revision {
        let stale: Vec<Entity> = w.query::<&Layout>().iter().map(|(e, _)| e).collect();
        for entity in stale {
            w.despawn(entity);
        }
        for sprite in layout_sprites(w) {
            w.spawn(sprite);
        }
        for (name, sprite) in object_sprites(w) {
            w.spawn_named(name, sprite);
        }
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
    if !drops.is_empty() {
        let mut animated = Vec::new();
        p.for_each::<Layout>(|entity, layout| {
            if layout.object != 0 {
                if let Some(drop) = drops.iter().find(|d| d.object == layout.object) {
                    let age = tick.saturating_sub(drop.born_tick);
                    if age < DROP_TICKS {
                        animated.push((entity, age));
                    }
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
        bobs.push((entity, hop * 7.0, 1.0 + 0.18 * hop));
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
        let Some(frame) = atlas.find("fx/wrench") else {
            return;
        };
        stands
            .iter()
            .filter(|stand| stand.condition <= 0.0)
            .map(|stand| Want {
                key: u64::from(stand.id),
                name: None,
                position: Vec3::new(stand.centre.x, stand.centre.y + 44.0, stand.front + FX_BIAS),
                sprite: atlas_sprite(atlas, frame, AlphaMode::Mask),
            })
            .collect()
    };
    reconcile::<AlertBadge>(w, wanted);
}

/// The light pools under the items that glow. A pool is brighter while a customer plays and
/// during a Fever.
fn sync_floor_lights(w: &mut World, stands: &[Stand]) {
    let fever = w.resource::<Arcade>().hype.in_fever();
    let wanted: Vec<Want> = stands
        .iter()
        .filter(|stand| stand.condition > 0.0)
        .filter_map(|stand| {
            let [r, g, b] = stand.glow?;
            let color = if stand.in_use || fever {
                [
                    r * GLOW_BOOST_LIT,
                    g * GLOW_BOOST_LIT,
                    b * GLOW_BOOST_LIT,
                    GLOW_ALPHA_LIT,
                ]
            } else {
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
            shadow(SHADOW_OF_CUSTOMER | u64::from(customer.id), at, person)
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
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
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
                let position = match stand_of(pop.object) {
                    Some(stand) => Vec3::new(
                        stand.centre.x,
                        stand.centre.y + stand.height + 14.0,
                        stand.front + FX_BIAS + 0.1,
                    ),
                    None => {
                        let (x, y) = (pop.tile.x as f32, pop.tile.y as f32);
                        let at = iso::to_world(x + 0.5, y + 0.5);
                        Vec3::new(at.x, at.y + 40.0, iso::depth(x, y) + FX_BIAS + 0.1)
                    }
                };
                Some(Want {
                    key: u64::from(pop.id),
                    name: Some(format!("jackpot-{}", pop.id)),
                    position,
                    sprite: Sprite {
                        color: Color(JACKPOT_GOLD),
                        size: Vec2::splat(22.0),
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
                let tint = if broken {
                    BROKEN_TINT
                } else if failing && (tick / 4 + id * 7) % 16 < 2 {
                    FLICKER_TINT
                } else {
                    WHITE
                };
                Some((placed.id, frame.frame(), tint))
            })
            .collect()
    };
    for (_, (layout, sprite)) in w.query::<(&Layout, &mut Sprite)>().iter() {
        if layout.object == 0 {
            continue;
        }
        let Some((_, frame, tint)) = frames.iter().find(|(id, _, _)| *id == layout.object) else {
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
            walkers.push(Want {
                key: u64::from(customer.id),
                name: Some(format!("customer-{}", customer.id)),
                position: at.extend(depth + WALKER_BIAS),
                sprite: Sprite {
                    flip: [mirrored, false],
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
                    sprite: atlas_sprite(atlas, bubble, AlphaMode::Blend),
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

/// What stands on a tile outside the plot, with its footprint. The gardens behind the plot
/// have trees, hedges and planters. The streets in front have lamps, benches, planters and
/// parked cars, and a hedge closes the far side.
pub fn exterior_prop(x: i32, y: i32) -> Option<(&'static str, i32, i32)> {
    let lamp_spot = |along: i32| (2..EDGE).contains(&along) && along % 4 == 2;
    let (kerb, lane) = (EDGE + 1, EDGE + 2);
    let last = EDGE - 1;
    let open = |along: i32| (EDGE..=EDGE + 4).contains(&along);
    if (y == EDGE && lamp_spot(x)) || (x == EDGE && lamp_spot(y)) {
        return Some(("world/lamp", 1, 1));
    }
    if y == lane && matches!(x, 3 | 17) {
        return Some(("world/car_red_x", 2, 1));
    }
    if (x, y) == (9, lane) {
        return Some(("world/car_blue_x", 2, 1));
    }
    if x == lane && matches!(y, 5 | 16) {
        return Some(("world/car_gold_y", 1, 2));
    }
    if (y == kerb && matches!(x, 4 | 20)) || (x == kerb && matches!(y, 4 | 20)) {
        return Some(("world/bench_out", 1, 1));
    }
    if (y == kerb && (x == 0 || x == last)) || (x == kerb && (y == 0 || y == last)) {
        return Some(("world/planter", 1, 1));
    }
    if (y == EXTERIOR_MAX && !open(x)) || (x == EXTERIOR_MAX && !open(y)) {
        return Some(("world/hedge", 1, 1));
    }
    let garden = (x < 0 || y < 0) && x < EDGE && y < EDGE;
    let clear = x != -1 && y != -1 && x + y >= NEAREST_PROP_DEPTH;
    if !garden || !clear || tile_hash(x, y, 7) % 5 != 0 {
        return None;
    }
    Some(match tile_hash(x, y, 11) % 4 {
        0 => ("world/tree_a", 1, 1),
        1 => ("world/tree_b", 1, 1),
        2 => ("world/hedge", 1, 1),
        _ => ("world/planter", 1, 1),
    })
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
            let ground = match exterior_ground(x, y) {
                "ground/grass" => grass_name(atlas, tile),
                other => other.to_owned(),
            };
            if let Some((transform, sprite)) = tile_sprite(atlas, &ground, tile, GROUND_Z) {
                sprites.push((transform, sprite, Exterior));
            }
            let Some((name, width, depth)) = exterior_prop(x, y) else {
                continue;
            };
            let Some((transform, sprite)) = prop_sprite(atlas, name, tile, width, depth) else {
                continue;
            };
            if name == "world/lamp" {
                for (light_at, light) in lamp_lights(tile, &transform, &sprite) {
                    sprites.push((light_at, light, Exterior));
                }
            }
            sprites.push((transform, sprite, Exterior));
        }
    }
    sprites
}

/// The tiles of the paths from the entrances to the streets, and the tile outside each
/// entrance. A path runs south or east from a door that faces a street.
fn walkways(arcade: &Arcade) -> (Vec<Tile>, Vec<Tile>) {
    let plot = &arcade.plot;
    let mut path = Vec::new();
    let mut mats = Vec::new();
    for door in plot.entrances() {
        let (street, inner) = street_for(arcade, door);
        let outside = if door.near() == inner {
            door.far()
        } else {
            door.near()
        };
        if !plot.contains(outside) {
            continue;
        }
        mats.push(outside);
        let faces_street = match door.side {
            Side::North => street.y > inner.y,
            Side::West => street.x > inner.x,
        };
        if faces_street {
            path.extend(Tile::rectangle(outside, street));
        }
    }
    path.retain(|tile| !plot.has_floor(*tile));
    path.sort_unstable();
    path.dedup();
    mats.sort_unstable();
    mats.dedup();
    (path, mats)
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

fn lamp_lights(tile: Tile, transform: &Transform, sprite: &Sprite) -> [(Transform, Sprite); 2] {
    let foot = iso::to_world(tile.x as f32 + 0.5, tile.y as f32 + 0.5);
    let lantern = transform.position + Vec3::new(0.0, sprite.size.y - 22.0, 0.01);
    [
        (
            Transform::at(foot.x, foot.y, GLOW_Z),
            pool_sprite(Vec2::new(150.0, 75.0), LAMP_POOL),
        ),
        (
            Transform::at(lantern.x, lantern.y, lantern.z),
            pool_sprite(Vec2::splat(34.0), LAMP_HALO),
        ),
    ]
}

/// What stands on a tile of the plot that the player does not own. The lamps, planters, hedges
/// and benches near the first lot are placed by their step from its far corner.
fn yard_prop(tile: Tile) -> Option<&'static str> {
    let corner = Arcade::START_LAND.0;
    let near_front = EDGE - 6;
    match (tile.x - corner.x + 7, tile.y - corner.y + 7) {
        (11, 17) | (13, 17) | (11, 21) | (13, 21) => Some("world/lamp"),
        (6, 8) | (8, 6) | (14, 6) | (6, 14) => Some("world/planter"),
        (17, 10) | (17, 14) | (9, 17) | (15, 17) => Some("world/hedge"),
        (10, 19) | (14, 19) => Some("world/bench_out"),
        _ => None,
    }
    .or(match (tile.x, tile.y) {
        (x, y) if (x <= 5 || y <= 5) && tile_hash(x, y, 17) % 9 == 0 => Some(
            match tile_hash(x, y, 23) % 4 {
                0 => "world/tree_a",
                1 => "world/tree_b",
                2 => "world/hedge",
                _ => "world/planter",
            },
        ),
        (x, y) if (x >= near_front || y >= near_front) && tile_hash(x, y, 29) % 14 == 0 => {
            Some(match tile_hash(x, y, 31) % 3 {
                0 => "world/hedge",
                1 => "world/planter",
                _ => "world/bench_out",
            })
        }
        _ => None,
    })
}

fn layout_sprites(w: &World) -> Vec<(Transform, Sprite, Layout)> {
    let arcade = w.resource::<Arcade>();
    let plot = &arcade.plot;
    let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
        return Vec::new();
    };
    let (path, mats) = walkways(&arcade);
    let mut sprites = Vec::new();
    let mut push = |name: &str, tile: Tile, z: f32, kind: LayoutKind| {
        if let Some((transform, sprite)) = tile_sprite(atlas, name, tile, z) {
            sprites.push((
                transform,
                sprite,
                Layout {
                    kind,
                    tile,
                    object: 0,
                },
            ));
        }
    };
    for tile in plot.tiles() {
        let name = ground_name(atlas, plot, &path, tile);
        push(&name, tile, GROUND_Z, LayoutKind::Ground);
    }
    for tile in mats {
        push("world/mat", tile, DECAL_Z, LayoutKind::Ground);
    }
    for (edge, _, door) in plot.walls() {
        let style = &plot.wall_style;
        let (tile, part, bias) = match (plot.has_floor(edge.near()), edge.side, door) {
            (true, Side::North, false) => (edge.near(), "back_n", BACK_WALL_BIAS),
            (true, Side::North, true) => (edge.near(), "door_n", BACK_WALL_BIAS),
            (true, Side::West, false) => (edge.near(), "back_w", BACK_WALL_BIAS),
            (true, Side::West, true) => (edge.near(), "door_w", BACK_WALL_BIAS),
            (false, Side::North, false) => (edge.far(), "curb_s", CURB_BIAS),
            (false, Side::North, true) => (edge.far(), "gate_s", CURB_BIAS),
            (false, Side::West, false) => (edge.far(), "curb_e", CURB_BIAS),
            (false, Side::West, true) => (edge.far(), "gate_e", CURB_BIAS),
        };
        let z = iso::depth(tile.x as f32, tile.y as f32) + bias;
        let name = match part {
            "back_n" | "back_w" => back_wall_name(atlas, style, part, tile),
            _ => format!("walls/{style}/{part}"),
        };
        push(&name, tile, z, LayoutKind::Wall);
    }
    for tile in plot.tiles() {
        if plot.is_owned(tile) || path.binary_search(&tile).is_ok() {
            continue;
        }
        let Some(prop) = yard_prop(tile) else {
            continue;
        };
        let Some((transform, sprite)) = prop_sprite(atlas, prop, tile, 1, 1) else {
            continue;
        };
        if prop == "world/lamp" {
            for (light_at, light) in lamp_lights(tile, &transform, &sprite) {
                sprites.push((
                    light_at,
                    light,
                    Layout {
                        kind: LayoutKind::Ground,
                        tile,
                        object: 0,
                    },
                ));
            }
        }
        sprites.push((
            transform,
            sprite,
            Layout {
                kind: LayoutKind::Ground,
                tile,
                object: 0,
            },
        ));
    }
    sprites
}

/// The sprite of an item whose rotated footprint has its north corner at `at`.
fn item_sprite(
    atlas: &Atlas,
    def: &ItemDef,
    at: Tile,
    rotation: Rotation,
    bias: f32,
) -> Option<(Transform, Sprite)> {
    let name = format!("{}/idle.{}.0", def.sprite, def.drawn_rotation(rotation));
    let frame = atlas.find(&name)?;
    let turned = def.footprint().rotated(rotation);
    let south = iso::to_world((at.x + turned.width) as f32, (at.y + turned.depth) as f32);
    let front = iso::depth(
        (at.x + turned.width - 1) as f32,
        (at.y + turned.depth - 1) as f32,
    );
    Some((
        Transform::at(south.x, south.y, front + bias),
        Sprite {
            anchor: Vec2::new(
                turned.width as f32 / (turned.width + turned.depth) as f32,
                0.0,
            ),
            ..atlas_sprite(atlas, frame, AlphaMode::Blend)
        },
    ))
}

fn object_sprites(w: &World) -> Vec<(String, (Transform, Sprite, Layout))> {
    let arcade = w.resource::<Arcade>();
    let (Ok(atlas), Ok(catalog)) = (
        w.table::<Atlas>(atlas::TABLE),
        w.table::<Catalog>(catalog::TABLE),
    ) else {
        return Vec::new();
    };
    arcade
        .objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            let (transform, sprite) =
                item_sprite(atlas, def, placed.at, placed.rotation, OBJECT_BIAS)?;
            let layout = Layout {
                kind: LayoutKind::Object,
                tile: placed.at,
                object: placed.id,
            };
            Some((format!("object-{}", placed.id), (transform, sprite, layout)))
        })
        .collect()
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
            marks.extend(def.tiles(ghost.at, ghost.rotation).map(|tile| (mark, tile)));
            let spots = def.interaction_tiles(ghost.at, ghost.rotation);
            marks.extend(spots.into_iter().map(|tile| ("ui/tile_use", tile)));
            if let Some((transform, mut sprite)) =
                item_sprite(atlas, def, ghost.at, ghost.rotation, GHOST_BIAS)
            {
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
                marks.extend(
                    def.tiles(placed.at, placed.rotation)
                        .map(|tile| ("ui/tile_select", tile)),
                );
                let spots = def.interaction_tiles(placed.at, placed.rotation);
                marks.extend(spots.into_iter().map(|tile| ("ui/tile_use", tile)));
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
        Tool::Floor { .. } | Tool::Erase | Tool::Wall | Tool::Door if ui.hovering => {
            marks.push(("ui/tile_select", ui.hover));
        }
        _ => {}
    }
    for (name, tile) in &marks {
        if let Some((transform, mut sprite)) = tile_sprite(atlas, name, *tile, MARK_Z) {
            sprite.alpha = AlphaMode::Blend;
            sprites.push((transform, sprite, Cursor));
        }
    }
    let key = format!("{} {ghost:?} {marks:?}", arcade.revision);
    (key, sprites)
}
