//! The economy as a player meets it: two bots play sixty minutes each through
//! `Arcade::apply` and `Arcade::manage`, and the tables are checked for the order that the
//! balance promises. The last tests build the fullest legal arcade and measure its save.
//!
//! Run `cargo test --test economy -- --nocapture` to read the bots' summaries.
//! For a whole tour, run from .shells after test-rust:
//! `TOUR_STYLE=average TOUR_SEED=11 cargo test -p arcade-empire-logic --locked --test economy full_career_pacing -- --ignored --nocapture`.
mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::catalog::{Behavior, ItemDef};
use arcade_empire_logic::empire::{Portfolio, DISTRICTS};
use arcade_empire_logic::goals::{self, Board, Contract, Metric};
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::ledger::INCOME_2X;
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::objects::{Placed, MACHINE_LEVELS, MAX_LEVEL};
use arcade_empire_logic::perks::Owned;
use arcade_empire_logic::save;
use arcade_empire_logic::sim::{Clock, Dice, Event};
use arcade_empire_logic::tour::{house_combo, ALL, HOUSE, SPOTLIGHT, STAGES};
use arcade_empire_logic::Arcade;
use common::{Lcg, Rules};
use exact_game::Data;
use std::collections::BTreeMap;

const HZ: u32 = 60;
const MINUTES: u64 = 60;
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
    /// The base income rate after every fifth minute.
    base_rate_at_5_minute_marks: Vec<i64>,
    /// Every dollar earned so far, after the same minutes.
    lifetime_at_5_minute_marks: Vec<i64>,
    /// Seconds until a franchise opened: level 10 and $150,000 earned. Zero when it did not.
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
    /// The contracts claimed after minutes 5, 10, 20, 30, 45 and 60.
    goals_claimed_at_marks: Vec<u32>,
    /// The rank of each lane at the end.
    goal_ranks: Vec<u32>,
    /// The most contracts that one look claimed.
    most_claims_in_one_look: u32,
    /// Upkeep and wages paid, and what guests paid for plays, food and prizes.
    running_costs: i64,
    takings: i64,
    early_pops: u32,
    golden_tokens: u32,
    combos: Vec<String>,
    fevers: u32,
    fever_earned: i64,
    jackpots: u32,
    tickets_redeemed: u32,
    vips_served: u32,
    served: u32,
    satisfaction: u32,
    /// The most guests that held a place at once, and the most people that walked at once
    /// with the guests on the pavement who have left.
    most_walkers: u32,
    most_people_in_sight: u32,
    /// The longest time without a paid play, after the first minute.
    longest_quiet_seconds: u32,
    stars_available: u32,
    save_bytes: u32,
    /// The save as the host keeps it: a JSON string with its quotes and escapes.
    save_persisted_bytes: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// Looks every second, collects every jackpot and buys what pays back fastest.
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

/// The first lot's far corner. The bots' places are written as steps from it.
const LOT: Tile = Arcade::START_LAND.0;

fn at(dx: i32, dy: i32) -> Tile {
    LOT.offset(dx, dy)
}

/// Where the bots put machines: (step x, step y, quarter turns) from the lot's far corner. The
/// door's column stays free, so that every aisle reaches the entrance.
fn machine_slots() -> Vec<(i32, i32, u8)> {
    let mut slots = vec![(6, 2, 0), (7, 2, 0), (4, 5, 2)];
    for (y, turns) in [(2, 0), (5, 2), (6, 0)] {
        for x in [1, 0, 8, 9] {
            slots.push((x, y, turns));
        }
    }
    for x in [2, 3, 4, 6, 7, 1, 8, 0, 9] {
        slots.push((x, 0, 0));
    }
    for x in [10, 11, 12, 13, -1, -2, -3, -4] {
        for (y, turns) in [(2, 0), (5, 2), (6, 0), (0, 0)] {
            slots.push((x, y, turns));
        }
    }
    slots
}

