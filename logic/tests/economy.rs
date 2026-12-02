//! The economy as a player meets it: two bots play thirty minutes each through
//! `Arcade::apply` and `Arcade::manage`, and the tables are checked for the order that the
//! balance promises. The last test builds the fullest legal arcade and measures its save.
//!
//! Run `cargo test --test economy -- --nocapture` to read the bots' summaries.
mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::catalog::{Behavior, ItemDef};
use arcade_empire_logic::goals::{self, GoalKind};
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::ledger::INCOME_2X;
use arcade_empire_logic::manage::{Order, QUICK_FIX_BELOW};
use arcade_empire_logic::objects::{Placed, MACHINE_LEVELS, MAX_LEVEL};
use arcade_empire_logic::perks::{level_of, Owned};
use arcade_empire_logic::save;
use arcade_empire_logic::sim::{Clock, Dice, Event};
use arcade_empire_logic::Arcade;
use common::{Lcg, Rules};
use exact_game::Data;
use std::collections::BTreeMap;

const HZ: u32 = 60;
const MINUTES: u64 = 30;
const TICKS: u64 = MINUTES * 60 * HZ as u64;
/// A guest who is still on the floor after this many seconds is stuck.
const LONGEST_VISIT_SECONDS: u64 = 8 * 60;

/// What a bot's game looked like. The test prints it as JSON.
#[derive(Clone, Debug, Default, PartialEq, Data)]
struct Summary {
    bot: String,
    seed: u32,
    /// Seconds until the first machine level or the second machine.
    first_upgrade_seconds: f32,
    /// The seconds at which each level was reached, level 2 first.
    level_seconds: Vec<u32>,
    level: u32,
    /// Takings less upkeep and wages for each whole minute.
    net_per_minute: Vec<i64>,
    /// The base income rate after minutes 5, 10, 15, 20, 25 and 30.
    base_rate_at_5_minute_marks: Vec<i64>,
    /// Every dollar earned so far, after the same minutes.
    lifetime_at_5_minute_marks: Vec<i64>,
    /// Seconds until a franchise opened: level 10, or $150,000 earned. Zero when it did not.
    franchise_open_seconds: u32,
    cash: i64,
    lifetime_earned: i64,
    items: u32,
    machines: u32,
    machine_levels_bought: u32,
    floor_tiles: u32,
    staff: u32,
    upgrade_levels: u32,
    goals_claimed: u32,
    golden_tokens: u32,
    combos: Vec<String>,
    fevers: u32,
    fever_earned: i64,
    jackpots: u32,
    tickets_redeemed: u32,
    vips_served: u32,
    quick_fixes: u32,
    served: u32,
    satisfaction: u32,
    most_walkers: u32,
    /// The longest time without a paid play, after the first minute.
    longest_quiet_seconds: u32,
    stars_available: u32,
    save_bytes: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// Looks every second, collects every jackpot, fixes every failing machine and buys what
    /// pays back fastest.
    Optimal,
    /// Looks every 15 seconds, does one thing, leaves jackpots alone and buys what is cheap.
    Average,
}

struct Bot {
    arcade: Arcade,
    rules: Rules,
    style: Style,
    tick: u64,
    dice: Lcg,
    /// The bot's own coin, apart from the world's dice.
    whim: Lcg,
    summary: Summary,
    first_seen: BTreeMap<u32, u64>,
    last_paid_tick: u64,
    levels_bought: u32,
}

/// Where the bots put machines: (x, y, quarter turns). Column 12 stays free, so that every aisle
/// reaches the entrance.
fn machine_slots() -> Vec<(i32, i32, u8)> {
    let mut slots = vec![(13, 9, 0), (14, 9, 0), (11, 12, 2)];
    for (y, turns) in [(9, 0), (12, 2), (13, 0)] {
        for x in [8, 7, 15, 16] {
            slots.push((x, y, turns));
        }
    }
    for x in [9, 10, 11, 13, 14, 8, 15, 7, 16] {
        slots.push((x, 7, 0));
    }
    for x in [17, 18, 19, 20, 6, 5, 4, 3] {
        for (y, turns) in [(9, 0), (12, 2), (13, 0), (7, 0)] {
            slots.push((x, y, turns));
        }
    }
    slots
}

/// The parts of the plot that the bots lay floor on, in order. The first three are on the land
/// that a new arcade owns, and the last two need more land.
const WINGS: [((i32, i32), (i32, i32)); 5] = [
    ((7, 9), (8, 14)),
    ((15, 9), (16, 14)),
    ((7, 7), (16, 8)),
    ((17, 7), (20, 14)),
    ((3, 7), (6, 14)),
];

