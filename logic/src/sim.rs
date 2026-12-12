//! One tick of the arcade: customers arrive, choose, walk, play, pay and leave, the staff
//! work, and the money, the Hype and the experience follow.
use crate::arcade::{Arcade, Decor};
use crate::catalog::{Behavior, Catalog, ItemDef};
use crate::combos::{self, ComboState, Combos};
use crate::crowd::{
    Activity, Archetype, Customer, Emote, Pop, EMOTE_SECONDS, FIRST_GUEST, INTERESTS, LOOKS,
    MAX_WALKERS, VIP_LOOKS,
};
use crate::goals;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::hype::{HypeChange, FEVER_ARRIVALS, FEVER_PAY, FEVER_PLAY_TIME, FEVER_TICKETS};
use crate::ledger::LedgerReason;
use crate::objects::Placed;
use crate::path::Ground;
use crate::perks::{amount, total, wages, Effect, Perks};
use crate::plot::{Plot, Wall};
use crate::themes::Perk;
use crate::tuning::Tuning;
use exact_game::math;

/// A source of random numbers from 0 up to, but not including, 1.
pub trait Dice {
    fn roll(&mut self) -> f32;
}

impl<F: FnMut() -> f32> Dice for F {
    fn roll(&mut self) -> f32 {
        self()
    }
}

/// The tick being simulated and the number of ticks in a second.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub tick: u64,
    pub hz: u32,
}

impl Clock {
    pub(crate) fn after(&self, seconds: f32) -> u64 {
        self.tick + (seconds * self.hz as f32).round().max(1.0) as u64
    }
}

/// Something the player should hear about.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    LevelUp {
        level: u32,
    },
    Paid {
        object: u32,
        tile: Tile,
        amount: i64,
    },
    FeverStart,
    /// A Fever ended. `earned` is what the arcade took during it.
    FeverEnd {
        earned: i64,
    },
    /// The player built a combo for the first time.
    ComboFound {
        id: String,
        name: String,
    },
    TicketsRedeemed {
        object: u32,
        tile: Tile,
        tickets: u32,
        amount: i64,
    },
    /// A play hit a jackpot. The pop waits on the floor.
    Jackpot {
        pop: u32,
        object: u32,
        tile: Tile,
        amount: i64,
    },
    /// A jackpot was paid: `early` when the player collected it.
    PopCollected {
        pop: u32,
        tile: Tile,
        amount: i64,
        early: bool,
    },
    VipArrived {
        customer: u32,
    },
    VipServed {
        tile: Tile,
        tip: i64,
    },
    /// The player sold the arcade for stars and started a new one.
    Franchised {
        stars: u32,
    },
}

/// What a jackpot pays, as a multiple of the play that hit it.
pub const JACKPOT_PAYS: i64 = 6;
/// The Hype for a trade at the prize counter.
pub const REDEEM_HYPE: f32 = 2.0;
/// Seconds before a jackpot pays by itself.
pub const POP_SECONDS: f32 = 5.0;
/// The share of the decoration score that floors and walls add for each tile and wall segment.
pub const SURFACE_SHARE: f32 = 0.25;
/// Appeal for each point of decoration.
pub const APPEAL_PER_DECOR: f32 = 0.25;
/// The most mood that the venue's look adds to a play.
pub const VIBE_MOOD: f32 = 4.0;
/// A guest this hungry, or with this little energy, goes home when nothing helps.
const STARVING: f32 = 80.0;
const WORN_OUT: f32 = 12.0;

/// The penalty for a path through a tile where a customer stands.
const CROWDED: u32 = 30;
/// A customer with less fun to gain than this share wants no more games.
const BORED_BELOW: f32 = 0.1;

enum Choice {
    Use {
        object: u32,
        slot: u32,
        path: Vec<Tile>,
    },
    Wait {
        object: u32,
        path: Vec<Tile>,
    },
    /// Go home. `emote` shows why, and `mood` is what the reason takes from the rating.
    Leave {
        emote: Option<Emote>,
        mood: f32,
    },
}

pub(crate) fn facing_of(dx: f32, dy: f32) -> Rotation {
    Rotation::new(if dx.abs() > dy.abs() {
        if dx > 0.0 {
            3
        } else {
            1
        }
    } else if dy > 0.0 {
        0
    } else {
        2
    })
}

/// Moves a walker along a path by at most `reach` tiles.
pub(crate) fn walk(x: &mut f32, y: &mut f32, path: &mut Vec<Tile>, facing: &mut Rotation, reach: f32) {
    let mut reach = reach;
    while reach > 0.0 {
        let Some(next) = path.first().copied() else {
            break;
        };
        let (dx, dy) = (next.x as f32 + 0.5 - *x, next.y as f32 + 0.5 - *y);
        let distance = (dx * dx + dy * dy).sqrt();
        if distance > 1e-4 {
            *facing = facing_of(dx, dy);
        }
        if distance <= reach {
            *x = next.x as f32 + 0.5;
            *y = next.y as f32 + 0.5;
            path.remove(0);
            reach -= distance;
        } else {
            *x += dx / distance * reach;
            *y += dy / distance * reach;
            reach = 0.0;
        }
    }
}

/// The tile on the plot border that a customer walks in from to reach a door, and the floor
/// tile inside the door.
pub(crate) fn street_for(arcade: &Arcade, door: Edge) -> (Tile, Tile) {
    let plot = &arcade.plot;
    let inside_is_near = plot.has_floor(door.near());
    let inner = if inside_is_near {
        door.near()
    } else {
        door.far()
    };
    let street = match (door.side, inside_is_near) {
        (Side::North, false) => Tile::new(inner.x, plot.height() - 1),
        (Side::North, true) => Tile::new(inner.x, 0),
        (Side::West, false) => Tile::new(plot.width() - 1, inner.y),
        (Side::West, true) => Tile::new(0, inner.y),
    };
    (street, inner)
}

/// The first row and column of the neighbourhood that the scene draws behind the plot.
pub const EXTERIOR_MIN: i32 = -6;
/// How fast a guest walks outside the plot, as a multiple of the pace on the floor.
pub const STREET_PACE: f32 = 2.0;

/// The side of the plot that a walker outside it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outside {
    /// Past the last row: the front street.
    Front,
    /// Past the last column: the side street.
    Side,
    /// Before the first row, and before the first column: the gardens.
    Back,
    Left,
}