/// The parts of the plot that the bots lay floor on, in order. The first three are on the land
/// that a new arcade owns, and the last two need more land.
const WINGS: [((i32, i32), (i32, i32)); 5] = [
    ((0, 2), (1, 7)),
    ((8, 2), (9, 7)),
    ((0, 0), (9, 1)),
    ((10, 0), (13, 7)),
    ((-4, 0), (-1, 7)),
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
                at: at(x, y),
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
                .can_place(&self.rules.catalog, item, at(x, y), Rotation::new(turns), None)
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
                .can_place(&self.rules.catalog, "cabinet_retro", at(x, y), Rotation::new(turns), None)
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
            let (from, to) = (at(from.0, from.1), at(to.0, to.1));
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

    /// The items of the planned combos and what the first guests need. Returns whether the bot
    /// did one.
    fn follow_the_plan(&mut self) -> bool {
        let level = self.arcade.level;
        // Three retro cabinets in a row: the first machines and the first combo.
        for x in [2, 3, 4] {
            if self.arcade.objects.covering(&self.rules.catalog, at(x, 2)).is_none() {
                return self.buy("cabinet_retro", x, 2, 0);
            }
        }
        let wants = |bot: &Bot, item: &str| bot.has(item) == 0 && bot.item(item).unlock_level <= level;
        if wants(self, "vending_soda") {
            return self.buy("vending_soda", 6, 5, 2);
        }
        if self.has("plant_palm") < 2 {
            let x = if self.has("plant_palm") == 0 { 7 } else { 4 };
            return self.buy("plant_palm", x, 6, 0);
        }
        if wants(self, "prize_counter") {
            return self.buy("prize_counter", 2, 6, 0);
        }
        if wants(self, "vending_snack") && self.arcade.cash > 800 {
            return self.buy("vending_snack", 7, 5, 2);
        }
        if wants(self, "bench") && self.has("vending_snack") > 0 {
            return self.buy("bench", 6, 6, 0);
        }
        if self.has("claw_plush") < 2 && level >= 2 && self.arcade.cash > 600 {
            let x = if self.has("claw_plush") == 0 { 2 } else { 3 };
            return self.buy("claw_plush", x, 5, 2);
        }
        if wants(self, "plush_shelf") && self.has("claw_plush") == 2 && self.arcade.cash > 1500 {
            return self.arcade.plot.has_floor(at(1, 6)) && self.buy("plush_shelf", 1, 6, 0);
        }
        false
    }

    /// The cheapest machine that fits a free slot, or the machine with the cheapest next level.
    fn cheapest_machine(&self) -> Option<String> {
        let mut offers: Vec<(i64, String)> = self
            .rules
            .catalog
            .items
            .iter()
            .filter(|def| {
                def.footprint == [1, 1]
                    && def.behavior() == Some(Behavior::TimedAttraction)
                    && def.unlock_level <= self.arcade.level
            })
            .map(|def| (self.arcade.item_price(def), def.id.clone()))
            .collect();
        offers.sort();
        offers.into_iter().next().map(|(_, id)| id)
    }

    /// The machines that can get a level, with the price of the level.
    fn level_offers(&self) -> Vec<(i64, u32, u8)> {
        self.machines()
            .iter()
            .filter_map(|placed| {
                let price = self.arcade.upgrade_price(&self.rules.catalog, placed.id)?;
                Some((price, placed.id, placed.level))
            })
            .collect()
    }

    /// What the active contracts ask for, when the bot can buy or do it. Returns whether it did.
    fn follow_the_goal(&mut self) -> bool {
        for lane in 0..goals::LANES {
            let rules = &self.rules;
            let progress = goals::progress(&self.arcade, &rules.catalog, &rules.perks, lane);
            let Some((done, target)) = progress else {
                continue;
            };
            if done >= target {
                continue;
            }
            let rank = self.arcade.board.lane(lane).rank;
            let did = match goals::def(lane, rank).unwrap().metric {
                Metric::Machines => self
                    .cheapest_machine()
                    .is_some_and(|item| self.buy_machine(&item)),
                Metric::FoodItems => self.buy_machine("vending_soda"),
                Metric::DecorItems => self.buy_machine("plant_palm"),
                Metric::FloorTiles => self.expand(),
                Metric::MachineLevels => {
                    let mut offers = self.level_offers();
                    offers.sort();
                    offers.first().copied().is_some_and(|(_, id, _)| self.upgrade(id))
                }
                Metric::MaxedMachines => {
                    // The machine nearest to the top, then the cheapest.
                    let mut offers = self.level_offers();
                    offers.sort_by_key(|(price, _, level)| (std::cmp::Reverse(*level), *price));
                    offers.first().copied().is_some_and(|(_, id, _)| self.upgrade(id))
                }
                Metric::Staff => ["host", "cleaner", "cashier", "manager"]
                    .into_iter()
                    .any(|perk| self.hire(perk)),
                Metric::EarlyPops => {
                    let pop = self.arcade.pops.first().map(|pop| pop.id);
                    pop.is_some_and(|id| self.order(Order::CollectPop { id }).is_ok())
                }
                _ => false,
            };
            if did {
                return true;
            }
        }
        false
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
        offers.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let cash = self.arcade.cash;
        let pick = match self.style {
            // The best offer, or the best one in reach when the best is far away.
            Style::Optimal => offers
                .first()
                .filter(|best| best.1 <= cash)
                .or_else(|| {
                    let far = offers.first().is_some_and(|best| best.1 > cash.saturating_mul(3));
                    offers.iter().find(|offer| far && offer.1 <= cash)
                })
                .cloned(),
            // Something in reach, chosen without much thought, with a fifth of the cash kept.
            Style::Average => {
                let budget = i128::from(cash) * 4;
                let reach: Vec<_> = offers.iter()
                    .filter(|offer| i128::from(offer.1) * 5 <= budget)
                    .collect();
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
        let mut claims = 0;
        for lane in 0..goals::LANES {
            let others: Vec<_> = (0..goals::LANES)
                .filter(|other| *other != lane)
                .map(|other| self.arcade.board.lane(other))
                .collect();
            if self.order(Order::ClaimGoal { lane: lane as u32 }).is_err() {
                continue;
            }
            claims += 1;
            self.summary.goals_claimed += 1;
            // A new contract starts from nothing, and a claim leaves the other lanes alone.
            let rules = &self.rules;
            if let Some((done, _)) = goals::progress(&self.arcade, &rules.catalog, &rules.perks, lane)
            {
                assert_eq!(done, 0, "lane {lane}: a contract had progress when it became active");
            }
            let after: Vec<_> = (0..goals::LANES)
                .filter(|other| *other != lane)
                .map(|other| self.arcade.board.lane(other))
                .collect();
            assert_eq!(others, after, "a claim in lane {lane} changed another lane");
        }
        self.summary.most_claims_in_one_look = self.summary.most_claims_in_one_look.max(claims);
        let pops: Vec<u32> = self.arcade.pops.iter().map(|pop| pop.id).collect();
        match self.style {
            Style::Optimal => {
                for id in pops {
                    self.order(Order::CollectPop { id }).unwrap();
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
        let walkers = self.arcade.guests_here() as u32;
        self.summary.most_walkers = self.summary.most_walkers.max(walkers);
        let people = self.arcade.crowd.customers.len() as u32;
        self.summary.most_people_in_sight = self.summary.most_people_in_sight.max(people);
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
            self.summary.running_costs += ledger.last_operating_expense;
            let minute = self.tick / (60 * u64::from(HZ));
            if [5, 10, 20, 30, 45, 60].contains(&minute) {
                self.summary.goals_claimed_at_marks.push(self.summary.goals_claimed);
            }
            if minute % 5 == 0 {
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
            served: arcade.crowd.served,
            satisfaction: arcade.crowd.satisfaction.round() as u32,
            stars_available: arcade.stars_available(),
            goal_ranks: (0..goals::LANES).map(|lane| arcade.board.lane(lane).rank).collect(),
            takings: arcade.ledger.lifetime_takings,
            early_pops: arcade.early_pops,
            save_bytes: text.len() as u32,
            save_persisted_bytes: persisted_json_bytes(&text) as u32,
            ..self.summary
        };
        (summary, text)
    }
}

/// The bytes that a save takes in the host's string: the text, its two quotes, and one more for
/// each quote and backslash.
fn persisted_json_bytes(text: &str) -> usize {
    text.len() + 2 + text.bytes().filter(|&b| b == b'"' || b == b'\\').count()
}

/// What every sixty-minute game must show, whoever plays it.
fn check(summary: &Summary) {
    let who = &summary.bot;
    assert!(
        (0.0..=30.0).contains(&summary.first_upgrade_seconds),
        "{who}: the first upgrade came after {} seconds",
        summary.first_upgrade_seconds
    );
    assert!(summary.level >= 10, "{who}: level {} after 60 minutes", summary.level);
    let levels = &summary.level_seconds;
    assert!(
        levels.windows(2).all(|pair| pair[0] <= pair[1]),
        "{who}: the levels are out of order: {levels:?}"
    );
    assert!(
        levels[0] < levels[1] && levels[1] < levels[3],
        "{who}: levels 2, 3 and 5 did not come one after the other: {levels:?}"
    );
    assert!(levels[0] <= 150, "{who}: level 2 after {} seconds", levels[0]);
    assert!(levels[1] <= 300, "{who}: level 3 after {} seconds", levels[1]);
    assert!(levels[3] <= 900, "{who}: level 5 after {} seconds", levels[3]);
    assert!(!summary.combos.is_empty(), "{who}: no combo was found");
    assert!(summary.fevers >= 1, "{who}: no Fever");
    assert!(summary.tickets_redeemed >= 1, "{who}: no tickets were redeemed");
    assert!(summary.staff >= 1, "{who}: no staff were hired");
    assert!(summary.machine_levels_bought >= 1, "{who}: no machine got a level");
    // The board keeps pace with the game: contracts come all through the hour, a few at a time.
    let marks = &summary.goals_claimed_at_marks;
    assert_eq!(marks.len(), 6);
    assert!(marks[0] >= 5, "{who}: {} contracts in 5 minutes", marks[0]);
    assert!(marks[3] >= 24, "{who}: {} contracts in 30 minutes", marks[3]);
    assert!(marks[5] >= 36, "{who}: {} contracts in 60 minutes", marks[5]);
    assert!(marks[1] <= 24, "{who}: {} contracts in the first 10 minutes", marks[1]);
    assert!(
        summary.most_claims_in_one_look <= goals::LANES as u32,
        "{who}: {} claims at one look",
        summary.most_claims_in_one_look
    );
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
    let late: i64 = summary.net_per_minute[55..].iter().sum();
    assert!(
        late > 3 * early,
        "{who}: the arcade earns ${late} in five late minutes and ${early} in five early ones"
    );
    // Running the arcade costs money that the player notices.
    let share = summary.running_costs as f64 / summary.takings.max(1) as f64;
    assert!(
        (0.05..=0.30).contains(&share),
        "{who}: upkeep and wages are {:.1} percent of the takings",
        share * 100.0
    );
    assert!(summary.most_walkers <= 48);
    assert!(
        summary.most_people_in_sight <= 72,
        "{who}: {} people walked at once",
        summary.most_people_in_sight
    );
    assert!(summary.satisfaction >= 50, "{who}: happiness {}", summary.satisfaction);
    assert!(summary.save_persisted_bytes < 15_500);
}

#[test]
fn an_optimal_player_and_an_average_player_both_grow_for_sixty_minutes() {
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
    // The pace of a first session: a franchise needs level 10 and $150,000. A player who pays
    // attention opens it in about 30 minutes, and an average player before the hour is out.
    let open = optimal.franchise_open_seconds;
    assert!(
        (24 * 60..=36 * 60).contains(&open),
        "optimal: the franchise opened after {open} seconds"
    );
    assert!(open < average.franchise_open_seconds);
    let open = average.franchise_open_seconds;
    assert!(
        (30 * 60..=45 * 60).contains(&open),
        "average: the franchise opened after {open} seconds"
    );

    // The same seed and the same player give the same game, byte for byte.
    let (again, again_save) = Bot::new(Style::Optimal, 11).play();
    assert_eq!(again, optimal);
    assert_eq!(again_save, optimal_save);
    let (again, again_save) = Bot::new(Style::Average, 11).play();
    assert_eq!(again, average);
    assert_eq!(again_save, average_save);
    let (other, other_save) = Bot::new(Style::Average, 12).play();
    assert_ne!(other_save, average_save, "another seed gives another game");
    println!("{}", exact_game::json::to_string(&other).unwrap());
    check(&other);
}

impl Bot {
    /// Prefer a spotlight when at least a quarter of recent sales are already
    /// on its games. With no sales yet, judge by the floor instead.
    fn tour_route(&self, focus: &str) -> u32 {
        let mut sales = 0;
        let mut featured = 0;
        let mut matches = 0;
        let machines = self.machines();
        for machine in &machines {
            let count = self.arcade.insights.performance(machine.id).uses;
            sales += count;
            if self.item(&machine.item).answers(focus) {
                matches += 1;
                featured += count;
            }
        }
        let draws_crowds = if sales > 0 {
            featured * 4 >= sales
        } else {
            matches > 0 && matches * 4 >= machines.len()
        };
        if draws_crowds {
            SPOTLIGHT
        } else {
            HOUSE
        }
    }

    /// Build a missing festival combo one purchase per look. Each show gets
    /// a row north of the original lot with room for a large game and aisles.
    fn prepare_house(&mut self, stage: u32) -> bool {
        let location = self.arcade.location;
        let Some(id) = house_combo(location, stage) else { return true };
        if self.arcade.combos.is_active(id) {
            return true;
        }
        let row = (0..=stage).filter(|&i| house_combo(location, i).is_some()).count() as i32;
        let y = -3 * row;
        let command = if !self.arcade.plot.has_floor(at(2, y)) {
            Command::ExpandFloor {
                from: at(2, y),
                to: at(8, -1),
                style: Arcade::START_FLOOR.into(),
            }
        } else {
            let catalog = &self.rules.catalog;
            let slots = [5, 4, 7, 3].map(|x| at(x, y));
            let (index, need) = self
                .rules
                .combos
                .get(id)
                .unwrap()
                .needs
                .iter()
                .flat_map(|need| std::iter::repeat_n(need, need.count as usize))
                .enumerate()
                .find(|(i, _)| self.arcade.objects.covering(catalog, slots[*i]).is_none())
                .unwrap_or_else(|| panic!("completed row did not activate {id}"));
            let def = catalog
                .items
                .iter()
                .filter(|def| {
                    need.met_by(def)
                        && (index == 0 || def.footprint == [1, 1])
                        && def.interaction_offsets.iter().all(|pos| pos[1] > 0)
                })
                .min_by_key(|def| self.arcade.item_price(def))
                .unwrap_or_else(|| panic!("no matching item for {id} slot {index}"));
            Command::Place { item: def.id.clone(), at: slots[index], rotation: Rotation::new(0) }
        };
        match self.apply(command) {
            Ok(()) | Err(Refusal::CannotAfford { .. }) => false,
            Err(reason) => panic!("failed to build {id}: {reason:?}"),
        }
    }

    /// Change one price per look. A spotlight runs a one-step discount on its
    /// featured machines. Between spotlights, gradually restore list prices.
    fn tour_price(&mut self, focus: Option<&str>) {
        let change = self.machines().into_iter().find_map(|machine| {
            let featured = focus.is_some_and(|tag| self.item(&machine.item).answers(tag));
            let wanted = if featured { -1 } else { 0 };
            (machine.price_step != wanted)
                .then_some(Order::StepPrice { id: machine.id, up: machine.price_step < wanted })
        });
        if let Some(order) = change {
            self.order(order).unwrap();
        }
    }

    fn tour_hits(&self, focus: &str) -> u32 {
        self.machines()
            .into_iter()
            .filter(|machine| self.item(&machine.item).answers(focus))
            .map(|machine| machine.uses)
            .sum()
    }

    /// Run from opening day to the district honor. Every second uses the same
    /// simulation and ordinary purchases as the one-hour test.
    fn tour_district(&mut self, name: &str) {
        let look = if self.style == Style::Optimal { 1 } else { 15 };
        let mut previous = 0;
        let mut booked = 0;
        let mut initial_hits = 0;
        let mut focus = String::new();
        let mut level_cap = 0;
        let mut preparing = false;
        let mut spotlights = 0;
        let mut combo_shows = 0;
        let mut switches = 0;
        for second in 1..=6 * 3600u32 {
            for _ in 0..HZ {
                self.step();
            }
            if self.arcade.level == self.rules.tuning.max_level && level_cap == 0 {
                level_cap = second;
            }
            if second % look != 0 {
                continue;
            }
            let hud = self.arcade.tour.hud(self.arcade.location, self.arcade.level);
            let stage = self.arcade.tour.stage;
            let route = self.arcade.tour.route;
            // A ten-minute sample predicts more than 18 minutes. Switch
            // once, accepting that the house has its own score.
            let switch = route == SPOTLIGHT
                && second - booked == 10 * 60
                && u64::from(hud.points) * 18 < u64::from(hud.target) * 10;
            if hud.ready {
                let hits = self.tour_hits(&focus) - initial_hits;
                if route == SPOTLIGHT {
                    assert!(hits > 0, "{name} spotlight credited without a {focus} play");
                    spotlights += 1;
                } else if let Some(id) = house_combo(self.arcade.location, stage) {
                    assert!(self.arcade.combos.is_active(id), "{name} house missing {id}");
                    combo_shows += 1;
                }
                println!(
                    "{name} #{} {} LV{} route={route} {} hits={hits} pts={}/{} wait={}s play={}s venue={}s",
                    stage + 1, hud.name, self.arcade.level, focus, hud.points, hud.target,
                    booked - previous, second - booked, second
                );
                self.order(Order::ClaimTour).unwrap();
                assert_eq!(self.arcade.tour.stage, stage + 1);
                preparing = false;
                previous = second;
                if self.arcade.tour.stage == STAGES {
                    println!(
                        "{name} won {spotlights} Spotlight, {} House ({combo_shows} combos), {switches} switches",
                        STAGES - spotlights
                    );
                    println!(
                        "{name} complete in {:.1}m, level cap {:.1}m, {} contracts, {} guests, ${} lifetime",
                        second as f64 / 60.0, level_cap as f64 / 60.0, self.summary.goals_claimed,
                        self.arcade.crowd.served, self.arcade.ledger.lifetime_earned
                    );
                    return;
                }
            } else if preparing || switch || (route == 0 && hud.open) {
                let choice = if preparing || switch { HOUSE } else { self.tour_route(&hud.focus) };
                preparing = choice == HOUSE && !self.prepare_house(stage);
                if preparing {
                    continue;
                }
                self.order(Order::BookTour { route: choice }).unwrap();
                if route == 0 {
                    focus = hud.focus;
                    initial_hits = self.tour_hits(&focus);
                    booked = second;
                } else {
                    switches += 1;
                    println!(
                        "{name} #{} switching to house at {}/{}",
                        stage + 1,
                        hud.points,
                        hud.target
                    );
                }
            } else {
                self.tour_price((route == SPOTLIGHT).then_some(focus.as_str()));
            }
        }
        let hud = self.arcade.tour.hud(self.arcade.location, self.arcade.level);
        panic!(
            "{name} stuck at LV{} on {} ({}/{}) after six hours",
            self.arcade.level, hud.name, hud.points, hud.target
        );
    }
}

#[test]
#[ignore = "simulates a complete career at 60 Hz"]
fn full_career_pacing() {
    let style = match std::env::var("TOUR_STYLE").as_deref().unwrap_or("average") {
        "average" => Style::Average,
        "optimal" => Style::Optimal,
        _ => panic!("TOUR_STYLE must be average or optimal"),
    };
    let seed =
        std::env::var("TOUR_SEED").map_or(11, |s| s.parse().expect("TOUR_SEED must be a u32"));
    let mut portfolio = Portfolio::default();
    let mut bot = Bot::new(style, seed);
    println!("Tour {} seed {seed}", bot.summary.bot);
    for (slot, &(name, _, _)) in DISTRICTS.iter().enumerate() {
        if slot > 0 {
            let rules = &bot.rules;
            let now = bot.tick as f64 * 1000.0 / f64::from(HZ);
            portfolio
                .travel(
                    &mut bot.arcade,
                    slot,
                    true,
                    now,
                    &rules.catalog,
                    &rules.tuning,
                    &rules.perks,
                )
                .unwrap();
            // Carry the real branch, clock and RNG streams. Reset the local
            // counters and guest tracking since this is a fresh opening.
            bot = Bot {
                arcade: bot.arcade,
                tick: bot.tick,
                last_paid_tick: bot.tick,
                dice: bot.dice,
                whim: bot.whim,
                ..Bot::new(style, seed)
            };
        }
        assert_eq!(bot.arcade.location as usize, slot);
        assert_eq!(bot.arcade.tour.stage, 0);
        bot.tour_district(name);
        assert_eq!(bot.arcade.tour.honors, (1 << (slot + 1)) - 1);
    }
    assert_eq!(bot.arcade.tour.honors, ALL);
    println!("Tour {} seed {seed} complete in {:.2}h", bot.summary.bot, bot.seconds() / 3600.0);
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
    assert_eq!(machines.len(), 22);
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
            (3.0..=150.0).contains(&payback),
            "{} pays back in {payback:.1} minutes",
            machine.id
        );
        // Upkeep is a cost that counts: about 15 percent of what the machine takes in full use.
        let full = 60.0 / machine.duration_seconds
            * machine.revenue_per_use as f32
            * machine.capacity as f32;
        let share = machine.upkeep_per_minute as f32 / full;
        assert!(
            (0.07..=0.16).contains(&share),
            "{}: upkeep is {:.0} percent of full takings",
            machine.id,
            share * 100.0
        );
    }
    let retro = catalog.item("cabinet_retro").unwrap();
    assert_eq!((retro.price, retro.revenue_per_use), (200, 10));
    assert_eq!((retro.duration_seconds, retro.upkeep_per_minute), (6.0, 8));
    let payback = 200.0 / net_per_tile(retro, 0.7);
    assert!((3.0..=3.5).contains(&payback), "the first cabinet pays back in {payback:.2} minutes");
}

#[test]
fn upgraded_cabinets_keep_their_running_cost_share_and_increase_net_at_half_use() {
    let catalog = common::catalog();
    for def in catalog.items.iter().filter(|d| d.behavior() == Some(Behavior::TimedAttraction)) {
        let mut previous = 0.0;
        let gross = 60.0 / def.duration_seconds * def.revenue_per_use as f32 * def.capacity as f32;
        let share = def.upkeep_per_minute as f32 / gross;
        for level in MACHINE_LEVELS {
            let capacity = gross * level.pay * level.speed;
            let cost = level.upkeep_per_minute(def) as f32;
            assert!((cost - capacity * share).abs() <= 0.501, "{} upkeep", def.id);
            let net = capacity * 0.5 - cost;
            assert!(net > previous, "{} net {net} vs {previous}", def.id);
            previous = net;
        }
    }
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
fn the_start_cash_buys_one_cabinet_and_its_first_level_and_the_first_guest_pays_within_20_seconds() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    assert_eq!(arcade.cash, 600);
    let place = Command::Place {
        item: "cabinet_retro".into(),
        at: at(5, 4),
        rotation: Rotation::new(0),
    };
    arcade.apply(&rules.catalog, &rules.tuning, place).unwrap();
    assert_eq!(arcade.cash, 400);
    assert_eq!(arcade.upgrade_price(&rules.catalog, 1), Some(200));
    arcade
        .manage(&rules.catalog, &rules.tuning, &rules.perks, Order::UpgradeMachine { id: 1 })
        .unwrap();
    assert_eq!(arcade.cash, 200);
    assert_eq!(arcade.price_of(&rules.catalog, &rules.perks, 1), 13);
    assert_eq!(arcade.upgrade_price(&rules.catalog, 1), Some(400), "the next level is out of reach");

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
    println!("{{\"first_guest_paid_at_seconds\":{paid_at:?},\"first_minute_takings\":{earned_in_a_minute}}}");
    assert!(
        paid_at.is_some_and(|seconds| seconds <= 20),
        "the first guest paid after {paid_at:?} seconds"
    );
    assert!(
        earned_in_a_minute >= 50,
        "the cabinet took ${earned_in_a_minute} in its first minute"
    );
}

#[test]
fn land_costs_more_for_each_tile_and_the_whole_plot_stays_a_price_a_player_can_reach() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    assert_eq!(arcade.land_price(&rules.tuning), 120);
    assert_eq!(arcade.land_batch_price(&rules.tuning, 3), 120 + 122 + 124);
    let first_200 = arcade.land_batch_price(&rules.tuning, 200);
    assert!((87_000..89_500).contains(&first_200), "200 tiles cost ${first_200}");
    arcade.cash = 100_000_000;
    let last = Arcade::PLOT_SIZE - 1;
    let all = Command::BuyLandRect {
        from: Tile::new(0, 0),
        to: Tile::new(last, last),
    };
    let cash = arcade.cash;
    arcade.apply(&rules.catalog, &rules.tuning, all).unwrap();
    let paid = cash - arcade.cash;
    assert_eq!(arcade.plot.owned_count(), 48 * 48);
    println!("{{\"whole_plot_land_price\":{paid},\"tiles_bought\":{}}}", 48 * 48 - 100);
    assert!(
        (27_000_000..29_500_000).contains(&paid),
        "the whole plot costs ${paid}"
    );
    // The tile after the last one: 120 x (1 + 2204 / 100) ^ 1.8.
    let next = arcade.land_price(&rules.tuning);
    assert!((33_500..34_500).contains(&next), "the last tile costs ${next}");
}

/// The fullest arcade that the rules allow, with everything in its save as long as it gets: a
/// 48 by 48 checkerboard of two floors, which no run shortens, MAX_INTERIOR_WALLS (180) interior
/// walls, MAX_DOORS (32) doors, 400 items with the longest numbers, and every counter at its top.
fn fullest_arcade(rules: &Rules) -> Arcade {
    let size = Arcade::PLOT_SIZE;
    let mut arcade = Arcade::starter(&rules.tuning);
    arcade.level = rules.tuning.max_level;
    arcade.cash = 900_000_000_000;
    let all = (Tile::new(0, 0), Tile::new(size - 1, size - 1));
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::ExpandFloor {
                from: all.0,
                to: all.1,
                style: "neon_grid".into(),
            },
        )
        .unwrap();
    for tile in Tile::rectangle(all.0, all.1).filter(|tile| (tile.x + tile.y) % 2 == 0) {
        arcade.plot.set_floor(tile, Some("carpet_confetti"));
    }
    let max_walls = arcade_empire_logic::build::MAX_INTERIOR_WALLS as usize;
    let mut walls = 0;
    for y in (2..size - 2).step_by(2) {
        for x in (2..size - 2).step_by(3) {
            if walls < max_walls {
                let edge = Edge::new(x, y, if walls % 2 == 0 { Side::West } else { Side::North });
                let wall = Command::SetInteriorWall { edge, present: true };
                if arcade.apply(&rules.catalog, &rules.tuning, wall).is_ok() {
                    walls += 1;
                }
            }
        }
    }
    assert_eq!(walls, max_walls);
    let max_doors = arcade_empire_logic::build::MAX_DOORS as usize;
    for x in 1..size - 1 {
        if arcade.plot.door_count() >= max_doors {
            break;
        }
        let _ = arcade.apply(
            &rules.catalog,
            &rules.tuning,
            Command::SetDoor {
                edge: Edge::new(x, 0, Side::North),
                open: true,
            },
        );
    }
    assert_eq!(arcade.plot.door_count(), max_doors);
    arcade
        .apply(&rules.catalog, &rules.tuning, Command::SetWallStyle { style: "neon".into() })
        .unwrap();

    // Every item of the catalogue in turn, at the first tile and rotation that the rules allow.
    let most = rules.tuning.max_items as usize;
    assert_eq!(most, 400);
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
    assert_eq!(arcade.objects.len(), most, "the arcade holds as many items as the rules allow");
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
                uses: u32::MAX,
                earned: i64::MAX,
                price_step: 2,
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
    arcade.board = Board {
        lanes: vec![
            Contract {
                rank: goals::PER_LANE - 1,
                baseline: 9_007_199_254_740_991,
                banked: u32::MAX,
            };
            goals::LANES
        ],
        unsettled: false,
    };
    arcade.crowd.satisfaction = 71.333_336;
    arcade.crowd.served = u32::MAX;
    arcade.jackpots = u32::MAX;
    arcade.tickets_redeemed = u32::MAX;
    arcade.vips_served = u32::MAX;
    arcade.combo_plays = u32::MAX;
    arcade.early_pops = u32::MAX;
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
    arcade.ledger.lifetime_takings = 9_876_543_210_987_654;
    arcade.ledger.base_income_per_minute = 987_654_321;
    arcade.ledger.entitlements = (0..12).map(|n| format!("entitlement.with.a.long.id.{n:02}")).collect();
    arcade.ledger.add_boost(INCOME_2X, u32::MAX);
    arcade.ledger.add_boost("another_boost_kind", u32::MAX);
    arcade
}

#[test]
fn the_fullest_48_by_48_arcade_saves_in_16_000_persisted_bytes_and_loads_back_the_same() {
    let rules = common::rules();
    let arcade = fullest_arcade(&rules);
    let most = rules.tuning.max_items as usize;
    assert_eq!(arcade.plot.floor_count(), 48 * 48);

    let text = save::encode(&arcade, 1_795_996_112_395.0);
    let persisted = persisted_json_bytes(&text);
    println!(
        "{{\"fullest_arcade_save_bytes\":{},\"persisted_json_bytes\":{persisted},\"items\":{},\"floor_tiles\":{}}}",
        text.len(),
        arcade.objects.len(),
        arcade.plot.floor_count()
    );
    assert_eq!(persisted, save::persisted_bytes(&text));
    assert!(text.is_ascii(), "the host escapes nothing but quotes and backslashes");
    assert!(persisted <= save::MAX_PERSISTED_BYTES, "{persisted} bytes in the host's string");
    assert!(save::MAX_PERSISTED_BYTES < 16_384, "the host refuses a string of 16,384 bytes");

    let decoded = save::decode(&text).unwrap();
    assert_eq!(decoded.version, save::VERSION);
    let back = save::restore(&decoded, &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), most, "every item fits again");
    assert_eq!(back.objects.last_id(), arcade.objects.last_id());
    assert_eq!(back.perks, arcade.perks);
    assert_eq!(back.discovered_combos, arcade.discovered_combos);
    assert_eq!(back.board, arcade.board);
    assert_eq!(
        (back.combo_plays, back.early_pops, back.ledger.lifetime_takings),
        (u32::MAX, u32::MAX, 9_876_543_210_987_654)
    );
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
        assert_eq!(
            (i64::from(now.uses), now.earned),
            (save::MAX_SAVED_USES, save::MAX_SAVED_EARNED),
            "a save caps the two counters that grow without end"
        );
    }
}