impl Bot {
    fn new(style: Style, seed: u32) -> Self {
        let rules = common::rules();
        Self {
            arcade: Arcade::starter(&rules.tuning),
            rules,
            style,
            tick: 0,
            dice: Lcg(u64::from(seed)),
            whim: Lcg(u64::from(seed) ^ 0x5eed),
            summary: Summary {
                bot: match style {
                    Style::Optimal => "optimal".into(),
                    Style::Average => "average".into(),
                },
                seed,
                first_upgrade_seconds: -1.0,
                ..Summary::default()
            },
            first_seen: BTreeMap::new(),
            last_paid_tick: 0,
            levels_bought: 0,
        }
    }

    fn seconds(&self) -> f32 {
        self.tick as f32 / HZ as f32
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        let before = (self.arcade.cash, self.arcade.objects.len(), self.arcade.revision);
        let result = self
            .arcade
            .apply(&self.rules.catalog, &self.rules.tuning, command);
        if result.is_err() {
            let after = (self.arcade.cash, self.arcade.objects.len(), self.arcade.revision);
            assert_eq!(before, after, "a refused command changed the arcade");
        }
        result
    }

    fn order(&mut self, order: Order) -> Result<(), Refusal> {
        let rules = &self.rules;
        let before = (self.arcade.cash, self.arcade.golden_tokens, self.arcade.dirty);
        let result = self
            .arcade
            .manage(&rules.catalog, &rules.tuning, &rules.perks, order);
        if result.is_err() {
            let after = (self.arcade.cash, self.arcade.golden_tokens, self.arcade.dirty);
            assert_eq!(before, after, "a refused order changed the arcade");
        }
        result
    }

    fn item(&self, id: &str) -> &ItemDef {
        self.rules.catalog.item(id).unwrap()
    }

    fn has(&self, item: &str) -> usize {
        self.arcade.objects.copies(item)
    }

    fn machines(&self) -> Vec<&Placed> {
        self.arcade
            .objects
            .iter()
            .filter(|placed| self.item(&placed.item).behavior() == Some(Behavior::TimedAttraction))
            .collect()
    }

    fn progressed(&mut self) {
        if self.summary.first_upgrade_seconds < 0.0 {
            self.summary.first_upgrade_seconds = self.seconds();
        }
    }

    /// Buys an item at a tile when the level, the money and the layout allow it.
    fn buy(&mut self, item: &str, x: i32, y: i32, turns: u8) -> bool {
        let def = self.item(item);
        if def.unlock_level > self.arcade.level || self.arcade.item_price(def) > self.arcade.cash {
            return false;
        }
        let machine = def.behavior() == Some(Behavior::TimedAttraction);
        let placed = self
            .apply(Command::Place {
                item: item.into(),
                at: Tile::new(x, y),
                rotation: Rotation::new(turns),
            })
            .is_ok();
        if placed && machine && self.machines().len() >= 2 {
            self.progressed();
        }
        placed
    }

    /// Buys a machine at the first free slot.
    fn buy_machine(&mut self, item: &str) -> bool {
        for (x, y, turns) in machine_slots() {
            let free = self
                .arcade
                .can_place(
                    &self.rules.catalog,
                    item,
                    Tile::new(x, y),
                    Rotation::new(turns),
                    None,
                )
                .is_ok();
            if free {
                return self.buy(item, x, y, turns);
            }
        }
        false
    }

    fn free_slot(&self) -> bool {
        machine_slots().into_iter().any(|(x, y, turns)| {
            self.arcade
                .can_place(
                    &self.rules.catalog,
                    "cabinet_retro",
                    Tile::new(x, y),
                    Rotation::new(turns),
                    None,
                )
                .is_ok()
        })
    }

    fn upgrade(&mut self, id: u32) -> bool {
        let done = self.order(Order::UpgradeMachine { id }).is_ok();
        if done {
            self.levels_bought += 1;
            self.progressed();
        }
        done
    }

    fn hire(&mut self, perk: &str) -> bool {
        self.order(Order::Hire { perk: perk.into() }).is_ok()
    }

    /// The next wing without floor, and what its land and floor cost.
    fn next_wing(&self) -> Option<(Command, i64)> {
        WINGS.iter().find_map(|(from, to)| {
            let (from, to) = (Tile::new(from.0, from.1), Tile::new(to.0, to.1));
            let style = Arcade::START_FLOOR;
            let quote = self
                .arcade
                .expand_floor_quote(&self.rules.catalog, &self.rules.tuning, from, to, style)
                .ok()?;
            let command = Command::ExpandFloor {
                from,
                to,
                style: style.into(),
            };
            Some((command, quote.total_cost()))
        })
    }

    /// Lays floor on the next wing, and buys its land when the arcade does not own it.
    fn expand(&mut self) -> bool {
        match self.next_wing() {
            Some((command, _)) => self.apply(command).is_ok(),
            None => false,
        }
    }

    /// What a machine of an item earns in a minute at 70 percent use, less its upkeep.
    fn rate(def: &ItemDef) -> f32 {
        0.7 * 60.0 / def.duration_seconds * def.revenue_per_use as f32 * def.capacity as f32
            - def.upkeep_per_minute as f32
    }

