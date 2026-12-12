//! Ready-made test arcades, from the empty starter room to the Old Town festival.
//! Every preset builds strictly through `Arcade::apply` and `Arcade::manage` so every room,
//! doorway, combo, machine, and save obeys the exact gameplay rules.
use crate::arcade::Arcade;
use crate::build::Command;
use crate::catalog::Catalog;
use crate::combos::Combos;
use crate::goals;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::manage::Order;
use crate::objects::MAX_LEVEL;
use crate::perks::Perks;
use crate::sim::{Clock, Dice};
use crate::tuning::Tuning;

/// One built-in test world the player can load to explore or test gameplay at scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Starter,
    Small,
    Medium,
    Large,
    Festival,
}

impl Preset {
    pub const ALL: [Self; 5] = [Self::Starter, Self::Small, Self::Medium, Self::Large, Self::Festival];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "starter" | "fresh" => Some(Self::Starter),
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            "festival" => Some(Self::Festival),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Starter => "starter",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Festival => "festival",
        }
    }

    pub const fn toast(self) -> &'static str {
        match self {
            Self::Starter => "Started a fresh arcade.",
            Self::Small => "Loaded Small test arcade (10x10).",
            Self::Medium => "Loaded Medium test arcade (18x16).",
            Self::Large => "Loaded Large test arcade (32x30).",
            Self::Festival => "Old Town finale. Pick a route in Tour.",
        }
    }

    /// The camera zoom that frames this preset cleanly on a viewport of `width x height` points.
    pub fn framing_zoom(self, width: f32, height: f32) -> f32 {
        let base = if width >= 720.0 && height >= 500.0 {
            1.15
        } else {
            0.95
        };
        match self {
            Self::Starter => base,
            Self::Small => (base * 0.82).clamp(0.45, 1.15),
            Self::Medium => (base * 0.56).clamp(0.35, 0.85),
            Self::Large | Self::Festival => (base * 0.34).clamp(0.26, 0.52),
        }
    }
}

/// Deterministic dice for warming up a preset so guests and staff are active on frame 1.
struct WarmupDice(u64);