#[test]
fn a_save_whose_item_ids_are_far_apart_numbers_the_items_again_to_fit() {
    let rules = common::rules();
    let mut arcade = fullest_arcade(&rules);
    // A very long game: 50,000 items were sold between each two that stand.
    let mut sparse = arcade_empire_logic::objects::Objects::default();
    for (index, placed) in arcade.objects.iter().enumerate() {
        sparse.restore(
            Some(Placed {
                id: 1_000_000 + index as u32 * 50_000,
                ..placed.clone()
            }),
            0,
        );
    }
    arcade.objects = sparse;
    let text = save::encode(&arcade, 1_795_996_112_395.0);
    let persisted = persisted_json_bytes(&text);
    println!("{{\"sparse_ids_persisted_json_bytes\":{persisted}}}");
    assert!(persisted <= save::MAX_PERSISTED_BYTES, "{persisted} bytes");
    let back = save::restore(&save::decode(&text).unwrap(), &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), 400);
    assert_eq!(back.objects.last_id(), 400);
    for (index, (now, before)) in back.objects.iter().zip(arcade.objects.iter()).enumerate() {
        assert_eq!(now.id, index as u32 + 1, "the items are numbered from 1");
        assert_eq!(
            (&now.item, now.at, now.rotation, now.level, now.price_step),
            (&before.item, before.at, before.rotation, before.level, before.price_step)
        );
    }
}
