use exact_game::Data;

pub const TEXTURE: &str = "atlas.tex";
pub const TEXTURE2: &str = "atlas2.tex";
pub const GLOW_TEXTURE: &str = "glow.tex";
pub const TABLE: &str = "atlas.json";

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct AtlasSprite {
    pub name: String,
    pub page: u8,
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

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pages: Vec<String>,
    pub sprites: Vec<AtlasSprite>,
}

impl Atlas {
    pub fn texture(&self, page: u8) -> &str {
        self.pages
            .get(usize::from(page))
            .map(String::as_str)
            .unwrap_or(TEXTURE)
    }

    pub fn find(&self, name: &str) -> Option<&AtlasSprite> {
        self.sprites
            .binary_search_by(|sprite| sprite.name.as_str().cmp(name))
            .ok()
            .map(|at| &self.sprites[at])
    }

    pub fn frames(&self, sprite: &str, animation: &str, rotation: u8) -> Vec<&AtlasSprite> {
        (0..)
            .map_while(|frame| self.find(&format!("{sprite}/{animation}.{rotation}.{frame}")))
            .collect()
    }
}