impl Dice for WarmupDice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((self.0 >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// Result of constructing a preset, including how many construction commands were refused (0 for
/// every valid preset).
pub struct BuiltPreset {
    pub arcade: Arcade,
    pub refused: Vec<String>,
}

struct Builder<'a> {
    arcade: Arcade,
    catalog: &'a Catalog,
    tuning: &'a Tuning,
    perks: &'a Perks,
    refused: Vec<String>,
}

impl<'a> Builder<'a> {
    fn new(
        catalog: &'a Catalog,
        tuning: &'a Tuning,
        perks: &'a Perks,
        level: u32,
    ) -> Self {
        let mut arcade = Arcade::starter(tuning);
        arcade.level = level;
        arcade.cash = 500_000_000;
        Self {
            arcade,
            catalog,
            tuning,
            perks,
            refused: Vec::new(),
        }
    }

    fn apply(&mut self, label: &str, command: Command) {
        if let Err(err) = self.arcade.apply(self.catalog, self.tuning, command) {
            self.refused.push(format!("{label}: {err:?}"));
        }
    }

    fn land(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.apply(
            "land",
            Command::BuyLandRect {
                from: Tile::new(x0, y0),
                to: Tile::new(x1, y1),
            },
        );
    }

    fn floor(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, style: &str) {
        self.apply(
            &format!("floor({style} {x0},{y0}..={x1},{y1})"),
            Command::ExpandFloor {
                from: Tile::new(x0, y0),
                to: Tile::new(x1, y1),
                style: style.to_owned(),
            },
        );
    }

    fn wall_style(&mut self, style: &str) {
        if self.arcade.plot.wall_style != style {
            self.apply(
                &format!("wall_style({style})"),
                Command::SetWallStyle {
                    style: style.to_owned(),
                },
            );
        }
    }

    fn entrances(&mut self, wanted: &[(i32, i32, Side)]) {
        let targets: Vec<Edge> = wanted
            .iter()
            .map(|(x, y, side)| Edge::new(*x, *y, *side))
            .collect();
        for edge in &targets {
            if !self.arcade.plot.has_door(*edge) {
                self.apply(
                    &format!("open_door({},{},{:?})", edge.x, edge.y, edge.side),
                    Command::SetDoor {
                        edge: *edge,
                        open: true,
                    },
                );
            }
        }
        let existing: Vec<Edge> = self.arcade.plot.entrances().collect();
        for edge in existing {
            if !targets.contains(&edge) {
                self.apply(
                    &format!("close_door({},{},{:?})", edge.x, edge.y, edge.side),
                    Command::SetDoor {
                        edge,
                        open: false,
                    },
                );
            }
        }
    }

    fn wall_row(&mut self, y: i32, x0: i32, x1: i32, doors: &[i32]) {
        let edges: Vec<Edge> = (x0..=x1).map(|x| Edge::new(x, y, Side::North)).collect();
        self.apply(
            &format!("wall_row(y={y} {x0}..={x1})"),
            Command::SetInteriorWalls {
                edges,
                present: true,
                auto_door: false,
            },
        );
        for &x in doors {
            self.apply(
                &format!("arch_n({x},{y})"),
                Command::SetDoor {
                    edge: Edge::new(x, y, Side::North),
                    open: true,
                },
            );
        }
    }

    fn wall_col(&mut self, x: i32, y0: i32, y1: i32, doors: &[i32]) {
        let edges: Vec<Edge> = (y0..=y1).map(|y| Edge::new(x, y, Side::West)).collect();
        self.apply(
            &format!("wall_col(x={x} {y0}..={y1})"),
            Command::SetInteriorWalls {
                edges,
                present: true,
                auto_door: false,
            },
        );
        for &y in doors {
            self.apply(
                &format!("arch_w({x},{y})"),
                Command::SetDoor {
                    edge: Edge::new(x, y, Side::West),
                    open: true,
                },
            );
        }
    }

    fn place(&mut self, item: &str, x: i32, y: i32, rot: u8, level: u8) {
        let before = self.arcade.objects.last_id();
        self.apply(
            &format!("place({item} @{x},{y} r{rot})"),
            Command::Place {
                item: item.to_owned(),
                at: Tile::new(x, y),
                rotation: Rotation::new(rot),
            },
        );
        let id = self.arcade.objects.last_id();
        if id != before && level > 1 {
            let target = level.min(MAX_LEVEL);
            for _ in 1..target {
                if let Err(err) = self.arcade.manage(
                    self.catalog,
                    self.tuning,
                    self.perks,
                    Order::UpgradeMachine { id },
                ) {
                    self.refused
                        .push(format!("upgrade({item} @{x},{y} -> {target}): {err:?}"));
                    break;
                }
            }
        }
    }

    fn decor(&mut self, item: &str, x: i32, y: i32, rot: u8) {
        self.place(item, x, y, rot, 1);
    }

    fn hire(&mut self, perk: &str, times: u32) {
        for _ in 0..times {
            if let Err(err) = self.arcade.manage(
                self.catalog,
                self.tuning,
                self.perks,
                Order::Hire {
                    perk: perk.to_owned(),
                },
            ) {
                self.refused.push(format!("hire({perk}): {err:?}"));
                break;
            }
        }
    }

    fn finish(
        mut self,
        combos: &Combos,
        cash: i64,
        lifetime_earned: i64,
        golden_tokens: u32,
        served: u32,
        hype: f32,
        chapter_rank: u32,
        warmup_seconds: u32,
        seed: u64,
    ) -> BuiltPreset {
        self.arcade.undo.clear();
        self.arcade
            .refresh_layout(self.catalog, self.tuning, combos);
        let mut dice = WarmupDice(seed);
        let hz = 60u32;
        let ticks = u64::from(warmup_seconds) * u64::from(hz);
        for tick in 1..=ticks {
            let _ = self.arcade.step(
                self.catalog,
                self.tuning,
                self.perks,
                combos,
                Clock { tick, hz },
                &mut dice,
            );
        }
        self.arcade.cash = cash;
        self.arcade.golden_tokens = golden_tokens;
        self.arcade.hype.charge = hype.clamp(0.0, 99.0);
        self.arcade.hype.fever_ticks = 0;
        self.arcade.hype.fever_earned = 0;
        self.arcade.crowd.served = self.arcade.crowd.served.max(served);
        self.arcade.crowd.satisfaction = self.arcade.crowd.satisfaction.max(78.0);
        self.arcade.ledger.lifetime_earned =
            self.arcade.ledger.lifetime_earned.max(lifetime_earned);
        self.arcade.ledger.base_income_per_minute = self
            .arcade
            .estimated_income_per_minute(self.catalog, self.perks)
            .max(0);
        self.arcade.ledger.last_operating_expense =
            self.arcade.upkeep_per_minute(self.catalog)
                + crate::perks::wages(self.perks, &self.arcade.perks);
        // The estimate is already net. The HUD subtracts expenses from gross.
        self.arcade.ledger.last_operating_income =
            self.arcade.ledger.base_income_per_minute + self.arcade.ledger.last_operating_expense;
        self.arcade.xp = 0.0;
        for lane in 0..goals::LANES {
            if let Some(state) = self.arcade.board.lanes.get_mut(lane) {
                state.rank = chapter_rank;
            }
        }
        goals::activate_all(&mut self.arcade, self.catalog, self.perks);
        self.arcade.undo.clear();
        self.arcade.dirty += 1;
        BuiltPreset {
            arcade: self.arcade,
            refused: self.refused,
        }
    }
}

/// Builds a preset world and reports any refused construction steps alongside it.
pub fn build_checked(
    preset: Preset,
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
) -> BuiltPreset {
    match preset {
        Preset::Starter => BuiltPreset {
            arcade: Arcade::starter(tuning),
            refused: Vec::new(),
        },
        Preset::Small => build_small(catalog, tuning, perks, combos),
        Preset::Medium => build_medium(catalog, tuning, perks, combos),
        Preset::Large | Preset::Festival => build_large(preset, catalog, tuning, perks, combos),
    }
}

/// Builds a ready-to-play preset world.
pub fn build(
    preset: Preset,
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
) -> Arcade {
    build_checked(preset, catalog, tuning, perks, combos).arcade
}

/// Small ("Corner Classic"): 10x10 two-room starter-plus arcade with 5 active combos and rich decor.
fn build_small(
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
) -> BuiltPreset {
    let mut b = Builder::new(catalog, tuning, perks, 4);
    b.land(17, 29, 30, 42);
    b.floor(19, 31, 28, 40, "checker_purple");
    b.floor(22, 38, 24, 40, "checker_mint");
    b.floor(25, 31, 28, 40, "wood_warm");
    b.entrances(&[(23, 41, Side::North)]);
    b.wall_col(25, 31, 40, &[34, 38]);

    // West hall: Retro Row + Neon Lounge + Zen Garden + Prize Counter
    b.decor("plant_palm", 19, 31, 0);
    b.place("cabinet_retro", 20, 31, 0, 3);
    b.place("cabinet_retro", 21, 31, 0, 2);
    b.place("cabinet_retro", 22, 31, 0, 2);
    b.decor("neon_sign", 23, 31, 0);
    b.place("cabinet_fighter", 24, 31, 0, 2);

    b.place("cabinet_puzzle", 19, 33, 3, 2);
    b.decor("plant_fern", 19, 34, 0);
    b.place("bench", 19, 35, 3, 1);
    b.decor("plant_palm", 19, 36, 0);
    b.decor("floor_lamp", 19, 38, 0);
    b.place("restroom", 19, 39, 3, 1);
    b.decor("plant_fern", 19, 40, 0);

    b.place("prize_counter", 21, 35, 0, 2);
    b.decor("neon_sign", 23, 35, 0);
    b.place("cabinet_fighter", 21, 38, 0, 2);
    b.decor("floor_lamp", 24, 39, 0);

    // East lounge: Claw Corner + Snack Stop
    b.place("claw_plush", 25, 31, 0, 2);
    b.place("claw_plush", 26, 31, 0, 2);
    b.decor("plush_shelf", 27, 31, 0);
    b.decor("floor_lamp", 28, 31, 0);

    b.place("vending_soda", 28, 33, 1, 2);
    b.place("vending_snack", 28, 34, 1, 2);
    b.place("bench", 28, 35, 1, 1);
    b.decor("plant_palm", 28, 36, 0);
    b.place("cabinet_puzzle", 28, 38, 1, 2);
    b.place("bench", 28, 39, 1, 1);
    b.decor("plant_fern", 28, 40, 0);
    b.decor("floor_lamp", 26, 40, 0);

    b.hire("host", 1);
    b.hire("cleaner", 1);
    b.hire("posters", 1);

    b.finish(combos, 12_000, 18_000, 18, 95, 58.0, 3, 24, 0x51a1_0001)
}

/// Medium ("Neon Boulevard"): 18x16 four-room arcade complex with two street entrances, 8 active
/// combos, Lv2-4 machines, and a five-person crew.
fn build_medium(
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
) -> BuiltPreset {
    let mut b = Builder::new(catalog, tuning, perks, 7);
    b.land(13, 24, 34, 43);
    b.floor(15, 26, 32, 41, "checker_purple");
    b.floor(24, 26, 32, 33, "carpet_confetti");
    b.floor(15, 34, 23, 41, "carpet_galaxy");
    b.floor(24, 34, 32, 41, "wood_warm");
    b.floor(25, 36, 30, 40, "checker_mint");
    b.wall_style("wood");
    b.entrances(&[(23, 42, Side::North), (33, 34, Side::West)]);
    b.wall_col(24, 26, 41, &[29, 37]);
    b.wall_row(34, 15, 32, &[19, 28]);

    // NW Classic & Pinball Wing (15..=23, 26..=33)
    b.decor("plant_palm", 15, 26, 0);
    b.place("cabinet_retro", 16, 26, 0, 4);
    b.place("cabinet_retro", 17, 26, 0, 3);
    b.place("cabinet_retro", 18, 26, 0, 3);
    b.decor("neon_sign", 19, 26, 0);
    b.place("pinball", 20, 26, 0, 3);
    b.place("pinball", 21, 26, 0, 3);
    b.decor("lava_lamp", 22, 26, 0);
    b.decor("plant_fern", 23, 26, 0);

    b.place("cabinet_space", 15, 28, 3, 3);
    b.decor("plant_palm", 15, 30, 0);
    b.place("cabinet_puzzle", 15, 31, 3, 3);
    b.decor("plant_fern", 15, 32, 0);
    b.place("bench", 15, 33, 3, 1);

    b.place("cabinet_fighter", 18, 30, 0, 3);
    b.decor("neon_sign", 19, 30, 0);
    b.place("cabinet_space", 20, 30, 0, 3);
    b.decor("lava_lamp", 21, 30, 0);
    b.place("cabinet_retro", 22, 30, 0, 3);

    // NE Claw & Prize Hall (24..=32, 26..=33)
    b.decor("floor_lamp", 24, 26, 0);
    b.place("claw_plush", 25, 26, 0, 3);
    b.place("claw_dino", 26, 26, 0, 3);
    b.decor("plush_shelf", 27, 26, 0);
    b.place("claw_plush", 28, 26, 0, 3);
    b.place("gachapon", 29, 26, 0, 3);
    b.place("skee_ball", 30, 26, 0, 3);
    b.place("basketball", 31, 26, 0, 3);
    b.decor("plush_statue", 32, 26, 0);

    b.decor("floor_lamp", 26, 29, 0);
    b.place("prize_counter", 27, 29, 0, 4);
    b.decor("plush_shelf", 29, 29, 0);
    b.place("gachapon", 32, 29, 1, 3);
    b.place("claw_dino", 32, 30, 1, 3);
    b.decor("plush_statue", 32, 31, 0);
    b.place("bench", 32, 32, 1, 1);
    b.decor("plant_palm", 32, 33, 0);

    // SW Speedway & Fight Pit (15..=23, 34..=41)
    b.decor("arcade_sign", 15, 34, 0);
    b.place("racing_sim", 15, 35, 3, 3);
    b.place("racing_sim", 15, 36, 3, 3);
    b.place("cabinet_fighter", 15, 38, 3, 3);
    b.place("cabinet_fighter", 15, 39, 3, 3);
    b.decor("lava_lamp", 15, 40, 0);
    b.decor("plant_palm", 15, 41, 0);

    b.decor("arcade_sign", 21, 35, 0);
    b.place("air_hockey", 19, 36, 0, 3);
    b.place("air_hockey", 19, 38, 0, 3);
    b.place("bench", 18, 41, 2, 1);
    b.decor("floor_lamp", 20, 41, 0);
    b.decor("plant_fern", 21, 41, 0);

    // SE Cafe, Lounge & Restrooms (24..=32, 34..=41)
    b.decor("plant_palm", 24, 34, 0);
    b.place("counter_pizza", 25, 34, 0, 3);
    b.place("counter_snack", 29, 34, 0, 3);

    b.place("dining_table", 26, 37, 0, 1);
    b.place("dining_table", 29, 37, 0, 1);
    b.decor("floor_lamp", 27, 38, 0);
    b.place("dining_table", 26, 39, 0, 1);
    b.place("dining_table", 29, 39, 0, 1);

    b.place("bench", 25, 41, 2, 1);
    b.decor("plant_fern", 26, 41, 0);
    b.place("bench", 28, 41, 2, 1);
    b.decor("plant_palm", 30, 41, 0);
    b.place("vending_soda", 32, 36, 1, 2);
    b.place("vending_snack", 32, 37, 1, 2);
    b.place("bench", 32, 38, 1, 1);
    b.place("restroom", 32, 39, 1, 1);
    b.place("restroom", 32, 40, 1, 1);
    b.decor("floor_lamp", 32, 41, 0);

    b.hire("cleaner", 1);
    b.hire("host", 2);
    b.hire("cashier", 2);
    b.hire("posters", 2);
    b.hire("tokens", 1);
    b.hire("loyalty", 1);

    b.finish(combos, 65_000, 92_000, 45, 360, 72.0, 6, 26, 0x51a1_0002)
}

/// Large and Festival share a six-wing arcade with three entrances and all ten combos.
/// Festival opens the final Old Town show and puts the six headliners in the VIP hall.
fn build_large(
    preset: Preset,
    catalog: &Catalog,
    tuning: &Tuning,
    perks: &Perks,
    combos: &Combos,
) -> BuiltPreset {
    let festival = preset == Preset::Festival;
    let level = if festival { tuning.max_level } else { 10 };
    let mut b = Builder::new(catalog, tuning, perks, level);
    b.land(5, 11, 42, 46);
    b.floor(8, 14, 39, 43, "checker_purple");
    b.floor(19, 14, 28, 28, "neon_grid");
    b.floor(29, 14, 39, 28, "carpet_galaxy");
    b.floor(8, 29, 18, 43, "carpet_confetti");
    b.floor(19, 29, 28, 43, "marble");
    b.floor(29, 29, 39, 43, "wood_warm");
    b.floor(31, 33, 36, 40, "checker_mint");
    b.wall_style("neon");
    b.entrances(&[
        (16, 44, Side::North),
        (31, 44, Side::North),
        (40, 29, Side::West),
    ]);
    b.wall_col(19, 14, 43, &[20, 21, 35, 36]);
    b.wall_col(29, 14, 43, &[20, 21, 35, 36]);
    b.wall_row(29, 8, 39, &[13, 14, 23, 24, 34, 35]);

    // 1. NW Retro & Pinball Museum (8..=18, 14..=28)
    b.decor("plant_palm", 8, 14, 0);
    for (x, item, lvl) in [
        (9, "cabinet_retro", 5),
        (10, "cabinet_retro", 4),
        (11, "cabinet_retro", 4),
        (13, "cabinet_space", 4),
        (14, "cabinet_space", 4),
        (15, "cabinet_fighter", 4),
    ] {
        b.place(item, x, 14, 0, lvl);
    }
    b.decor("neon_sign", 12, 14, 0);
    b.place("pinball", 16, 14, 0, 5);
    b.place("pinball", 17, 14, 0, 4);
    b.decor("lava_lamp", 18, 14, 0);

    b.decor("plant_palm", 8, 17, 0);
    b.place("cabinet_puzzle", 8, 18, 3, 4);
    b.decor("plant_fern", 8, 19, 0);
    b.place("bench", 8, 20, 3, 1);
    b.place("cabinet_puzzle", 8, 22, 3, 4);
    b.place("cabinet_retro", 8, 23, 3, 4);
    b.place("cabinet_space", 8, 24, 3, 4);
    b.decor("floor_lamp", 8, 26, 0);
    b.decor("plant_palm", 8, 28, 0);

    // Center island rows inside NW wing
    b.place("cabinet_retro", 11, 18, 0, 4);
    b.place("cabinet_retro", 12, 18, 0, 4);
    b.decor("neon_sign", 13, 18, 0);
    b.place("pinball", 14, 18, 0, 4);
    b.place("pinball", 15, 18, 0, 4);
    b.decor("floor_lamp", 16, 18, 0);

    b.place("cabinet_fighter", 11, 22, 0, 4);
    b.place("cabinet_fighter", 12, 22, 0, 4);
    b.decor("arcade_sign", 13, 22, 0);
    b.place("cabinet_space", 14, 22, 0, 4);
    b.place("cabinet_puzzle", 15, 22, 0, 4);
    b.decor("lava_lamp", 16, 22, 0);

    b.place("bench", 11, 26, 0, 1);
    b.decor("plant_fern", 12, 26, 0);
    b.place("bench", 15, 26, 0, 1);
    b.decor("plant_palm", 16, 26, 0);

    // 2. North-Center Grand Rhythm & VR Atrium (19..=28, 14..=28)
    b.decor("robot_statue", 19, 14, 0);
    b.decor("neon_sign", 20, 14, 0);
    b.place("dance_stage", 21, 14, 0, 5);
    b.decor("lava_lamp", 23, 14, 0);
    b.decor("arcade_sign", 24, 14, 0);
    b.place("dance_stage", 25, 14, 0, 5);
    b.decor("neon_sign", 27, 14, 0);
    b.decor("robot_statue", 28, 14, 0);

    b.decor("lava_lamp", 20, 19, 0);
    b.place("vr_pod", 21, 19, 0, 5);
    b.place("vr_pod", 22, 19, 0, 4);
    b.decor("neon_sign", 23, 19, 0);
    b.decor("neon_sign", 24, 19, 0);
    b.place("vr_pod", 25, 19, 0, 4);
    b.place("vr_pod", 26, 19, 0, 5);
    b.decor("lava_lamp", 27, 19, 0);

    b.place("vr_pod", 21, 23, 0, 4);
    b.place("vr_pod", 22, 23, 0, 4);
    b.decor("robot_statue", 23, 23, 0);
    b.decor("robot_statue", 24, 23, 0);
    b.place("vr_pod", 25, 23, 0, 4);
    b.place("vr_pod", 26, 23, 0, 4);

    b.decor("plant_palm", 20, 27, 0);
    b.place("bench", 21, 27, 2, 1);
    b.place("bench", 26, 27, 2, 1);
    b.decor("plant_palm", 27, 27, 0);

    // 3. NE Speedway & Sports Arena (29..=39, 14..=28)
    b.decor("arcade_sign", 29, 14, 0);
    b.place("racing_sim", 30, 14, 0, 5);
    b.place("racing_sim", 31, 14, 0, 4);
    b.place("racing_sim", 32, 14, 0, 4);
    b.place("racing_sim", 33, 14, 0, 5);
    b.decor("robot_statue", 34, 14, 0);
    b.place("basketball", 35, 14, 0, 4);
    b.place("basketball", 36, 14, 0, 4);
    b.place("skee_ball", 37, 14, 0, 4);
    b.place("skee_ball", 38, 14, 0, 4);
    b.decor("floor_lamp", 39, 14, 0);

    b.place("cabinet_racer", 31, 18, 0, 4);
    b.place("cabinet_racer", 32, 18, 0, 4);
    b.place("cabinet_racer", 33, 18, 0, 4);
    b.place("cabinet_racer", 34, 18, 0, 4);
    b.decor("arcade_sign", 35, 18, 0);
    b.place("air_hockey", 36, 18, 0, 4);

    b.place("air_hockey", 31, 22, 0, 4);
    b.decor("neon_sign", 34, 22, 0);
    b.place("air_hockey", 36, 22, 0, 4);

    b.place("cabinet_fighter", 39, 20, 1, 4);
    b.place("cabinet_fighter", 39, 21, 1, 4);
    b.decor("arcade_sign", 39, 22, 0);
    b.place("cabinet_fighter", 39, 23, 1, 4);
    b.decor("lava_lamp", 39, 25, 0);
    b.place("bench", 39, 26, 1, 1);
    b.decor("plant_palm", 39, 28, 0);

    b.place("basketball", 31, 25, 0, 4);
    b.place("skee_ball", 32, 25, 0, 4);
    b.decor("floor_lamp", 33, 25, 0);
    b.decor("plant_fern", 37, 27, 0);

    // 4. SW Plush & Prize Emporium (8..=18, 29..=43, front door at (16,43))
    b.decor("plush_statue", 8, 29, 0);
    b.place("claw_plush", 9, 29, 0, 4);
    b.place("claw_dino", 10, 29, 0, 4);
    b.decor("plush_shelf", 11, 29, 0);
    b.place("claw_cat", 12, 29, 0, 5);
    b.place("claw_cat", 15, 29, 0, 5);
    b.decor("plush_shelf", 16, 29, 0);
    b.place("claw_dino", 17, 29, 0, 4);
    b.decor("plush_statue", 18, 29, 0);

    b.place("gachapon", 8, 32, 3, 4);
    b.place("gachapon", 8, 33, 3, 4);
    b.place("claw_plush", 8, 34, 3, 4);
    b.decor("plush_shelf", 8, 35, 0);
    b.place("claw_dino", 8, 36, 3, 4);
    b.place("claw_cat", 8, 37, 3, 5);
    b.place("gachapon", 8, 38, 3, 4);
    b.decor("floor_lamp", 8, 40, 0);
    b.decor("plant_palm", 8, 42, 0);
    b.decor("plant_fern", 8, 43, 0);

    b.place("prize_counter", 11, 33, 0, 5);
    b.decor("plush_statue", 13, 33, 0);
    b.place("prize_counter", 14, 33, 0, 5);
    b.decor("floor_lamp", 16, 33, 0);

    b.place("skee_ball", 11, 37, 0, 4);
    b.place("skee_ball", 12, 37, 0, 4);
    b.decor("plush_shelf", 13, 37, 0);
    b.place("claw_plush", 14, 37, 0, 4);
    b.place("claw_cat", 15, 37, 0, 5);
    b.decor("lava_lamp", 16, 37, 0);

    b.place("bench", 11, 42, 2, 1);
    b.decor("plant_palm", 13, 42, 0);
    b.decor("floor_lamp", 18, 42, 0);

    // 5. South-Center VIP Neon Showcase (19..=28, 29..=43)
    b.decor("plant_palm", 19, 29, 0);
    b.place("vr_pod", 20, 29, 0, 5);
    b.place("vr_pod", 21, 29, 0, 5);
    b.decor("neon_sign", 22, 29, 0);
    b.decor("neon_sign", 25, 29, 0);
    b.place("claw_cat", 26, 29, 0, 5);
    b.place("claw_cat", 27, 29, 0, 5);
    b.decor("plant_palm", 28, 29, 0);

    if festival {
        let headliners = ["prism", "pearl", "vinyl", "turbo", "orbit", "encore"];
        for (x, item) in (21..).zip(headliners) {
            b.place(item, x, 33, 0, 5);
        }
    } else {
        b.place("cabinet_racer", 21, 33, 0, 5);
        b.place("cabinet_racer", 22, 33, 0, 5);
        b.decor("robot_statue", 23, 33, 0);
        b.decor("plush_statue", 24, 33, 0);
        b.place("cabinet_space", 25, 33, 0, 5);
        b.place("cabinet_space", 26, 33, 0, 5);
    }

    b.decor("lava_lamp", 20, 38, 0);
    b.place("pinball", 21, 38, 0, 5);
    b.place("dance_stage", 23, 38, 0, 5);
    b.place("pinball", 26, 38, 0, 5);
    b.decor("lava_lamp", 27, 38, 0);

    b.decor("plant_palm", 19, 43, 0);
    b.place("bench", 21, 43, 2, 1);
    b.decor("floor_lamp", 23, 43, 0);
    b.decor("floor_lamp", 24, 43, 0);
    b.place("bench", 26, 43, 2, 1);
    b.decor("plant_palm", 28, 43, 0);

    // 6. SE Food Court & Restrooms (29..=39, 29..=43, front door (31,43), side door (39,29))
    b.decor("plant_palm", 29, 29, 0);
    b.place("counter_pizza", 30, 29, 0, 5);
    b.place("counter_pizza", 32, 29, 0, 4);
    b.place("counter_snack", 36, 29, 0, 4);

    b.place("dining_table", 31, 33, 0, 1);
    b.place("dining_table", 34, 33, 0, 1);
    b.place("dining_table", 31, 36, 0, 1);
    b.place("dining_table", 34, 36, 0, 1);
    b.place("dining_table", 31, 39, 0, 1);
    b.place("dining_table", 34, 39, 0, 1);
    b.decor("floor_lamp", 32, 35, 0);
    b.decor("floor_lamp", 35, 35, 0);
    b.decor("plant_fern", 32, 38, 0);
    b.decor("plant_fern", 35, 38, 0);

    b.place("counter_snack", 36, 32, 1, 4);
    b.place("vending_soda", 39, 32, 1, 4);
    b.place("vending_soda", 39, 33, 1, 4);
    b.place("vending_snack", 39, 34, 1, 4);
    b.place("bench", 39, 35, 1, 1);
    b.decor("plant_palm", 39, 36, 0);
    b.place("restroom", 39, 38, 1, 1);
    b.place("restroom", 39, 39, 1, 1);
    b.place("restroom", 39, 40, 1, 1);
    b.decor("floor_lamp", 39, 42, 0);
    b.decor("plant_palm", 39, 43, 0);

    b.place("bench", 34, 43, 2, 1);
    b.decor("plant_fern", 35, 43, 0);
    b.place("bench", 37, 43, 2, 1);

    b.hire("cleaner", 3);
    b.hire("host", 3);
    b.hire("cashier", 3);
    b.hire("manager", 1);
    b.hire("posters", 4);
    b.hire("tokens", 3);
    b.hire("hype_speakers", 2);
    b.hire("loyalty", 2);
    b.hire("ticket_printer", 2);
    b.hire("golden_rollers", 2);

    let mut built = b.finish(combos, 450_000, 260_000, 120, 1_450, 82.0, 12, 30, 0x51a1_0003);
    if festival {
        built.arcade.tour.stage = crate::tour::STAGES - 1;
    }
    built
}