    /// The things that the opening goals ask for, and the items of the planned combos. Returns
    /// whether the bot did one.
    fn follow_the_plan(&mut self) -> bool {
        let level = self.arcade.level;
        // Three retro cabinets in a row: the first machines and the first combo.
        for x in [9, 10, 11] {
            if self.arcade.objects.covering(&self.rules.catalog, Tile::new(x, 9)).is_none() {
                return self.buy("cabinet_retro", x, 9, 0);
            }
        }
        let wants = |bot: &Bot, item: &str| bot.has(item) == 0 && bot.item(item).unlock_level <= level;
        if wants(self, "vending_soda") {
            return self.buy("vending_soda", 13, 12, 2);
        }
        if self.has("plant_palm") < 2 {
            let x = if self.has("plant_palm") == 0 { 14 } else { 11 };
            return self.buy("plant_palm", x, 13, 0);
        }
        if wants(self, "prize_counter") {
            return self.buy("prize_counter", 9, 13, 0);
        }
        if wants(self, "vending_snack") && self.arcade.cash > 800 {
            return self.buy("vending_snack", 14, 12, 2);
        }
        if wants(self, "bench") && self.has("vending_snack") > 0 {
            return self.buy("bench", 13, 13, 0);
        }
        if self.has("claw_plush") < 2 && level >= 2 && self.arcade.cash > 600 {
            let x = if self.has("claw_plush") == 0 { 9 } else { 10 };
            return self.buy("claw_plush", x, 12, 2);
        }
        if wants(self, "plush_shelf") && self.has("claw_plush") == 2 && self.arcade.cash > 1500 {
            return self.arcade.plot.has_floor(Tile::new(8, 13)) && self.buy("plush_shelf", 8, 13, 0);
        }
        false
    }

    /// What the present goal asks for, when the bot can buy it. Returns whether it did.
    fn follow_the_goal(&mut self) -> bool {
        let rules = &self.rules;
        let goal = goals::GOALS.get(self.arcade.goal_step as usize).copied();
        let Some(goal) = goal else {
            return false;
        };
        if goals::progress_of(&self.arcade, &rules.catalog, &rules.perks, goal.kind) >= goal.target {
            return false;
        }
        match goal.kind {
            GoalKind::MachineLevel => {
                let best = self
                    .machines()
                    .iter()
                    .max_by_key(|placed| (placed.level, std::cmp::Reverse(placed.id)))
                    .map(|placed| placed.id);
                best.is_some_and(|id| self.upgrade(id))
            }
            GoalKind::StaffHired => {
                for perk in ["technician", "cleaner", "host", "cashier", "manager"] {
                    if self.hire(perk) {
                        return true;
                    }
                }
                false
            }
            GoalKind::Upgrades => {
                for perk in ["posters", "tokens", "parts", "hype_speakers", "loyalty"] {
                    if self.hire(perk) {
                        return true;
                    }
                }
                false
            }
            GoalKind::FloorTiles => self.expand(),
            GoalKind::TotalItems => {
                self.buy_machine("cabinet_retro") || self.buy_machine("plant_palm")
            }
            _ => false,
        }
    }