/// The tiles from the plot's border out of sight, nearest first. On a street side the walker
/// steps over the kerb to the far row of the pavement and follows it to the end of the drawn
/// street, toward the higher coordinates when `go_positive`. On a garden side the walker goes
/// straight out.
fn leg_from(plot: &Plot, border: Tile, outside: Outside, go_positive: bool) -> Vec<Tile> {
    let (w, h) = (plot.width(), plot.height());
    let far = EXTERIOR_MIN - 2;
    let along = |from: i32, least: i32, most: i32| -> Vec<i32> {
        if go_positive {
            (from + 1..=most).collect()
        } else {
            (least..from).rev().collect()
        }
    };
    match outside {
        Outside::Front => {
            let mut leg = vec![Tile::new(border.x, h), Tile::new(border.x, h + 1)];
            leg.extend(along(border.x, far, w + 8).into_iter().map(|x| Tile::new(x, h + 1)));
            leg
        }
        Outside::Side => {
            let mut leg = vec![Tile::new(w, border.y), Tile::new(w + 1, border.y)];
            leg.extend(along(border.y, far, h + 8).into_iter().map(|y| Tile::new(w + 1, y)));
            leg
        }
        Outside::Back => (far..0).rev().map(|y| Tile::new(border.x, y)).collect(),
        Outside::Left => (far..0).rev().map(|x| Tile::new(x, border.y)).collect(),
    }
}

/// The walk between a door's border tile and the place where a guest is out of sight: the
/// tiles outside the plot, the tile next to `border` first. A guest who goes home follows it,
/// and a guest who arrives follows it backwards.
pub fn sidewalk_leg(plot: &Plot, border: Tile, door: Edge, go_positive: bool) -> Vec<Tile> {
    let outside = match (door.side, plot.has_floor(door.near())) {
        (Side::North, false) => Outside::Front,
        (Side::West, false) => Outside::Side,
        (Side::North, true) => Outside::Back,
        (Side::West, true) => Outside::Left,
    };
    leg_from(plot, border, outside, go_positive)
}

/// Whether a guest uses the higher end of the pavement. It follows from the guest's id, so it
/// takes no roll of the dice.
pub fn heads_positive(id: u32) -> bool {
    (id.wrapping_mul(0x9e37_79b1) >> 16) & 1 == 1
}

struct StepCtx<'a> {
    catalog: &'a Catalog,
    tuning: &'a Tuning,
    perks: &'a Perks,
    covered: &'a [Tile],
    clock: Clock,
}

fn desire(def: &ItemDef, behavior: Behavior, placed: &Placed, customer: &Customer) -> f32 {
    let liked = customer.interests.iter().any(|tag| def.answers(tag));
    match behavior {
        Behavior::TimedAttraction => {
            let want = (100.0 - customer.fun) / 100.0;
            if want < BORED_BELOW {
                return 0.0;
            }
            let taste = if liked { 1.5 } else { 1.0 };
            (def.appeal + placed.stats().appeal) as f32
                * taste
                * (0.3 + want)
                * placed.price_desire()
        }
        Behavior::FoodService if customer.hunger >= 45.0 => {
            (10.0 + def.gives_food * 0.4) * customer.hunger / 100.0 * 1.6
        }
        Behavior::Seating | Behavior::Restroom if customer.energy <= 45.0 => {
            (10.0 + def.gives_rest * 0.4) * (100.0 - customer.energy) / 100.0 * 1.6
        }
        _ => 0.0,
    }
}

impl Arcade {
    /// The experience that the next level needs.
    pub fn xp_needed(&self, tuning: &Tuning) -> f32 {
        tuning.xp_base * math::powf(self.level as f32, tuning.xp_growth)
    }

    fn measure_decor(&self, catalog: &Catalog) -> f32 {
        let items: u32 = self
            .objects
            .iter()
            .filter_map(|placed| catalog.item(&placed.item))
            .map(|def| def.decoration)
            .sum();
        let floors: u32 = self
            .plot
            .floor_census()
            .into_iter()
            .filter_map(|(style, laid)| Some(catalog.floor(style)?.decoration * laid as u32))
            .sum();
        let wall = catalog
            .wall(&self.plot.wall_style)
            .map_or(0, |style| style.decoration);
        let walls = if wall == 0 {
            0
        } else {
            let walls = self.plot.walls();
            let outside = walls.iter().filter(|(_, kind, _)| *kind == Wall::Exterior);
            wall * outside.count() as u32
        };
        items as f32 + SURFACE_SHARE * (floors + walls) as f32
    }

    /// The decoration score: every decoration point of an item, and a share of a point for
    /// each floor tile and each outer wall segment of a decorated style.
    pub fn decor_score(&self, catalog: &Catalog) -> f32 {
        if self.decor.revision == self.revision {
            self.decor.score
        } else {
            self.measure_decor(catalog)
        }
    }

    /// The mood that the venue's look adds to each play: more decoration for each floor tile
    /// gives more, up to `VIBE_MOOD`.
    pub fn vibe_bonus(&self, catalog: &Catalog) -> f32 {
        let floor = self.plot.floor_count().max(1) as f32;
        (self.decor_score(catalog) / floor).min(1.0) * VIBE_MOOD
    }

