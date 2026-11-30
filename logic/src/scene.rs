//! Draws the simulation: one sprite entity for each thing the player sees.
use crate::atlas::{self, Atlas};
use crate::catalog::{self, Catalog, ItemDef};
use crate::grid::{Rotation, Side, Tile};
use crate::iso;
use crate::play;
use crate::plot::Plot;
use crate::ui::Tool;
use crate::{Arcade, Lens, Player};
use exact_game::asset::AlphaMode;
use exact_game::*;

pub const CAMERA_Z: f32 = 1000.0;
/// The camera's view height in art pixels before the host reports its canvas size.
pub const DEFAULT_VIEW_HEIGHT: f32 = 844.0;

const GROUND_Z: f32 = -10.0;
const MARK_Z: f32 = -9.0;
const BACK_WALL_BIAS: f32 = 0.1;
const OBJECT_BIAS: f32 = 0.5;
const GHOST_BIAS: f32 = 0.55;
const WALKER_BIAS: f32 = 0.6;
const CURB_BIAS: f32 = 0.9;
/// Ticks that one animation frame of a person or a machine shows.
const WALK_FRAME_TICKS: u64 = 9;
const ACTIVE_FRAME_TICKS: u64 = 15;
/// A floor drag marks at most this many tiles.
const MAX_MARKS: usize = 400;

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

/// The sprite of one customer.
#[derive(Default, Component)]
pub struct Walker {
    pub id: u32,
}

/// What the sprites show now. The scene rebuilds a group of sprites only when its key changes.
#[derive(Default, Resource)]
pub struct Shown {
    pub revision: u32,
    pub cursor: String,
}

/// Makes the sprites and the camera match the simulation.
pub fn sync(w: &mut World) {
    if w.try_resource::<Shown>().is_none() {
        w.insert_resource(Shown::default());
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
    animate_objects(w);
    sync_walkers(w);
    aim_camera(w);
}

/// Shows the active frames on the items that a customer is using.
fn animate_objects(w: &mut World) {
    let tick = w.tick();
    let frames: Vec<(u32, [u16; 4])> = {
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
                let active = if arcade.crowd.in_use(placed.id) {
                    atlas.frames(&def.sprite, "active", rotation)
                } else {
                    Vec::new()
                };
                let frame = if active.is_empty() {
                    atlas.find(&format!("{}/idle.{rotation}.0", def.sprite))?
                } else {
                    active[(tick / ACTIVE_FRAME_TICKS) as usize % active.len()]
                };
                Some((placed.id, frame.frame()))
            })
            .collect()
    };
    for (entity, (layout, sprite)) in w.query::<(&Layout, &mut Sprite)>().iter() {
        let _ = entity;
        let Some((_, frame)) = frames.iter().find(|(id, _)| *id == layout.object) else {
            continue;
        };
        if sprite.frame != *frame {
            sprite.frame = *frame;
        }
    }
}

/// Makes one sprite for each customer and moves it to where the customer stands.
fn sync_walkers(w: &mut World) {
    let tick = w.tick();
    let wanted: Vec<(u32, Vec3, [u16; 4], bool)> = {
        let arcade = w.resource::<Arcade>();
        let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
            return;
        };
        arcade
            .crowd
            .customers
            .iter()
            .filter_map(|customer| {
                let turns = customer.facing.quarter_turns();
                let back = u8::from(turns == 1 || turns == 2);
                let mirrored = turns == 3 || turns == 2;
                let pose = if customer.is_walking() {
                    format!(
                        "walk.{back}.{}",
                        (tick / WALK_FRAME_TICKS + u64::from(customer.id)) % 2
                    )
                } else {
                    format!("idle.{back}.0")
                };
                let name = format!("people/customer_{:02}/{pose}", customer.look);
                let frame = atlas.find(&name)?;
                let at = iso::to_world(customer.x, customer.y);
                let z = iso::depth(customer.x - 0.5, customer.y - 0.5) + WALKER_BIAS;
                Some((customer.id, at.extend(z), frame.frame(), mirrored))
            })
            .collect()
    };
    let mut shown: Vec<(u32, Entity)> = w
        .query::<&Walker>()
        .iter()
        .map(|(entity, walker)| (walker.id, entity))
        .collect();
    for (id, position, frame, mirrored) in wanted {
        if let Some(at) = shown.iter().position(|(shown_id, _)| *shown_id == id) {
            let (_, entity) = shown.swap_remove(at);
            w.require_mut::<Transform>(entity).position = position;
            let mut sprite = w.require_mut::<Sprite>(entity);
            sprite.frame = frame;
            sprite.flip[0] = mirrored;
        } else {
            w.spawn_named(
                format!("customer-{id}"),
                (
                    Transform::at(position.x, position.y, position.z),
                    Sprite {
                        anchor: Vec2::new(0.5, 0.0),
                        frame,
                        flip: [mirrored, false],
                        alpha: AlphaMode::Mask,
                        ..Sprite::new(atlas::TEXTURE, [f32::from(frame[2]), f32::from(frame[3])])
                    },
                    Walker { id },
                ),
            );
        }
    }
    for (_, entity) in shown {
        w.despawn(entity);
    }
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
        Sprite {
            anchor: Vec2::new(0.5, 0.0),
            frame: frame.frame(),
            alpha: AlphaMode::Mask,
            ..Sprite::new(atlas::TEXTURE, [f32::from(frame.w), f32::from(frame.h)])
        },
    ))
}

fn ground_name(plot: &Plot, tile: Tile) -> String {
    match plot.floor(tile) {
        Some(style) => format!("floors/{style}"),
        None if plot.is_owned(tile) => "ground/lot".to_owned(),
        None => "ground/grass".to_owned(),
    }
}

fn layout_sprites(w: &World) -> Vec<(Transform, Sprite, Layout)> {
    let arcade = w.resource::<Arcade>();
    let plot = &arcade.plot;
    let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
        return Vec::new();
    };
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
        push(&ground_name(plot, tile), tile, GROUND_Z, LayoutKind::Ground);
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
        push(&format!("walls/{style}/{part}"), tile, z, LayoutKind::Wall);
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
            frame: frame.frame(),
            alpha: AlphaMode::Mask,
            ..Sprite::new(atlas::TEXTURE, [f32::from(frame.w), f32::from(frame.h)])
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
    let (Ok(atlas), Ok(catalog)) = (
        w.table::<Atlas>(atlas::TABLE),
        w.table::<Catalog>(catalog::TABLE),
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
            let quote = arcade.floor_quote(catalog, ui.drag_from, ui.drag_to, style);
            let mark = match &quote {
                Ok((_, price)) if *price <= arcade.cash => "ui/tile_ok",
                _ => "ui/tile_bad",
            };
            marks.extend(
                Tile::rectangle(ui.drag_from, ui.drag_to)
                    .take(MAX_MARKS)
                    .map(|tile| (mark, tile)),
            );
        }
        Tool::Erase if ui.dragging => marks.extend(
            Tile::rectangle(ui.drag_from, ui.drag_to)
                .take(MAX_MARKS)
                .map(|tile| ("ui/tile_bad", tile)),
        ),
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