    /// The purchase that pays back fastest: a new machine, a machine level or an upgrade.
    /// Returns whether the bot bought something.
    fn invest(&mut self) -> bool {
        #[derive(Clone)]
        enum Buy {
            Machine(String),
            Level(u32),
            Perk(&'static str),
            Floor,
        }
        let rules = &self.rules;
        let level = self.arcade.level;
        let income: f32 = self
            .machines()
            .iter()
            .map(|placed| {
                let def = self.item(&placed.item);
                0.7 * 60.0 / def.duration_seconds
                    * placed.stats().speed
                    * def.capacity as f32
                    * self.arcade.price_of(&rules.catalog, &rules.perks, placed.id) as f32
            })
            .sum();
        // (minutes to pay back, price, what)
        let mut offers: Vec<(f32, i64, Buy)> = Vec::new();
        let room = self.free_slot();
        if room {
            for def in &rules.catalog.items {
                let fits = def.footprint == [1, 1]
                    && def.behavior() == Some(Behavior::TimedAttraction)
                    && def.unlock_level <= level;
                if fits {
                    let price = self.arcade.item_price(def);
                    offers.push((price as f32 / Self::rate(def), price, Buy::Machine(def.id.clone())));
                }
            }
        } else if let Some((_, price)) = self.next_wing() {
            offers.push((0.5, price, Buy::Floor));
        }
        for placed in self.machines() {
            let def = self.item(&placed.item);
            let Some(price) = self.arcade.upgrade_price(&rules.catalog, placed.id) else {
                continue;
            };
            let (now, next) = (
                MACHINE_LEVELS[usize::from(placed.level) - 1],
                MACHINE_LEVELS[usize::from(placed.level)],
            );
            let earns = 0.7 * 60.0 / def.duration_seconds
                * now.speed
                * def.capacity as f32
                * self.arcade.price_of(&rules.catalog, &rules.perks, placed.id) as f32;
            let gain = earns * (next.pay * next.speed / (now.pay * now.speed) - 1.0);
            offers.push((price as f32 / gain.max(0.01), price, Buy::Level(placed.id)));
        }
        for (perk, share) in [("tokens", 0.12), ("posters", 0.04), ("loyalty", 0.03)] {
            let def = rules.perks.get(perk).unwrap();
            if def.unlock_level > level {
                continue;
            }
            if let Some(price) = self.arcade.perk_price(&rules.perks, perk) {
                offers.push((price as f32 / (income * share).max(0.01), price, Buy::Perk(perk)));
            }
        }
        let machines = self.machines().len() as u32;
        let technicians = level_of(&self.arcade.perks, "technician");
        if technicians < machines / 8 && level >= 2 {
            let price = self.arcade.perk_price(&rules.perks, "technician").unwrap_or(i64::MAX);
            offers.push((2.0, price, Buy::Perk("technician")));
        }
        offers.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let cash = self.arcade.cash;
        let pick = match self.style {
            // The best offer, or the best one in reach when the best is far away.
            Style::Optimal => offers
                .first()
                .filter(|best| best.1 <= cash)
                .or_else(|| {
                    let far = offers.first().is_some_and(|best| best.1 > cash * 3);
                    offers.iter().find(|offer| far && offer.1 <= cash)
                })
                .cloned(),
            // Something in reach, chosen without much thought, with a fifth of the cash kept.
            Style::Average => {
                let reach: Vec<_> = offers.iter().filter(|offer| offer.1 * 5 <= cash * 4).collect();
                let at = (self.whim.roll() * reach.len() as f32) as usize;
                reach.get(at.min(reach.len().saturating_sub(1))).map(|offer| (*offer).clone())
            }
        };
        match pick {
            Some((_, _, Buy::Machine(item))) => self.buy_machine(&item),
            Some((_, _, Buy::Level(id))) => self.upgrade(id),
            Some((_, _, Buy::Perk(perk))) => self.hire(perk),
            Some((_, _, Buy::Floor)) => self.expand(),
            None => false,
        }
    }

    /// One look at the arcade by the player.
    fn act(&mut self) {
        while self.order(Order::ClaimGoal).is_ok() {
            self.summary.goals_claimed += 1;
        }
        let failing: Vec<u32> = self
            .arcade
            .objects
            .iter()
            .filter(|placed| placed.condition < QUICK_FIX_BELOW)
            .filter(|placed| self.item(&placed.item).earns())
            .map(|placed| placed.id)
            .collect();
        let pops: Vec<u32> = self.arcade.pops.iter().map(|pop| pop.id).collect();
        match self.style {
            Style::Optimal => {
                for id in pops {
                    self.order(Order::CollectPop { id }).unwrap();
                }
                for id in failing {
                    self.order(Order::QuickFix { id }).unwrap();
                }
                if self.arcade.golden_tokens >= 5 && self.arcade.ledger.boost_seconds(INCOME_2X) == 0
                {
                    self.order(Order::UseBoost {
                        kind: INCOME_2X.into(),
                    })
                    .unwrap();
                }
                for _ in 0..4 {
                    if !(self.follow_the_plan() || self.follow_the_goal() || self.invest()) {
                        break;
                    }
                }
            }
            Style::Average => {
                if let Some(id) = failing.first() {
                    self.order(Order::QuickFix { id: *id }).unwrap();
                    return;
                }
                let _ = self.follow_the_plan() || self.follow_the_goal() || self.invest();
            }
        }
    }

    fn step(&mut self) {
        self.tick += 1;
        let clock = Clock {
            tick: self.tick,
            hz: HZ,
        };
        let rules = &self.rules;
        let events = self.arcade.step(
            &rules.catalog,
            &rules.tuning,
            &rules.perks,
            &rules.combos,
            clock,
            &mut self.dice,
        );
        for event in events {
            match event {
                Event::LevelUp { .. } => self.summary.level_seconds.push(self.seconds() as u32),
                Event::Paid { .. } => {
                    if self.tick > 60 * u64::from(HZ) {
                        let quiet = ((self.tick - self.last_paid_tick) / u64::from(HZ)) as u32;
                        self.summary.longest_quiet_seconds =
                            self.summary.longest_quiet_seconds.max(quiet);
                    }
                    self.last_paid_tick = self.tick;
                }
                Event::FeverEnd { earned } => self.summary.fever_earned += earned,
                _ => {}
            }
        }
        assert!(self.arcade.cash >= 0, "the cash fell below zero");
        if self.summary.franchise_open_seconds == 0 && self.arcade.franchise_unlocked() {
            self.summary.franchise_open_seconds = self.seconds() as u32;
        }
        let walkers = self.arcade.crowd.customers.len() as u32;
        self.summary.most_walkers = self.summary.most_walkers.max(walkers);
        if self.tick % u64::from(HZ) == 0 {
            // No guest stays for ever: a guest who cannot move on is a deadlock.
            let here: Vec<u32> = self.arcade.crowd.customers.iter().map(|c| c.id).collect();
            self.first_seen.retain(|id, _| here.contains(id));
            for id in here {
                let since = *self.first_seen.entry(id).or_insert(self.tick);
                assert!(
                    self.tick - since < LONGEST_VISIT_SECONDS * u64::from(HZ),
                    "guest {id} has been on the floor since tick {since}: {:?}",
                    self.arcade.crowd.get(id)
                );
            }
        }
        if self.tick % (60 * u64::from(HZ)) == 0 {
            let ledger = &self.arcade.ledger;
            self.summary
                .net_per_minute
                .push(ledger.last_operating_income - ledger.last_operating_expense);
            if (self.tick / (60 * u64::from(HZ))) % 5 == 0 {
                self.summary
                    .base_rate_at_5_minute_marks
                    .push(ledger.base_income_per_minute);
                self.summary
                    .lifetime_at_5_minute_marks
                    .push(ledger.lifetime_earned);
            }
        }
        let every = match self.style {
            Style::Optimal => u64::from(HZ),
            Style::Average => 15 * u64::from(HZ),
        };
        // The average player needs a moment to find the shop. The first look is at 5 seconds.
        let first = match self.style {
            Style::Optimal => 1,
            Style::Average => 5 * u64::from(HZ),
        };
        if self.tick == first || (self.tick > first && (self.tick - first) % every == 0) {
            self.act();
        }
    }

    fn play(mut self) -> (Summary, String) {
        for _ in 0..TICKS {
            self.step();
        }
        let arcade = &self.arcade;
        let rules = &self.rules;
        let text = save::encode(arcade, 0.0);
        let staff_and_upgrades = |kind: &str| -> u32 {
            arcade
                .perks
                .iter()
                .filter(|owned| rules.perks.get(&owned.id).is_some_and(|def| def.kind == kind))
                .map(|owned| owned.level)
                .sum()
        };
        let summary = Summary {
            level: arcade.level,
            cash: arcade.cash,
            lifetime_earned: arcade.ledger.lifetime_earned,
            items: arcade.objects.len() as u32,
            machines: self.machines().len() as u32,
            machine_levels_bought: self.levels_bought,
            floor_tiles: arcade.plot.floor_count() as u32,
            staff: staff_and_upgrades("staff"),
            upgrade_levels: staff_and_upgrades("upgrade"),
            golden_tokens: arcade.golden_tokens,
            combos: arcade.discovered_combos.iter().cloned().collect(),
            fevers: arcade.hype.fevers_triggered,
            jackpots: arcade.jackpots,
            tickets_redeemed: arcade.tickets_redeemed,
            vips_served: arcade.vips_served,
            quick_fixes: arcade.quick_fixes,
            served: arcade.crowd.served,
            satisfaction: arcade.crowd.satisfaction.round() as u32,
            stars_available: arcade.stars_available(),
            save_bytes: text.len() as u32,
            ..self.summary
        };
        (summary, text)
    }
}

/// What every thirty-minute game must show, whoever plays it.
fn check(summary: &Summary) {
    let who = &summary.bot;
    assert!(
        (0.0..=30.0).contains(&summary.first_upgrade_seconds),
        "{who}: the first upgrade came after {} seconds",
        summary.first_upgrade_seconds
    );
    assert!(summary.level >= 5, "{who}: level {} after 30 minutes", summary.level);
    let levels = &summary.level_seconds;
    assert!(
        levels.windows(2).all(|pair| pair[0] <= pair[1]),
        "{who}: the levels are out of order: {levels:?}"
    );
    assert!(
        levels[0] < levels[1] && levels[1] < levels[3],
        "{who}: levels 2, 3 and 5 did not come one after the other: {levels:?}"
    );
    assert!(levels[0] <= 120, "{who}: level 2 after {} seconds", levels[0]);
    assert!(levels[1] <= 300, "{who}: level 3 after {} seconds", levels[1]);
    assert!(levels[3] <= 900, "{who}: level 5 after {} seconds", levels[3]);
    assert!(!summary.combos.is_empty(), "{who}: no combo was found");
    assert!(summary.fevers >= 1, "{who}: no Fever");
    assert!(summary.tickets_redeemed >= 1, "{who}: no tickets were redeemed");
    assert!(summary.staff >= 1, "{who}: no staff were hired");
    assert!(summary.machine_levels_bought >= 1, "{who}: no machine got a level");
    assert!(summary.goals_claimed >= 9, "{who}: {} goals", summary.goals_claimed);
    assert_eq!(summary.net_per_minute.len() as u64, MINUTES);
    // No stall: from the second minute on, every minute earns more than it costs, and plays
    // never stop for long.
    for (minute, net) in summary.net_per_minute.iter().enumerate().skip(1) {
        assert!(*net > 0, "{who}: minute {} earned {net}", minute + 1);
    }
    assert!(
        summary.longest_quiet_seconds <= 30,
        "{who}: {} seconds without a paid play",
        summary.longest_quiet_seconds
    );
    let early: i64 = summary.net_per_minute[1..6].iter().sum();
    let late: i64 = summary.net_per_minute[24..].iter().sum::<i64>() * 5 / 6;
    assert!(
        late > 3 * early,
        "{who}: the arcade earns ${late} in five late minutes and ${early} in five early ones"
    );
    assert!(summary.most_walkers <= 48);
    assert!(summary.satisfaction >= 50, "{who}: happiness {}", summary.satisfaction);
    assert!(summary.save_bytes < 15_000);
}

#[test]
fn an_optimal_player_and_an_average_player_both_grow_for_thirty_minutes() {
    let (optimal, optimal_save) = Bot::new(Style::Optimal, 11).play();
    let (average, average_save) = Bot::new(Style::Average, 11).play();
    for summary in [&optimal, &average] {
        println!("{}", exact_game::json::to_string(summary).unwrap());
        check(summary);
    }
    assert!(
        optimal.lifetime_earned > average.lifetime_earned,
        "attention pays: ${} with it and ${} without",
        optimal.lifetime_earned,
        average.lifetime_earned
    );
    assert!(
        optimal.lifetime_earned < 12 * average.lifetime_earned,
        "an average player is not left far behind: ${} against ${}",
        average.lifetime_earned,
        optimal.lifetime_earned
    );
    // The pace of a first session: the franchise opens inside it, and not in its first minutes.
    for summary in [&optimal, &average] {
        let open = summary.franchise_open_seconds;
        assert!(
            (5 * 60..=30 * 60).contains(&open),
            "{}: the franchise opened after {open} seconds",
            summary.bot
        );
    }
    assert!(optimal.franchise_open_seconds < average.franchise_open_seconds);

    // The same seed and the same player give the same game, byte for byte.
    let (again, again_save) = Bot::new(Style::Optimal, 11).play();
    assert_eq!(again, optimal);
    assert_eq!(again_save, optimal_save);
    let (again, again_save) = Bot::new(Style::Average, 11).play();
    assert_eq!(again, average);
    assert_eq!(again_save, average_save);
    let (other, other_save) = Bot::new(Style::Average, 12).play();
    assert_ne!(other_save, average_save, "another seed gives another game");
    check(&other);
}

fn tiles(def: &ItemDef) -> f32 {
    (def.footprint[0] * def.footprint[1]) as f32
}

/// Dollars a minute for each tile of footprint, less upkeep, at a share of full use.
fn net_per_tile(def: &ItemDef, used: f32) -> f32 {
    let takings = 60.0 / def.duration_seconds * def.revenue_per_use as f32 * def.capacity as f32;
    (used * takings - def.upkeep_per_minute as f32) / tiles(def)
}

#[test]
fn a_machine_of_a_higher_level_earns_more_for_each_tile_than_every_machine_below_it() {
    let catalog = common::catalog();
    let machines: Vec<&ItemDef> = catalog
        .items
        .iter()
        .filter(|item| item.category == "arcade")
        .collect();
    assert_eq!(machines.len(), 16);
    for used in [1.0, 0.7] {
        for high in &machines {
            for low in &machines {
                if high.unlock_level > low.unlock_level {
                    assert!(
                        net_per_tile(high, used) > net_per_tile(low, used),
                        "{} (level {}) earns {:.0} a tile and {} (level {}) earns {:.0} at {used} use",
                        high.id,
                        high.unlock_level,
                        net_per_tile(high, used),
                        low.id,
                        low.unlock_level,
                        net_per_tile(low, used)
                    );
                }
            }
        }
    }
    for machine in &machines {
        assert!(
            (5.0..=12.0).contains(&machine.duration_seconds),
            "{}: a play takes {} seconds",
            machine.id,
            machine.duration_seconds
        );
        let payback = machine.price as f32 / (net_per_tile(machine, 0.7) * tiles(machine));
        assert!(
            (2.0..=95.0).contains(&payback),
            "{} pays back in {payback:.1} minutes",
            machine.id
        );
    }
    let retro = catalog.item("cabinet_retro").unwrap();
    assert_eq!((retro.price, retro.revenue_per_use), (150, 10));
    assert_eq!((retro.duration_seconds, retro.upkeep_per_minute), (6.0, 3));
    let payback = 150.0 / net_per_tile(retro, 0.7);
    assert!((2.0..=2.4).contains(&payback), "the first cabinet pays back in {payback:.2} minutes");
}

#[test]
fn a_dearer_machine_takes_longer_to_pay_back() {
    let catalog = common::catalog();
    let mut machines: Vec<&ItemDef> = catalog
        .items
        .iter()
        .filter(|item| item.category == "arcade")
        .collect();
    machines.sort_by_key(|item| item.unlock_level);
    let payback = |def: &ItemDef| def.price as f32 / (net_per_tile(def, 0.7) * tiles(def));
    for pair in machines.windows(2) {
        if pair[1].unlock_level > pair[0].unlock_level {
            assert!(
                payback(pair[1]) > payback(pair[0]),
                "{} pays back sooner than {}",
                pair[1].id,
                pair[0].id
            );
        }
    }
}

#[test]
fn food_earns_less_for_each_tile_than_the_machines_of_its_level() {
    let catalog = common::catalog();
    for food in catalog.items.iter().filter(|item| item.category == "food") {
        if food.revenue_per_use == 0 {
            continue;
        }
        let least = catalog
            .items
            .iter()
            .filter(|item| item.category == "arcade" && item.unlock_level >= food.unlock_level)
            .map(|item| net_per_tile(item, 0.7))
            .fold(f32::MAX, f32::min);
        assert!(
            net_per_tile(food, 1.0) < least,
            "{} earns {:.0} a tile in full use, and a machine of its level earns {least:.0}",
            food.id,
            net_per_tile(food, 1.0)
        );
        assert!(food.gives_food >= 25.0);
    }
}

#[test]
fn the_first_machine_level_is_in_reach_at_once_and_the_first_guest_pays_within_15_seconds() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    assert_eq!(arcade.cash, 1000);
    let place = Command::Place {
        item: "cabinet_retro".into(),
        at: Tile::new(12, 11),
        rotation: Rotation::new(0),
    };
    arcade.apply(&rules.catalog, &rules.tuning, place).unwrap();
    assert_eq!(arcade.cash, 850);
    assert_eq!(arcade.upgrade_price(&rules.catalog, 1), Some(75));
    arcade
        .manage(&rules.catalog, &rules.tuning, &rules.perks, Order::UpgradeMachine { id: 1 })
        .unwrap();
    assert_eq!(arcade.cash, 775);
    assert_eq!(arcade.price_of(&rules.catalog, &rules.perks, 1), 13);

