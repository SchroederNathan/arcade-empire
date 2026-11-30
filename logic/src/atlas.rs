//! The sprite atlas table that `tools/sprites/pack.mjs` writes to `atlas.json`.
use exact_game::Data;

pub const TEXTURE: &str = "atlas.tex";
pub const TABLE: &str = "atlas.json";

/// One sprite's rectangle in the atlas, in texels from the upper-left corner.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct AtlasSprite {
    pub name: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl AtlasSprite {
    pub fn frame(&self) -> [u16; 4] {
        [self.x, self.y, self.w, self.h]
    }
}

/// Every sprite of the atlas, in name order.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub sprites: Vec<AtlasSprite>,
}

impl Atlas {
    pub fn find(&self, name: &str) -> Option<&AtlasSprite> {
        self.sprites
            .binary_search_by(|sprite| sprite.name.as_str().cmp(name))
            .ok()
            .map(|at| &self.sprites[at])
    }

    /// The frames of an animation: `<sprite>/<animation>.<rotation>.<frame>` for frame 0, 1, …
    /// until a name is missing.
    pub fn frames(&self, sprite: &str, animation: &str, rotation: u8) -> Vec<&AtlasSprite> {
        (0..)
            .map_while(|frame| self.find(&format!("{sprite}/{animation}.{rotation}.{frame}")))
            .collect()
    }
}