    /// What draws guests: the appeal of each attraction with its level, plus decor.
    /// Decorations alone cannot attract guests.
    pub fn arcade_appeal(&self, catalog: &Catalog) -> f32 {
        let mut appeal = 0.0;
        let mut attractions = 0;
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.behavior() != Some(Behavior::Decoration) {
                appeal += (def.appeal + placed.stats().appeal) as f32;
                attractions += 1;
            }
        }
        if attractions == 0 {
            return 0.0;
        }
        appeal + APPEAL_PER_DECOR * self.decor_score(catalog)
    }

    /// The most guests that arrive each minute. It grows with the level and with posters.
    pub fn arrivals_cap(&self, tuning: &Tuning, perks: &Perks) -> f32 {
        let by_level = tuning.arrivals_cap_base + tuning.arrivals_cap_per_level * self.level as f32;
        let posters = total(perks, &self.perks, Effect::Arrivals);
        by_level.min(tuning.arrivals_cap_max) * (1.0 + posters * tuning.posters_cap_share)
    }

    /// Customers that arrive each minute at the present appeal and satisfaction.
    pub fn arrivals_per_minute(&self, catalog: &Catalog, tuning: &Tuning, perks: &Perks) -> f32 {
        let appeal = self.arcade_appeal(catalog);
        if appeal <= 0.0 || self.plot.entrances().next().is_none() {
            return 0.0;
        }
        let mood = 0.5 + self.crowd.satisfaction / 100.0;
        let drawn = 1.0 + total(perks, &self.perks, Effect::Arrivals);
        let fever = if self.hype.in_fever() {
            FEVER_ARRIVALS
        } else {
            1.0
        };
        (tuning.arrivals_per_appeal * appeal * mood * drawn * fever)
            .min(self.arrivals_cap(tuning, perks) * fever)
            * if crate::empire::district(self.location) == 5 { 1.25 } else { 1.0 }
            * if self.tour.has(5) { 1.1 } else { 1.0 }
    }

    /// The customers that the arcade's places hold at once.
    pub fn customer_limit(&self, catalog: &Catalog, tuning: &Tuning) -> usize {
        let slots: u32 = self
            .objects
            .iter()
            .filter_map(|placed| catalog.item(&placed.item))
            .map(|def| def.capacity)
            .sum();
        (slots as f32 * tuning.customers_per_slot).ceil() as usize
    }

    /// The average list price of a play, weighted by places, and the highest list price. The
    /// player's price steps do not count: a guest brings the same money to a dear arcade and to
    /// a cheap one.
    pub fn play_prices(&self, catalog: &Catalog, perks: &Perks) -> (f32, i64) {
        let (mut sum, mut places, mut top) = (0.0, 0.0, 0);
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.behavior() != Some(Behavior::TimedAttraction) {
                continue;
            }
            let price = self.list_price_of(catalog, perks, placed.id);
            sum += price as f32 * def.capacity as f32;
            places += def.capacity as f32;
            top = top.max(price);
        }
        if places > 0.0 {
            (sum / places, top)
        } else {
            (0.0, 0)
        }
    }

    /// The money that a guest brings: enough for the plays the guest wants at the average list
    /// price, and never less than one play at the dearest machine's list price. `eager` runs
    /// from 0 to 1.
    pub fn guest_budget(
        &self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        archetype: Archetype,
        eager: f32,
    ) -> i64 {
        let (average, top) = self.play_prices(catalog, perks);
        let plays = tuning.plays_wanted * (0.8 + 0.4 * eager);
        let richer = 1.0 + total(perks, &self.perks, Effect::Budget);
        let wallet = (average * plays).max(top as f32) * archetype.budget_mult() * richer;
        let wallet = if crate::empire::district(self.location) == 4 { wallet * 1.3 } else { wallet };
        (wallet.round() as i64).max(tuning.base_budget)
    }

    /// The combined running cost of all items, before wages.
    pub fn upkeep_per_minute(&self, catalog: &Catalog) -> i64 {
        self.objects
            .iter()
            .filter_map(|placed| Some((placed, catalog.item(&placed.item)?)))
            .map(|(placed, def)| placed.upkeep_per_minute(def))
            .sum()
    }

    /// What the arcade would earn in a minute with every paying place half in use, less the
    /// upkeep and the wages. Used only to seed the decorated test worlds.
    pub fn estimated_income_per_minute(&self, catalog: &Catalog, perks: &Perks) -> i64 {
        let mut takings = 0.0;
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.duration_seconds <= 0.0 {
                continue;
            }
            let plays = 60.0 / def.duration_seconds * placed.stats().speed * def.capacity as f32;
            takings += 0.5 * plays * self.price_of(catalog, perks, placed.id) as f32;
        }
        takings.round() as i64 - self.upkeep_per_minute(catalog) - wages(perks, &self.perks)
    }

    /// Brings the combos and the decoration score up to the present layout. The first time a
    /// combo is built it pays Golden Tokens, Hype and experience.
    pub fn refresh_layout(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        combos: &Combos,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        if self.decor.revision != self.revision {
            self.decor = Decor {
                revision: self.revision,
                score: self.measure_decor(catalog),
            };
        }
        if self.combos.revision == self.revision {
            return events;
        }
        let (active, bonuses) = combos::evaluate(combos, catalog, &self.objects);
        let hints = combos::hints(combos, catalog, &self.objects, &active);
        self.combos = ComboState {
            revision: self.revision,
            active,
            bonuses,
            hints,
            themed: self.themed_games(catalog),
        };
        let found: Vec<(String, String)> = self
            .combos
            .active
            .iter()
            .filter(|combo| !self.discovered_combos.contains(&combo.id))
            .map(|combo| (combo.id.clone(), combo.name.clone()))
            .collect();
        for (id, name) in found {
            self.discovered_combos.insert(id.clone());
            self.credit_tokens(LedgerReason::Combo, combos::DISCOVERY_TOKENS);
            self.hype.add(combos::DISCOVERY_HYPE);
            self.xp += tuning.xp_combo;
            self.dirty += 1;
            events.push(Event::ComboFound { id, name });
        }
        events
    }

    /// A path between two tiles. Items block it, and standing customers make it dearer.
    pub(crate) fn route(
        &self,
        covered: &[Tile],
        standing: &[Tile],
        from: Tile,
        to: Tile,
    ) -> Option<Vec<Tile>> {
        Ground {
            width: self.plot.width(),
            height: self.plot.height(),
            step: |a, b| {
                if !self.plot.passable(a, b) || covered.binary_search(&b).is_ok() {
                    return None;
                }
                let crowded = b != to && standing.binary_search(&b).is_ok();
                Some(if crowded { CROWDED } else { 0 })
            },
        }
        .path(from, to)
    }

    /// Advances the arcade by one tick.
    pub fn step(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        combos: &Combos,
        clock: Clock,
        dice: &mut dyn Dice,
    ) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.outbox);
        events.extend(self.refresh_layout(catalog, tuning, combos));
        if self.board.unsettled {
            // A loaded arcade without baselines takes them now that its combos are known.
            goals::activate_all(self, catalog, perks);
            self.dirty += 1;
        }
        let covered = self.objects.covered(catalog, None);
        if self.paths_revision != self.revision {
            self.paths_revision = self.revision;
            self.replan(catalog, &covered, clock);
            self.staff.stand_down();
        }
        let extra = total(perks, &self.perks, Effect::FeverSeconds)
            + if self.tour.has(2) { 4.0 } else { 0.0 };
        match self.hype.step(clock.hz, extra) {
            Some(HypeChange::FeverStart) => {
                self.xp += tuning.xp_fever;
                self.dirty += 1;
                events.push(Event::FeverStart);
            }
            Some(HypeChange::FeverEnd { earned }) => events.push(Event::FeverEnd { earned }),
            None => {}
        }
        // Boosts use the shared clock. Payroll, usage and tournament time
        // advance only while this venue is being managed.
        if clock.tick > 0 && clock.tick % u64::from(clock.hz) == 0 {
            self.ledger.elapse(1);
        }
        self.ledger.minute_ticks = self.ledger.minute_ticks.saturating_add(1);
        let second = self.ledger.minute_ticks % clock.hz == 0;
        let ctx = StepCtx {
            catalog,
            tuning,
            perks,
            covered: &covered,
            clock,
        };
        self.arrive(&ctx, dice, &mut events);
        for index in 0..self.crowd.customers.len() {
            self.advance(index, &ctx, dice, &mut events);
        }
        self.step_staff(catalog, perks, &covered, clock, dice);
        self.pay_pops(clock, &mut events);
        if second {
            self.insights.sample(&self.objects, catalog, &self.crowd);
            if self.league.left > 0 {
                self.league.left -= 1;
                self.dirty += 1;
            }
        }
        self.crowd
            .customers
            .retain(|customer| customer.activity != Activity::Leaving || customer.is_walking());
        if self.ledger.minute_ticks >= clock.hz * 60 {
            self.ledger.minute_ticks = 0;
            let upkeep = self.upkeep_per_minute(catalog);
            let pay = wages(perks, &self.perks);
            // Imported mid-minute saves may already include paid expenses. Count them
            // once in net earnings without collecting them again.
            let costs = self.ledger.minute_operating_expense + upkeep + pay;
            self.charge(LedgerReason::Upkeep, upkeep);
            self.charge(LedgerReason::Wage, pay);
            let net = self.ledger.minute_operating_income - costs;
            let previous = self.ledger.base_income_per_minute;
            self.ledger.close_minute(costs);
            if previous != self.ledger.base_income_per_minute {
                self.dirty += 1;
            }
            goals::respect_capacity(self, tuning.max_items, perks, combos.combos.len());
            goals::on_minute(self, net);
            self.hype.close_minute();
        }
        while self.level < tuning.max_level && self.xp >= self.xp_needed(tuning) {
            self.xp -= self.xp_needed(tuning);
            self.level += 1;
            events.push(Event::LevelUp { level: self.level });
        }
        events
    }

    /// Pays the jackpots whose time has ended.
    fn pay_pops(&mut self, clock: Clock, events: &mut Vec<Event>) {
        if !self.pops.iter().any(|pop| pop.until_tick <= clock.tick) {
            return;
        }
        let (due, waiting): (Vec<Pop>, Vec<Pop>) = std::mem::take(&mut self.pops)
            .into_iter()
            .partition(|pop| pop.until_tick <= clock.tick);
        self.pops = waiting;
        for pop in due {
            self.credit_cash(LedgerReason::Jackpot, pop.amount);
            events.push(Event::PopCollected {
                pop: pop.id,
                tile: pop.tile,
                amount: pop.amount,
                early: false,
            });
        }
    }

    fn arrive(&mut self, ctx: &StepCtx<'_>, dice: &mut dyn Dice, events: &mut Vec<Event>) {
        let dt = 1.0 / ctx.clock.hz as f32;
        let rate = self.arrivals_per_minute(ctx.catalog, ctx.tuning, ctx.perks);
        let places = self.customer_limit(ctx.catalog, ctx.tuning);
        if rate <= 0.0 {
            self.crowd.arrival_progress = FIRST_GUEST;
            return;
        }
        self.visit_of_a_vip(ctx, dice, events);
        let here = self.guests_here();
        if here >= places.min(MAX_WALKERS) {
            if places <= MAX_WALKERS {
                self.crowd.arrival_progress = 0.0;
                return;
            }
            // The floor holds no more walkers, and the arcade has places for more. The guest
            // pays a share of a visit at the door.
            self.crowd.arrival_progress += rate / 60.0 * dt;
            if self.crowd.arrival_progress >= 1.0 {
                self.crowd.arrival_progress -= 1.0;
                let (average, _) = self.play_prices(ctx.catalog, ctx.perks);
                let base =
                    (average * ctx.tuning.plays_wanted * ctx.tuning.overflow_share).round() as i64;
                let fever = if self.hype.in_fever() { FEVER_PAY } else { 1.0 };
                let paid = (base as f32 * fever * self.ledger.boost_mult()).round() as i64;
                self.credit_income(LedgerReason::Play, paid, base);
                self.xp += ctx.tuning.xp_play;
            }
            return;
        }
        self.crowd.arrival_progress += rate / 60.0 * dt;
        if self.crowd.arrival_progress < 1.0 {
            return;
        }
        self.crowd.arrival_progress -= 1.0;
        let roll = dice.roll();
        let archetype = crate::empire::visitors(self.location, roll);
        if self.admit(
            archetype,
            ctx.catalog,
            ctx.tuning,
            ctx.perks,
            ctx.covered,
            dice,
        ).is_some() {
            // A high-priced headliner can fund dozens of rounds on cheaper games.
            // After six minutes, finish the current activity and make room for the line.
            if let Some(guest) = self.crowd.customers.last_mut() {
                guest.leave_by = ctx.clock.after(6.0 * 60.0);
            }
        }
    }

    fn visit_of_a_vip(&mut self, ctx: &StepCtx<'_>, dice: &mut dyn Dice, events: &mut Vec<Event>) {
        if self.level < ctx.tuning.vip_level || ctx.tuning.vip_interval_seconds == 0 {
            return;
        }
        let wait = u64::from(ctx.tuning.vip_interval_seconds) * u64::from(ctx.clock.hz);
        self.crowd.vip_ticks = self.crowd.vip_ticks.saturating_add(1);
        if self.crowd.vip_ticks < wait || self.crowd.has_vip() || self.guests_here() >= MAX_WALKERS {
            return;
        }
        self.crowd.vip_ticks = 0;
        if let Some(id) = self.admit(
            Archetype::Vip,
            ctx.catalog,
            ctx.tuning,
            ctx.perks,
            ctx.covered,
            dice,
        ) {
            // The visit starts at the door: the walk along the street does not use it up.
            let street = self.crowd.customers.last().map_or(0, |vip| {
                vip.path.iter().filter(|tile| !self.plot.contains(**tile)).count()
            });
            let walk = street as f32 / (ctx.tuning.customer_speed * STREET_PACE).max(0.1);
            let stay = ctx.clock.after(ctx.tuning.vip_visit_seconds as f32 + walk);
            if let Some(vip) = self.crowd.customers.last_mut() {
                vip.leave_by = stay;
                vip.emote = Some((Emote::Vip, ctx.clock.after(EMOTE_SECONDS * 2.0)));
            }
            events.push(Event::VipArrived { customer: id });
        }
    }

    /// The guests who hold a place in the arcade: everyone but a guest who has left the plot
    /// on the way home.
    pub fn guests_here(&self) -> usize {
        self.crowd
            .customers
            .iter()
            .filter(|guest| guest.activity != Activity::Leaving || self.plot.contains(guest.tile()))
            .count()
    }

    /// Lets one guest in. The guest comes into sight at the far end of the pavement, walks to
    /// the plot and then to the door. Returns the guest's id, or `None` when no door can be
    /// reached.
    fn admit(
        &mut self,
        archetype: Archetype,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        dice: &mut dyn Dice,
    ) -> Option<u32> {
        let door = self.plot.entrances().next()?;
        let (street, inner) = street_for(self, door);
        let in_plot = self.route(covered, &[], street, inner)?;
        let id = self.crowd.last_id + 1;
        let mut path = sidewalk_leg(&self.plot, street, door, heads_positive(id));
        let spawn = path.pop().unwrap_or(street);
        path.reverse();
        if spawn != street {
            path.push(street);
        }
        path.extend(in_plot);
        let mut pick = |count: usize| ((dice.roll() * count as f32) as usize).min(count - 1);
        let mut interests = vec![
            INTERESTS[pick(INTERESTS.len())].to_owned(),
            INTERESTS[pick(INTERESTS.len())].to_owned(),
        ];
        // Draw the same dice regardless of the theme. Every second guest has
        // a favorite game in this collection, and still keeps a random interest.
        if let Some(theme) = self.theme().filter(|_| id % 2 == 0 || archetype == Archetype::Vip) {
            interests[1] = theme.interest.to_owned();
        }
        if id % 2 == 1 {
            if let Some(tag) = self.tour.interest(self.location) {
                interests[0] = tag.to_owned();
            }
        }
        let plain = (LOOKS - VIP_LOOKS) as usize;
        let look = if archetype == Archetype::Vip {
            plain + pick(VIP_LOOKS as usize)
        } else {
            pick(plain)
        } as u32;
        let fun = 10.0 + dice.roll() * 20.0;
        let hunger = dice.roll() * 50.0;
        let energy = 60.0 + dice.roll() * 40.0;
        let budget = self.guest_budget(catalog, tuning, perks, archetype, dice.roll());
        self.crowd.last_id += 1;
        self.crowd.customers.push(Customer {
            id: self.crowd.last_id,
            x: spawn.x as f32 + 0.5,
            y: spawn.y as f32 + 0.5,
            path,
            facing: Rotation::new(2),
            activity: Activity::Arriving,
            fun,
            hunger,
            energy,
            patience: 100.0,
            budget,
            spent: 0,
            interests,
            look,
            mood: 50.0,
            plays: 0,
            archetype,
            ..Customer::default()
        });
        Some(self.crowd.last_id)
    }

    /// The way home from a tile of the plot: to the border tile of the entrance, and from there
    /// along the pavement out of sight. `None` when the arcade has no entrance in reach.
    fn way_home(&self, covered: &[Tile], from: Tile, id: u32) -> Option<Vec<Tile>> {
        let door = self.plot.entrances().next()?;
        let (street, _) = street_for(self, door);
        let mut path = self.route(covered, &[], from, street)?;
        path.extend(sidewalk_leg(&self.plot, street, door, heads_positive(id)));
        Some(path)
    }

    /// The new path of a guest who is still outside the plot on the way in. The guest keeps the
    /// walk to the border tile and takes the new way from there to any entrance that still uses
    /// that border tile. `None` when no entrance at that border tile is reachable.
    fn way_in_from_outside(&self, covered: &[Tile], customer: &Customer) -> Option<Vec<Tile>> {
        let outside = customer
            .path
            .iter()
            .take_while(|tile| !self.plot.contains(**tile))
            .count();
        let target_street = *customer.path.get(outside)?;
        for door in self.plot.entrances() {
            let (street, inner) = street_for(self, door);
            if street != target_street {
                continue;
            }
            if let Some(in_plot) = self.route(covered, &[], street, inner) {
                let mut path = customer.path[..=outside].to_vec();
                path.extend(in_plot);
                return Some(path);
            }
        }
        None
    }

    /// The walk back out of sight for a guest outside the plot whose entrance is gone: along the
    /// pavement, away from where the entrance was.
    fn way_back_from_outside(&self, customer: &Customer) -> Vec<Tile> {
        let at = customer.tile();
        let (w, h) = (self.plot.width(), self.plot.height());
        let entry_idx = customer.path.iter().position(|tile| self.plot.contains(*tile));
        let entry = entry_idx
            .map(|i| customer.path[i])
            .unwrap_or(Tile::new(at.x.clamp(0, w - 1), at.y.clamp(0, h - 1)));
        let kerb = entry_idx
            .and_then(|i| i.checked_sub(1))
            .map(|i| customer.path[i])
            .unwrap_or(at);
        let preferred = if kerb.x >= w && kerb.y < h {
            Outside::Side
        } else if kerb.y >= h && kerb.x < w {
            Outside::Front
        } else if kerb.y < 0 {
            Outside::Back
        } else if kerb.x < 0 {
            Outside::Left
        } else if at.x >= w {
            Outside::Side
        } else {
            Outside::Front
        };
        let go_positive = heads_positive(customer.id);
        for outside in [
            preferred,
            Outside::Side,
            Outside::Front,
            Outside::Back,
            Outside::Left,
        ] {
            let leg = leg_from(&self.plot, entry, outside, go_positive);
            if let Some(index) = leg.iter().position(|tile| *tile == at) {
                return leg[index + 1..].to_vec();
            }
        }
        Vec::new()
    }

    /// Plans every customer's path again after the layout changed. A customer whose item is
    /// gone, or whose place has moved, picks something else. A guest on the pavement keeps the
    /// walk outside the plot, which no layout change touches.
    fn replan(&mut self, catalog: &Catalog, covered: &[Tile], clock: Clock) {
        for index in 0..self.crowd.customers.len() {
            let customer = &self.crowd.customers[index];
            let from = customer.tile();
            if !self.plot.contains(from) {
                if customer.activity == Activity::Arriving {
                    // The entrance that the guest walks to is still there, or the guest turns
                    // back. A guest who never came in rates nothing.
                    let way_in = self.way_in_from_outside(covered, customer);
                    let turns_back = way_in.is_none();
                    let path = way_in.unwrap_or_else(|| self.way_back_from_outside(customer));
                    let customer = &mut self.crowd.customers[index];
                    customer.path = path;
                    if turns_back {
                        customer.activity = Activity::Leaving;
                    }
                }
                continue;
            }
            if customer.activity == Activity::Leaving {
                let path = self.way_home(covered, from, customer.id);
                self.crowd.customers[index].path = path.unwrap_or_default();
                continue;
            }
            let goal = match customer.activity {
                Activity::Arriving => self
                    .plot
                    .entrances()
                    .next()
                    .map(|door| street_for(self, door).1),
                Activity::Leaving => None,
                Activity::Walking { object, slot } | Activity::Using { object, slot, .. } => {
                    self.slot_tile(catalog, object, slot)
                }
                Activity::Waiting { object, .. } => self
                    .objects
                    .get(object)
                    .and(customer.path.last().copied().or(Some(from))),
                Activity::Choosing { .. } => Some(from),
            };
            let was_using =
                matches!(customer.activity, Activity::Using { .. }) && customer.path.is_empty();
            let path = goal.and_then(|goal| self.route(covered, &[], from, goal));
            let customer = &mut self.crowd.customers[index];
            match (path, goal) {
                (Some(path), Some(goal)) if !(was_using && goal != from) => customer.path = path,
                _ => {
                    customer.path.clear();
                    customer.activity = Activity::Choosing { until: clock.tick };
                }
            }
        }
    }

    /// The tile where a customer stands to use a slot of an item.
    fn slot_tile(&self, catalog: &Catalog, object: u32, slot: u32) -> Option<Tile> {
        let placed = self.objects.get(object)?;
        let def = catalog.item(&placed.item)?;
        let spot = def
            .interaction_tiles(placed.at, placed.rotation)
            .get(slot as usize)
            .copied()?;
        let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
        self.plot.open_to(&body, spot).then_some(spot)
    }

    fn advance(
        &mut self,
        index: usize,
        ctx: &StepCtx<'_>,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let dt = 1.0 / ctx.clock.hz as f32;
        {
            // On the street a guest walks briskly, and the visit has not begun or is over: the
            // needs stand still.
            let on_street = !self.plot.contains(self.crowd.customers[index].tile());
            let customer = &mut self.crowd.customers[index];
            if !on_street {
                customer.hunger =
                    (customer.hunger + ctx.tuning.hunger_per_minute / 60.0 * dt).min(100.0);
                customer.energy =
                    (customer.energy - ctx.tuning.energy_per_minute / 60.0 * dt).max(0.0);
            }
            if customer.emote.is_some_and(|(_, until)| ctx.clock.tick >= until) {
                customer.emote = None;
            }
            let pace = if on_street { STREET_PACE } else { 1.0 };
            walk(
                &mut customer.x,
                &mut customer.y,
                &mut customer.path,
                &mut customer.facing,
                ctx.tuning.customer_speed * pace * dt,
            );
            if customer.is_walking() {
                return;
            }
        }
        match self.crowd.customers[index].activity {
            Activity::Arriving => {
                self.crowd.customers[index].activity = Activity::Choosing {
                    until: ctx.clock.after(0.4),
                };
            }
            Activity::Choosing { until } if ctx.clock.tick >= until => {
                self.decide(index, ctx, dice);
            }
            Activity::Choosing { .. } | Activity::Leaving => {}
            Activity::Walking { object, slot } => {
                self.start_use(index, object, slot, ctx, dice, events);
            }
            Activity::Using { object, until, .. } if ctx.clock.tick >= until => {
                self.finish_use(index, object, ctx, dice, events);
            }
            Activity::Using { .. } => {}
            Activity::Waiting { object, .. } => {
                let id = self.crowd.customers[index].id;
                let first = self.crowd.queue(object).first() == Some(&id);
                let free = self.free_slot(ctx.catalog, ctx.covered, object);
                let calm = self.staff.host_near(self.crowd.customers[index].tile());
                let customer = &mut self.crowd.customers[index];
                if !calm {
                    customer.patience -= ctx.tuning.patience_per_minute / 60.0
                        * dt
                        * customer.archetype.impatience();
                }
                if customer.patience <= 0.0 {
                    self.insights.quit_queue();
                    customer.mood = (customer.mood - 20.0).max(0.0);
                    customer.emote = Some((Emote::Angry, ctx.clock.after(EMOTE_SECONDS)));
                    customer.activity = Activity::Choosing {
                        until: ctx.clock.tick,
                    };
                } else if first && free.is_some() {
                    customer.activity = Activity::Choosing {
                        until: ctx.clock.tick,
                    };
                }
            }
        }
    }

    fn free_slot(&self, catalog: &Catalog, covered: &[Tile], object: u32) -> Option<u32> {
        let placed = self.objects.get(object)?;
        let def = catalog.item(&placed.item)?;
        (0..def.capacity).find(|slot| {
            !self.crowd.slot_taken(object, *slot)
                && self
                    .slot_tile(catalog, object, *slot)
                    .is_some_and(|spot| covered.binary_search(&spot).is_err())
        })
    }

    fn decide(&mut self, index: usize, ctx: &StepCtx<'_>, dice: &mut dyn Dice) {
        let guest = &self.crowd.customers[index];
        let out_of_time = guest.leave_by != 0 && ctx.clock.tick >= guest.leave_by;
        let choice = if out_of_time {
            let unserved = guest.archetype == Archetype::Vip && !guest.tipped;
            Choice::Leave {
                emote: unserved.then_some(Emote::Angry),
                mood: if unserved { 30.0 } else { 0.0 },
            }
        } else {
            self.choose(
                index,
                ctx.catalog,
                ctx.tuning,
                ctx.perks,
                ctx.covered,
                dice,
            )
        };
        match choice {
            Choice::Use { object, slot, path } => {
                let customer = &mut self.crowd.customers[index];
                customer.path = path;
                customer.activity = Activity::Walking { object, slot };
            }
            Choice::Wait { object, path } => {
                let customer = &mut self.crowd.customers[index];
                customer.path = path;
                customer.activity = Activity::Waiting {
                    object,
                    since: ctx.clock.tick,
                };
            }
            Choice::Leave { emote, mood } => {
                let guest = &self.crowd.customers[index];
                let way_out = self.way_home(ctx.covered, guest.tile(), guest.id);
                let customer = &mut self.crowd.customers[index];
                customer.mood = (customer.mood - mood).max(0.0);
                if customer.plays == 0 {
                    customer.mood = (customer.mood - 30.0).max(0.0);
                }
                let emote = emote.or((customer.plays == 0).then_some(Emote::Angry));
                if let Some(emote) = emote {
                    customer.emote = Some((emote, ctx.clock.after(EMOTE_SECONDS)));
                }
                let mood = customer.mood;
                self.insights.departure(emote, customer.plays, mood);
                customer.path = way_out.unwrap_or_default();
                customer.activity = Activity::Leaving;
                self.crowd.satisfaction = self.crowd.satisfaction * 0.9 + mood * 0.1;
                self.crowd.served += 1;
            }
        }
    }

    /// A free place at an item and the way to it, or a place to wait for it.
    fn seek(
        &self,
        customer: &Customer,
        placed: &Placed,
        def: &ItemDef,
        tuning: &Tuning,
        covered: &[Tile],
        standing: &[Tile],
    ) -> Option<Choice> {
        let from = customer.tile();
        let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
        let spots = def.interaction_tiles(placed.at, placed.rotation);
        let free_floor =
            |tile: &Tile| self.plot.has_floor(*tile) && covered.binary_search(tile).is_err();
        let usable = |tile: &Tile| self.plot.open_to(&body, *tile) && covered.binary_search(tile).is_err();
        let free = (0..def.capacity).find(|slot| {
            !self.crowd.slot_taken(placed.id, *slot) && usable(&spots[*slot as usize])
        });
        if let Some(slot) = free {
            let path = self.route(covered, standing, from, spots[slot as usize])?;
            return Some(Choice::Use {
                object: placed.id,
                slot,
                path,
            });
        }
        let queue = self.crowd.queue(placed.id);
        if customer.patience <= 0.0 || queue.len() >= tuning.max_queue as usize {
            return None;
        }
        let path = spots
            .iter()
            .filter(|spot| self.plot.open_to(&body, **spot))
            .flat_map(|spot| {
                spot.neighbours()
                    .into_iter()
                    .filter(|tile| self.plot.passable(*spot, *tile))
            })
            .filter(|tile| free_floor(tile) && !spots.contains(tile))
            .find_map(|tile| self.route(covered, standing, from, tile))?;
        Some(Choice::Wait {
            object: placed.id,
            path,
        })
    }

    fn choose(
        &self,
        index: usize,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        dice: &mut dyn Dice,
    ) -> Choice {
        let customer = &self.crowd.customers[index];
        let from = customer.tile();
        let standing = self.crowd.standing();
        let redeems = tuning.redeem_at > 0 && customer.tickets >= tuning.redeem_at;
        let mut wanted: Vec<(f32, &Placed, &ItemDef)> = Vec::new();
        let mut counters: Vec<(&Placed, &ItemDef)> = Vec::new();
        let (mut food, mut rest) = (false, false);
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            let Some(behavior) = def.behavior() else {
                continue;
            };
            let far = ((placed.at.x - from.x).abs() + (placed.at.y - from.y).abs()) as f32;
            if behavior == Behavior::PrizeRedemption {
                counters.push((placed, def));
                if redeems {
                    wanted.push((1000.0 - far, placed, def));
                }
                continue;
            }
            if customer.spent + self.price_of(catalog, perks, placed.id) > customer.budget {
                continue;
            }
            let want = desire(def, behavior, placed, customer);
            if want <= 0.0 {
                continue;
            }
            food |= behavior == Behavior::FoodService;
            rest |= matches!(behavior, Behavior::Seating | Behavior::Restroom);
            wanted.push((want - 0.4 * far + dice.roll() * 3.0, placed, def));
        }
        if customer.hunger >= STARVING && !food {
            return Choice::Leave {
                emote: Some(Emote::Hungry),
                mood: 6.0,
            };
        }
        if customer.energy <= WORN_OUT && !rest {
            return Choice::Leave {
                emote: Some(Emote::Tired),
                mood: 4.0,
            };
        }
        wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        for (_, placed, def) in &wanted {
            if let Some(choice) = self.seek(customer, placed, def, tuning, covered, &standing) {
                return choice;
            }
        }
        // About to go home: a guest with a few tickets trades them on the way out.
        let holds = tuning.redeem_leaving > 0 && customer.tickets >= tuning.redeem_leaving;
        if holds && !redeems {
            for (placed, def) in &counters {
                if let Some(choice) = self.seek(customer, placed, def, tuning, covered, &standing)
                {
                    return choice;
                }
            }
        }
        Choice::Leave {
            emote: (holds && counters.is_empty()).then_some(Emote::NoPrizes),
            mood: 0.0,
        }
    }

    fn start_use(
        &mut self,
        index: usize,
        object: u32,
        slot: u32,
        ctx: &StepCtx<'_>,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let here = self.crowd.customers[index].tile();
        let ready = self.slot_tile(ctx.catalog, object, slot) == Some(here);
        let found = self
            .objects
            .get(object)
            .filter(|_| ready)
            .and_then(|placed| Some((placed.stats(), ctx.catalog.item(&placed.item)?)));
        let Some((stats, def)) = found else {
            self.crowd.customers[index].activity = Activity::Choosing {
                until: ctx.clock.tick,
            };
            return;
        };
        let behavior = def.behavior();
        let played = behavior == Some(Behavior::TimedAttraction);
        let bonus = self.combos.bonus(object);
        let perk = self.theme_perk(object);
        let staffed = self.staff.serving(object);
        let in_fever = self.hype.in_fever();
        let boost = self.ledger.boost_mult();
        let price = self.price_of(ctx.catalog, ctx.perks, object);
        let fever = if in_fever { FEVER_PAY } else { 1.0 };
        let mut paid = (price as f32 * fever * boost).round() as i64;
        let mut seconds = def.duration_seconds / stats.speed * (1.0 + bonus.play_time).max(0.2);
        seconds *= self.duration_mult(def, object);
        if played && in_fever {
            seconds *= FEVER_PLAY_TIME;
        }
        if staffed {
            seconds *= (1.0 - amount(ctx.perks, Effect::ServiceSpeed)).max(0.2);
        }
        let tickets = self.crowd.customers[index].tickets;
        let mut traded = None;
        if behavior == Some(Behavior::PrizeRedemption) && tickets > 0 {
            let value = ctx.tuning.ticket_value
                * (1.0 + bonus.ticket_value)
                * if crate::empire::district(self.location) == 1 { 1.25 } else { 1.0 }
                * stats.pay
                * if self.tour.has(1) { 1.15 } else { 1.0 }
                * if staffed { 1.0 + crate::staff::CASHIER_PAY } else { 1.0 }
                * self.global_pay_mult();
            let base = ((tickets as f32 * value).round() as i64).max(1);
            paid = (base as f32 * boost).round() as i64;
            traded = Some(base);
        }
        let Some(placed) = self.objects.get_mut(object) else {
            return;
        };
        placed.uses += 1;
        placed.earned += paid;
        if paid > 0 {
            self.insights.sale(object, paid);
        }
        let (price_step, machine_level) = (placed.price_step, placed.level);
        let object_at = placed.at;
        let toward = (
            placed.at.x as f32 + 0.5 - (here.x as f32 + 0.5),
            placed.at.y as f32 + 0.5 - (here.y as f32 + 0.5),
        );
        if let Some(base) = traded {
            self.credit_income(LedgerReason::Prize, paid, base);
            self.tour.on_prize(self.location, &self.combos, false);
            self.tickets_redeemed = self.tickets_redeemed.saturating_add(tickets);
            self.hype.add_scaled(REDEEM_HYPE);
            self.xp += ctx.tuning.xp_redeem;
            events.push(Event::TicketsRedeemed {
                object,
                tile: object_at,
                tickets,
                amount: paid,
            });
        } else if paid > 0 {
            let reason = if behavior == Some(Behavior::FoodService) {
                LedgerReason::Food
            } else {
                LedgerReason::Play
            };
            self.credit_income(reason, paid, price);
            self.xp += ctx.tuning.xp_play;
            let district_hype = if crate::empire::district(self.location) == 2 { 1.25 } else { 1.0 };
            let theme_hype = if perk == Some(Perk::RhythmHype) { 2.0 } else { 1.0 };
            self.hype.on_play((1.0 + bonus.hype) * district_hype * theme_hype);
            events.push(Event::Paid {
                object,
                tile: object_at,
                amount: paid,
            });
        }
        if played && price > 0 {
            let in_combo = bonus.object == object;
            if in_combo {
                self.combo_plays = self.combo_plays.saturating_add(1);
            }
            self.league.on_play(def, in_combo);
            if self.tour.route != 0 {
                let guest = &self.crowd.customers[index];
                self.tour.on_play(self.location, &self.combos, def, crate::tour::Play {
                    combo: in_combo,
                    price: price_step,
                    level: machine_level,
                    fever: in_fever,
                    liked: guest.interests.iter().any(|tag| def.answers(tag)),
                    returning: guest.plays > 0,
                    happy: guest.mood >= 85.0,
                    themed: perk.is_some(),
                });
            }
            let chance = stats.jackpot
                + total(ctx.perks, &self.perks, Effect::Jackpot)
                + bonus.jackpot
                + if perk == Some(Perk::NeonJackpot) { 0.02 } else { 0.0 };
            if dice.roll() < chance {
                self.last_pop_id += 1;
                self.jackpots += 1;
                self.xp += ctx.tuning.xp_jackpot;
                let amount = price * JACKPOT_PAYS;
                self.pops.push(Pop {
                    id: self.last_pop_id,
                    object,
                    tile: object_at,
                    amount,
                    until_tick: ctx.clock.after(POP_SECONDS),
                });
                events.push(Event::Jackpot {
                    pop: self.last_pop_id,
                    object,
                    tile: object_at,
                    amount,
                });
            }
        }
        let more_tickets = 1.0 + total(ctx.perks, &self.perks, Effect::Tickets);
        let customer = &mut self.crowd.customers[index];
        if traded.is_some() {
            customer.tickets = 0;
            customer.mood = (customer.mood + 8.0).min(100.0);
            customer.emote = Some((Emote::Ticket, ctx.clock.after(EMOTE_SECONDS)));
        } else if played && def.tickets_per_use > 0 {
            let won = def.tickets_per_use as f32
                * stats.tickets
                * more_tickets
                * customer.archetype.ticket_mult()
                * if perk == Some(Perk::PlushTickets) { 1.5 } else { 1.0 }
                * if in_fever { FEVER_TICKETS } else { 1.0 };
            customer.tickets = customer.tickets.saturating_add(won.round() as u32);
        }
        customer.spent += if traded.is_some() { 0 } else { price };
        customer.facing = facing_of(toward.0, toward.1);
        customer.activity = Activity::Using {
            object,
            slot,
            until: ctx.clock.after(seconds),
        };
    }

    fn finish_use(
        &mut self,
        index: usize,
        object: u32,
        ctx: &StepCtx<'_>,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let here = self.crowd.customers[index].tile();
        let welcome = if self.staff.host_near(here) {
            amount(ctx.perks, Effect::Mood)
        } else {
            0.0
        };
        let litter = if self.staff.litter_near(here) {
            crate::staff::LITTER_MOOD
        } else {
            0.0
        };
        let around =
            welcome - litter + self.vibe_bonus(ctx.catalog) + self.combos.bonus(object).mood;
        let found = self.objects.get(object).and_then(|placed| {
            let extra = around + placed.price_mood();
            Some((extra, ctx.catalog.item(&placed.item)?))
        });
        let mut ate = false;
        let customer = &mut self.crowd.customers[index];
        if let Some((extra, def)) = found {
            let liked = customer.interests.iter().any(|tag| def.answers(tag));
            customer.fun = (customer.fun + def.gives_fun).min(100.0);
            customer.hunger = (customer.hunger - def.gives_food).max(0.0);
            customer.energy = (customer.energy + def.gives_rest).min(100.0);
            match def.behavior() {
                Some(Behavior::TimedAttraction) => {
                    customer.hunger = (customer.hunger + ctx.tuning.hunger_per_play).min(100.0);
                    customer.energy = (customer.energy - ctx.tuning.energy_per_play).max(0.0);
                }
                Some(Behavior::FoodService) => {
                    customer.fun = (customer.fun - ctx.tuning.second_wind_food).max(0.0);
                    ate = true;
                }
                Some(Behavior::Seating | Behavior::Restroom) => {
                    customer.fun = (customer.fun - ctx.tuning.second_wind_rest).max(0.0);
                }
                _ => {}
            }
            customer.patience = (customer.patience + 20.0).min(100.0);
            let delight = 12.0 + if liked { 4.0 } else { 0.0 } + extra;
            customer.mood = (customer.mood + delight).clamp(0.0, 100.0);
            customer.plays += 1;
            if liked || customer.mood >= 85.0 {
                customer.emote = Some((Emote::Heart, ctx.clock.after(EMOTE_SECONDS)));
            }
        }
        customer.activity = Activity::Choosing {
            until: ctx.clock.after(0.5),
        };
        let vip_done = customer.archetype == Archetype::Vip
            && !customer.tipped
            && customer.plays >= ctx.tuning.vip_plays;
        if vip_done {
            customer.tipped = true;
            customer.leave_by = ctx.clock.tick;
            customer.mood = 100.0;
        }
        if ate && dice.roll() < ctx.tuning.litter_chance {
            self.staff.drop_litter(here, ctx.tuning.max_litter);
        }
        if vip_done {
            let tip = ctx
                .tuning
                .vip_min_tip
                .max(self.ledger.base_income_per_minute);
            let luxury = self.theme().is_some_and(|theme| theme.perk == Perk::LuxuryTips)
                && self.working_theme_games() > 0;
            let tip = if luxury { tip.saturating_mul(2) } else { tip };
            let tip = if self.tour.has(4) { tip.saturating_add(tip / 2) } else { tip };
            self.credit_cash(LedgerReason::Tip, tip);
            self.credit_tokens(LedgerReason::Tip, 1);
            self.hype.add(15.0);
            self.xp += ctx.tuning.xp_vip;
            self.vips_served += 1;
            self.dirty += 1;
            events.push(Event::VipServed { tile: here, tip });
        }
    }
}
