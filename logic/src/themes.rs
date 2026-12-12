//! A theme is a permanent unlock. The look applies to the whole venue, while a
//! game's perk needs the right piece of decor directly beside its footprint.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::Catalog;
use crate::ledger::LedgerReason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perk {
    RetroPay,
    NeonJackpot,
    PlushTickets,
    SportsSpeed,
    RhythmHype,
    LuxuryTips,
}

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub level: u32,
    pub cost: u32,
    pub discovery: &'static str,
    /// Guests are drawn to games with this tag.
    pub interest: &'static str,
    /// A game and a decoration, identified by id or tag.
    pub game: &'static str,
    pub decor: &'static str,
    pub perk: Perk,
    pub description: &'static str,
    pub accent: &'static str,
}

pub const THEMES: [Theme; 6] = [
    Theme {
        id: "retro",
        name: "Retro Paradise",
        level: 2,
        cost: 4,
        discovery: "retro_row",
        interest: "retro",
        game: "retro",
        decor: "green",
        perk: Perk::RetroPay,
        description: "Retro games beside a palm or fern earn 15% more per play.",
        accent: "#ff934a",
    },
    Theme {
        id: "neon",
        name: "Neon Cyberpunk",
        level: 6,
        cost: 6,
        discovery: "neon_lounge",
        interest: "space",
        game: "space",
        decor: "neon_sign",
        perk: Perk::NeonJackpot,
        description: "Space Cabinets and VR Pods beside a Neon Sign gain 2% jackpot chance.",
        accent: "#38e8ff",
    },
    Theme {
        id: "plush",
        name: "Plush Kingdom",
        level: 9,
        cost: 7,
        discovery: "claw_corner",
        interest: "claw",
        game: "claw",
        decor: "plush",
        perk: Perk::PlushTickets,
        description: "Claw games beside a Plush Shelf or Statue give 50% more tickets.",
        accent: "#ff86b9",
    },
    Theme {
        id: "sports",
        name: "Sports Zone",
        level: 12,
        cost: 9,
        discovery: "winners_circle",
        interest: "skill",
        game: "skill",
        decor: "arcade_sign",
        perk: Perk::SportsSpeed,
        description: "Skill games beside an Arcade Sign run 15% shorter rounds.",
        accent: "#7eff82",
    },
    Theme {
        id: "rhythm",
        name: "Rhythm Club",
        level: 17,
        cost: 11,
        discovery: "rhythm_pit",
        interest: "rhythm",
        game: "dance_stage",
        decor: "lava_lamp",
        perk: Perk::RhythmHype,
        description: "Dance Stages beside a Lava Lamp build twice as much Hype.",
        accent: "#bd88ff",
    },
    Theme {
        id: "luxury",
        name: "Luxury Arcade",
        level: 23,
        cost: 14,
        discovery: "pinball_wizard",
        interest: "skill",
        game: "pinball",
        decor: "robot_statue",
        perk: Perk::LuxuryTips,
        description: "Keep a Pinball Table running beside a Robot Statue for double VIP tips.",
        accent: "#ffdc62",
    },
];

impl Arcade {
    pub fn theme(&self) -> Option<&'static Theme> {
        if self.equipped.is_empty() {
            return None;
        }
        THEMES
            .iter()
            .find(|theme| theme.id == self.equipped && self.owns_theme(theme))
    }

    pub fn owns_theme(&self, theme: &Theme) -> bool {
        self.cosmetics.iter().any(|id| id == theme.id)
    }

    /// Buy once. Later switches are free, even in a newly opened branch.
    pub(crate) fn set_theme(&mut self, id: &str) -> Result<(), Refusal> {
        if id == "default" {
            if self.equipped.is_empty() {
                return Err(Refusal::NothingToChange);
            }
            self.equipped.clear();
        } else {
            let theme = THEMES
                .iter()
                .find(|theme| theme.id == id)
                .ok_or(Refusal::UnknownStyle)?;
            if self.owns_theme(theme) {
                if self.equipped == id {
                    return Err(Refusal::NothingToChange);
                }
            } else {
                if self.level < theme.level {
                    return Err(Refusal::Locked { level: theme.level });
                }
                if !self.discovered_combos.contains(theme.discovery) {
                    return Err(Refusal::ThemeDiscovery);
                }
                self.debit_tokens(LedgerReason::Purchase, theme.cost)?;
                self.cosmetics.push(id.to_owned());
            }
            self.equipped = id.to_owned();
        }
        // The art and bonus cache change, but staff and guest paths stay
        // valid unless a construction command was already waiting for a replan.
        if self.paths_revision == self.revision {
            self.paths_revision += 1;
        }
        self.revision += 1;
        Ok(())
    }

    /// Rebuilt on a layout or theme change. Like the combo state, never serialized.
    pub(crate) fn themed_games(&self, catalog: &Catalog) -> Vec<u32> {
        let Some(theme) = self.theme() else {
            return Vec::new();
        };
        let decorations: Vec<_> = self
            .objects
            .iter()
            .filter_map(|placed| {
                let def = catalog.item(&placed.item)?;
                (def.category == "decor" && def.answers(theme.decor)).then_some(placed.at)
            })
            .collect();
        let mut games: Vec<_> = self
            .objects
            .iter()
            .filter_map(|placed| {
                let def = catalog.item(&placed.item)?;
                if def.category != "arcade" || !def.answers(theme.game) {
                    return None;
                }
                let footprint: Vec<_> = def.tiles(placed.at, placed.rotation).collect();
                decorations
                    .iter()
                    .any(|tile| self.plot.open_to(&footprint, *tile))
                    .then_some(placed.id)
            })
            .collect();
        games.sort_unstable();
        games
    }

    pub fn theme_perk(&self, id: u32) -> Option<Perk> {
        if self.combos.revision != self.revision || self.combos.themed.binary_search(&id).is_err() {
            return None;
        }
        self.theme().map(|theme| theme.perk)
    }

    /// Used both when a guest plays and by the machine inspector's forecast.
    pub fn theme_duration_mult(&self, id: u32) -> f32 {
        if self.theme_perk(id) == Some(Perk::SportsSpeed) {
            0.85
        } else {
            1.0
        }
    }

    pub fn working_theme_games(&self) -> usize {
        self.combos
            .themed
            .iter()
            .filter(|id| {
                self.theme_perk(**id).is_some()
                    && self
                        .objects
                        .get(**id)
                        .is_some_and(|game| game.condition > 0.0)
            })
            .count()
    }
}