    let mut dice = Lcg(3);
    let mut paid_at = None;
    let mut earned_in_a_minute = 0;
    for tick in 1..=60 * u64::from(HZ) {
        let clock = Clock { tick, hz: HZ };
        let events =
            arcade.step(&rules.catalog, &rules.tuning, &rules.perks, &rules.combos, clock, &mut dice);
        for event in events {
            if let Event::Paid { amount, .. } = event {
                paid_at.get_or_insert(tick / u64::from(HZ));
                earned_in_a_minute += amount;
            }
        }
    }
    assert!(
        paid_at.is_some_and(|seconds| seconds <= 15),
        "the first guest paid after {paid_at:?} seconds"
    );
    assert!(
        earned_in_a_minute >= 75,
        "the cabinet took ${earned_in_a_minute} in its first minute, and its level cost $75"
    );
}

#[test]
fn land_costs_a_little_more_for_each_tile_and_the_first_tile_costs_60() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    assert_eq!(arcade.land_price(&rules.tuning), 60);
    assert_eq!(arcade.land_batch_price(&rules.tuning, 3), 60 + 61 + 61);
    arcade.cash = 100_000_000;
    let all = Command::BuyLandRect {
        from: Tile::new(0, 0),
        to: Tile::new(23, 23),
    };
    let cash = arcade.cash;
    arcade.apply(&rules.catalog, &rules.tuning, all).unwrap();
    let paid = cash - arcade.cash;
    assert_eq!(arcade.plot.owned_count(), 576);
    assert!(
        (1_300_000..1_600_000).contains(&paid),
        "the whole plot costs ${paid}"
    );
    let last = (60.0 * 1.012_f64.powi(475)).round() as i64;
    assert!((arcade.land_price(&rules.tuning) - last * 1012 / 1000).abs() <= last / 100);
}

/// The fullest legal arcade: every tile has floor, items of every kind stand wherever the rules
/// allow until the plot holds no more, and every counter in the save is as long as it gets.
#[test]
fn the_fullest_legal_arcade_saves_in_less_than_15_000_bytes_and_loads_back_the_same() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    arcade.level = rules.tuning.max_level;
    arcade.cash = 900_000_000_000;
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::ExpandFloor {
                from: Tile::new(0, 0),
                to: Tile::new(23, 23),
                style: "neon_grid".into(),
            },
        )
        .unwrap();
    for y in (0..24).step_by(2) {
        arcade
            .apply(
                &rules.catalog,
                &rules.tuning,
                Command::BuildFloor {
                    from: Tile::new(0, y),
                    to: Tile::new(23, y),
                    style: "carpet_confetti".into(),
                },
            )
            .unwrap();
    }
    for edge in [Edge::new(5, 5, Side::West), Edge::new(5, 6, Side::West), Edge::new(9, 20, Side::North)] {
        arcade
            .apply(&rules.catalog, &rules.tuning, Command::SetInteriorWall { edge, present: true })
            .unwrap();
    }
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::SetDoor {
                edge: Edge::new(0, 10, Side::West),
                open: true,
            },
        )
        .unwrap();
    arcade
        .apply(&rules.catalog, &rules.tuning, Command::SetWallStyle { style: "neon".into() })
        .unwrap();

    // Every item of the catalogue in turn, at the first tile and rotation that the rules allow.
    let most = rules.tuning.max_items as usize;
    let mut next = 0;
    let mut refused = None;
    'fill: for tile in arcade.plot.tiles().collect::<Vec<_>>() {
        'tile: for attempt in 0..rules.catalog.items.len() {
            let def = &rules.catalog.items[(next + attempt) % rules.catalog.items.len()];
            for turns in 0..4 {
                let place = Command::Place {
                    item: def.id.clone(),
                    at: tile,
                    rotation: Rotation::new((tile.x as u8 + turns) % 4),
                };
                match arcade.apply(&rules.catalog, &rules.tuning, place) {
                    Ok(()) => {
                        next = (next + attempt + 1) % rules.catalog.items.len();
                        break 'tile;
                    }
                    Err(Refusal::TooManyItems { most }) => {
                        refused = Some(most);
                        break 'fill;
                    }
                    Err(_) => {}
                }
            }
        }
    }
    assert_eq!(arcade.objects.len(), most, "the plot is full");
    assert_eq!(refused, Some(most as u32), "one item more is refused");
    let kinds: std::collections::BTreeSet<&str> =
        arcade.objects.iter().map(|placed| placed.item.as_str()).collect();
    let missing: Vec<&str> = rules
        .catalog
        .items
        .iter()
        .map(|item| item.id.as_str())
        .filter(|id| !kinds.contains(id))
        .collect();
    assert_eq!(missing, Vec::<&str>::new(), "every item of the catalogue stands");

    // The longest numbers that a save writes for each item, with ids from a long game.
    let mut worst = arcade_empire_logic::objects::Objects::default();
    for placed in arcade.objects.iter() {
        worst.restore(
            Some(Placed {
                id: placed.id + 987_000,
                condition: 0.123,
                uses: u32::MAX,
                earned: i64::MAX,
                price_step: -2,
                level: MAX_LEVEL,
                ..placed.clone()
            }),
            0,
        );
    }
    arcade.objects = worst;
    arcade.perks = rules
        .perks
        .perks
        .iter()
        .map(|perk| Owned {
            id: perk.id.clone(),
            level: perk.max_level,
        })
        .collect();
    arcade.cash = 987_654_321_987;
    arcade.xp = 123_456.79;
    arcade.goal_step = goals::GOALS.len() as u32;
    arcade.crowd.satisfaction = 71.333_336;
    arcade.crowd.served = u32::MAX;
    arcade.jackpots = u32::MAX;
    arcade.tickets_redeemed = u32::MAX;
    arcade.vips_served = u32::MAX;
    arcade.quick_fixes = u32::MAX;
    arcade.hype.fevers_triggered = u32::MAX;
    arcade.hype.charge = 99.0;
    arcade.golden_tokens = u32::MAX;
    arcade.franchise_stars = 9_999;
    arcade.stars_awarded = 9_999;
    arcade.location = 9_999;
    arcade.discovered_combos.0 = rules.combos.combos.iter().map(|combo| combo.id.clone()).collect();
    arcade.cosmetics = (0..12).map(|n| format!("cosmetic_with_a_long_name_{n:02}")).collect();
    arcade.equipped = "cosmetic_with_a_long_name_11".into();
    arcade.ledger.lifetime_earned = 9_876_543_210_987_654;
    arcade.ledger.base_income_per_minute = 987_654_321;
    arcade.ledger.entitlements = (0..12).map(|n| format!("entitlement.with.a.long.id.{n:02}")).collect();
    arcade.ledger.add_boost(INCOME_2X, u32::MAX);
    arcade.ledger.add_boost("another_boost_kind", u32::MAX);

    let text = save::encode(&arcade, 1_795_996_112_395.0);
    println!(
        "{{\"fullest_arcade_save_bytes\":{},\"items\":{},\"floor_tiles\":{}}}",
        text.len(),
        arcade.objects.len(),
        arcade.plot.floor_count()
    );
    assert!(text.len() < 15_000, "{} bytes", text.len());

    let back = save::restore(&save::decode(&text).unwrap(), &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), most, "every item fits again");
    assert_eq!(back.perks, arcade.perks);
    assert_eq!(back.discovered_combos, arcade.discovered_combos);
    assert_eq!(
        save::encode(&back, 1_795_996_112_395.0),
        text,
        "the save of the loaded arcade is the same text"
    );
    for (now, before) in back.objects.iter().zip(arcade.objects.iter()) {
        assert_eq!(
            (now.id, &now.item, now.at, now.rotation, now.level, now.price_step),
            (before.id, &before.item, before.at, before.rotation, before.level, before.price_step)
        );
        assert_eq!(now.condition, 0.123);
        assert_eq!(
            (i64::from(now.uses), now.earned),
            (save::MAX_SAVED_USES, save::MAX_SAVED_EARNED),
            "a save caps the two counters that grow without end"
        );
    }
}
