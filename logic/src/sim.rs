//! One tick of the arcade: customers arrive, choose, walk, play, pay and leave, the staff
//! work, and the money, the Hype and the experience follow.
use crate::arcade::{Arcade, Decor};
use crate::catalog::{Behavior, Catalog, ItemDef};
use crate::combos::{self, ComboState, Combos};
use crate::crowd::{
    Activity, Archetype, Customer, Emote, Pop, EMOTE_SECONDS, FIRST_GUEST, INTERESTS, LOOKS,
    MAX_WALKERS, VIP_LOOKS,
};
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::hype::{HypeChange, FEVER_ARRIVALS, FEVER_PAY, FEVER_PLAY_TIME, FEVER_TICKETS};
use crate::ledger::LedgerReason;
use crate::objects::Placed;
use crate::path::Ground;
use crate::perks::{amount, total, wages, Effect, Perks};
use crate::plot::Wall;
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
    Broke {
        name: String,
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
    /// A technician or the player repaired a machine.
    Fixed {
        object: u32,
        tile: Tile,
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
pub const JACKPOT_PAYS: i64 = 10;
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

/// How much a customer wants an item now. Zero means not at all.
fn desire(def: &ItemDef, behavior: Behavior, placed: &Placed, customer: &Customer) -> f32 {
    let liked = def.tags.iter().any(|tag| customer.interests.contains(tag));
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
                * (0.5 + 0.5 * placed.condition)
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
        let mut floors = 0;
        for style in &catalog.floors {
            if style.decoration == 0 {
                continue;
            }
            let laid = self
                .plot
                .tiles()
                .filter(|tile| self.plot.floor(*tile) == Some(style.id.as_str()))
                .count();
            floors += style.decoration * laid as u32;
        }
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

    /// What draws guests: the appeal of every working item with its level, and the decoration.
    /// Zero when no item works.
    pub fn arcade_appeal(&self, catalog: &Catalog) -> f32 {
        let mut appeal = 0.0;
        let mut attractions = 0;
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.behavior() != Some(Behavior::Decoration) && placed.condition > 0.0 {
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
    }

    /// The customers that the arcade's places hold at once.
    pub fn customer_limit(&self, catalog: &Catalog, tuning: &Tuning) -> usize {
        let slots: u32 = self
            .objects
            .iter()
            .filter(|placed| placed.condition > 0.0)
            .filter_map(|placed| catalog.item(&placed.item))
            .map(|def| def.capacity)
            .sum();
        (slots as f32 * tuning.customers_per_slot).ceil() as usize
    }

    /// The average price of a play, weighted by places, and the highest price.
    pub fn play_prices(&self, catalog: &Catalog, perks: &Perks) -> (f32, i64) {
        let (mut sum, mut places, mut top) = (0.0, 0.0, 0);
        for placed in self.objects.iter().filter(|placed| placed.condition > 0.0) {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.behavior() != Some(Behavior::TimedAttraction) {
                continue;
            }
            let price = self.price_of(catalog, perks, placed.id);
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

    /// The money that a guest brings: enough for the plays the guest wants at the average
    /// price, and never less than one play at the dearest machine. `eager` runs from 0 to 1.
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
        (wallet.round() as i64).max(tuning.base_budget)
    }

    /// What the arcade would earn in a minute with every paying place half in use, less the
    /// upkeep and the wages. A save from before the first whole minute uses it.
    pub fn estimated_income_per_minute(&self, catalog: &Catalog, perks: &Perks) -> i64 {
        let mut takings = 0.0;
        let mut upkeep = 0;
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            upkeep += i64::from(def.upkeep_per_minute);
            if placed.condition <= 0.0 || def.duration_seconds <= 0.0 {
                continue;
            }
            let plays = 60.0 / def.duration_seconds * placed.stats().speed * def.capacity as f32;
            takings += 0.5 * plays * self.price_of(catalog, perks, placed.id) as f32;
        }
        takings.round() as i64 - upkeep - wages(perks, &self.perks)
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
        self.combos = ComboState {
            revision: self.revision,
            active,
            bonuses,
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
        let covered = self.objects.covered(catalog, None);
        if self.paths_revision != self.revision {
            self.paths_revision = self.revision;
            self.replan(catalog, &covered, clock);
            self.staff.stand_down();
        }
        match self.hype.step(clock.hz, total(perks, &self.perks, Effect::FeverSeconds)) {
            Some(HypeChange::FeverStart) => {
                self.xp += tuning.xp_fever;
                self.dirty += 1;
                events.push(Event::FeverStart);
            }
            Some(HypeChange::FeverEnd { earned }) => events.push(Event::FeverEnd { earned }),
            None => {}
        }
        if clock.tick % u64::from(clock.hz) == 0 {
            self.ledger.elapse(1);
        }
        self.arrive(catalog, tuning, perks, &covered, clock, dice, &mut events);
        for index in 0..self.crowd.customers.len() {
            self.advance(
                index,
                catalog,
                tuning,
                perks,
                &covered,
                clock,
                dice,
                &mut events,
            );
        }
        self.step_staff(catalog, perks, &covered, clock, dice, &mut events);
        self.pay_pops(clock, &mut events);
        self.crowd
            .customers
            .retain(|customer| customer.activity != Activity::Leaving || customer.is_walking());
        let minute = u64::from(clock.hz) * 60;
        if clock.tick > 0 && clock.tick % minute == 0 {
            let upkeep: i64 = self
                .objects
                .iter()
                .filter_map(|placed| catalog.item(&placed.item))
                .map(|def| i64::from(def.upkeep_per_minute))
                .sum();
            let pay = wages(perks, &self.perks);
            self.charge(LedgerReason::Upkeep, upkeep);
            self.charge(LedgerReason::Wage, pay);
            self.ledger.close_minute(upkeep + pay);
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

    #[allow(clippy::too_many_arguments)]
    fn arrive(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let dt = 1.0 / clock.hz as f32;
        let rate = self.arrivals_per_minute(catalog, tuning, perks);
        let places = self.customer_limit(catalog, tuning);
        if rate <= 0.0 {
            self.crowd.arrival_progress = FIRST_GUEST;
            return;
        }
        self.visit_of_a_vip(catalog, tuning, perks, covered, clock, dice, events);
        let here = self.crowd.customers.len();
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
                let (average, _) = self.play_prices(catalog, perks);
                let base = (average * tuning.plays_wanted * tuning.overflow_share).round() as i64;
                let paid = (base as f32 * self.ledger.boost_mult()).round() as i64;
                self.credit_income(LedgerReason::Play, paid, base);
                self.xp += tuning.xp_play;
            }
            return;
        }
        self.crowd.arrival_progress += rate / 60.0 * dt;
        if self.crowd.arrival_progress < 1.0 {
            return;
        }
        self.crowd.arrival_progress -= 1.0;
        let roll = dice.roll();
        let archetype = if roll < 0.55 {
            Archetype::Casual
        } else if roll < 0.8 {
            Archetype::Kid
        } else {
            Archetype::Pro
        };
        self.admit(archetype, catalog, tuning, perks, covered, dice);
    }

    /// Plans the visits of the VIP: one at a time, every few minutes, from the level that the
    /// tuning names.
    #[allow(clippy::too_many_arguments)]
    fn visit_of_a_vip(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        if self.level < tuning.vip_level || tuning.vip_interval_seconds == 0 {
            return;
        }
        let wait = u64::from(tuning.vip_interval_seconds) * u64::from(clock.hz);
        if self.crowd.next_vip_tick == 0 {
            self.crowd.next_vip_tick = clock.tick + wait;
            return;
        }
        let room = self.crowd.customers.len() < MAX_WALKERS;
        if clock.tick < self.crowd.next_vip_tick || self.crowd.has_vip() || !room {
            return;
        }
        self.crowd.next_vip_tick = clock.tick + wait;
        if let Some(id) = self.admit(Archetype::Vip, catalog, tuning, perks, covered, dice) {
            let stay = clock.after(tuning.vip_visit_seconds as f32);
            if let Some(vip) = self.crowd.customers.last_mut() {
                vip.leave_by = stay;
                vip.emote = Some((Emote::Vip, clock.after(EMOTE_SECONDS * 2.0)));
            }
            events.push(Event::VipArrived { customer: id });
        }
    }

    /// Lets one guest in from the street. Returns the guest's id, or `None` when no door can be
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
        let path = self.route(covered, &[], street, inner)?;
        let mut pick = |count: usize| ((dice.roll() * count as f32) as usize).min(count - 1);
        let interests = vec![
            INTERESTS[pick(INTERESTS.len())].to_owned(),
            INTERESTS[pick(INTERESTS.len())].to_owned(),
        ];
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
            x: street.x as f32 + 0.5,
            y: street.y as f32 + 0.5,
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

    /// Plans every customer's path again after the layout changed. A customer whose item is
    /// gone, or whose place has moved, picks something else.
    fn replan(&mut self, catalog: &Catalog, covered: &[Tile], clock: Clock) {
        for index in 0..self.crowd.customers.len() {
            let customer = &self.crowd.customers[index];
            let from = customer.tile();
            let goal = match customer.activity {
                Activity::Arriving => self
                    .plot
                    .entrances()
                    .next()
                    .map(|door| street_for(self, door).1),
                Activity::Leaving => customer.path.last().copied(),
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
                _ if customer.activity == Activity::Leaving => customer.path.clear(),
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
        def.interaction_tiles(placed.at, placed.rotation)
            .get(slot as usize)
            .copied()
    }

    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        index: usize,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let dt = 1.0 / clock.hz as f32;
        {
            let customer = &mut self.crowd.customers[index];
            customer.hunger = (customer.hunger + tuning.hunger_per_minute / 60.0 * dt).min(100.0);
            customer.energy = (customer.energy - tuning.energy_per_minute / 60.0 * dt).max(0.0);
            if customer.emote.is_some_and(|(_, until)| clock.tick >= until) {
                customer.emote = None;
            }
            walk(
                &mut customer.x,
                &mut customer.y,
                &mut customer.path,
                &mut customer.facing,
                tuning.customer_speed * dt,
            );
            if customer.is_walking() {
                return;
            }
        }
        match self.crowd.customers[index].activity {
            Activity::Arriving => {
                self.crowd.customers[index].activity = Activity::Choosing {
                    until: clock.after(0.4),
                };
            }
            Activity::Choosing { until } if clock.tick >= until => {
                self.decide(index, catalog, tuning, perks, covered, clock, dice);
            }
            Activity::Choosing { .. } | Activity::Leaving => {}
            Activity::Walking { object, slot } => {
                self.start_use(index, object, slot, catalog, tuning, perks, clock, dice, events);
            }
            Activity::Using { object, until, .. } if clock.tick >= until => {
                self.finish_use(index, object, catalog, tuning, perks, clock, dice, events);
            }
            Activity::Using { .. } => {}
            Activity::Waiting { object, .. } => {
                let id = self.crowd.customers[index].id;
                let first = self.crowd.queue(object).first() == Some(&id);
                let free = self.free_slot(catalog, object);
                let calm = self.staff.host_near(self.crowd.customers[index].tile());
                let customer = &mut self.crowd.customers[index];
                if !calm {
                    customer.patience -=
                        tuning.patience_per_minute / 60.0 * dt * customer.archetype.impatience();
                }
                if customer.patience <= 0.0 {
                    customer.mood = (customer.mood - 20.0).max(0.0);
                    customer.emote = Some((Emote::Angry, clock.after(EMOTE_SECONDS)));
                    customer.activity = Activity::Choosing { until: clock.tick };
                } else if first && free.is_some() {
                    customer.activity = Activity::Choosing { until: clock.tick };
                }
            }
        }
    }

    /// A slot of an item that no customer holds, when the item works.
    fn free_slot(&self, catalog: &Catalog, object: u32) -> Option<u32> {
        let placed = self
            .objects
            .get(object)
            .filter(|placed| placed.condition > 0.0)?;
        let def = catalog.item(&placed.item)?;
        (0..def.capacity).find(|slot| !self.crowd.slot_taken(object, *slot))
    }

    #[allow(clippy::too_many_arguments)]
    fn decide(
        &mut self,
        index: usize,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        clock: Clock,
        dice: &mut dyn Dice,
    ) {
        let guest = &self.crowd.customers[index];
        let out_of_time = guest.leave_by != 0 && clock.tick >= guest.leave_by;
        let choice = if out_of_time {
            let unserved = guest.archetype == Archetype::Vip && !guest.tipped;
            Choice::Leave {
                emote: unserved.then_some(Emote::Angry),
                mood: if unserved { 30.0 } else { 0.0 },
            }
        } else {
            self.choose(index, catalog, tuning, perks, covered, dice)
        };
        let exit = self
            .plot
            .entrances()
            .next()
            .map(|door| street_for(self, door).0);
        let from = self.crowd.customers[index].tile();
        let way_out = exit.and_then(|street| self.route(covered, &[], from, street));
        let customer = &mut self.crowd.customers[index];
        match choice {
            Choice::Use { object, slot, path } => {
                customer.path = path;
                customer.activity = Activity::Walking { object, slot };
            }
            Choice::Wait { object, path } => {
                customer.path = path;
                customer.activity = Activity::Waiting {
                    object,
                    since: clock.tick,
                };
            }
            Choice::Leave { emote, mood } => {
                customer.mood = (customer.mood - mood).max(0.0);
                if customer.plays == 0 {
                    customer.mood = (customer.mood - 30.0).max(0.0);
                }
                let emote = emote.or((customer.plays == 0).then_some(Emote::Angry));
                if let Some(emote) = emote {
                    customer.emote = Some((emote, clock.after(EMOTE_SECONDS)));
                }
                let mood = customer.mood;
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
        let spots = def.interaction_tiles(placed.at, placed.rotation);
        let usable =
            |tile: &Tile| self.plot.has_floor(*tile) && covered.binary_search(tile).is_err();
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
            .flat_map(|spot| spot.neighbours())
            .filter(|tile| usable(tile) && !spots.contains(tile))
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
        for placed in self.objects.iter().filter(|placed| placed.condition > 0.0) {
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

    #[allow(clippy::too_many_arguments)]
    fn start_use(
        &mut self,
        index: usize,
        object: u32,
        slot: u32,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let here = self.crowd.customers[index].tile();
        let ready = self.slot_tile(catalog, object, slot) == Some(here);
        let found = self
            .objects
            .get(object)
            .filter(|placed| ready && placed.condition > 0.0)
            .and_then(|placed| Some((placed.stats(), catalog.item(&placed.item)?)));
        let Some((stats, def)) = found else {
            self.crowd.customers[index].activity = Activity::Choosing { until: clock.tick };
            return;
        };
        let behavior = def.behavior();
        let played = behavior == Some(Behavior::TimedAttraction);
        let bonus = self.combos.bonus(object);
        let staffed = self.staff.serving(object);
        let in_fever = self.hype.in_fever();
        let boost = self.ledger.boost_mult();
        let price = self.price_of(catalog, perks, object);
        let fever = if in_fever { FEVER_PAY } else { 1.0 };
        let mut paid = (price as f32 * fever * boost).round() as i64;
        let wear =
            def.wear_per_use * stats.wear * (1.0 - total(perks, &self.perks, Effect::Wear)).max(0.0);
        let mut seconds = def.duration_seconds / stats.speed * (1.0 + bonus.play_time).max(0.2);
        if played && in_fever {
            seconds *= FEVER_PLAY_TIME;
        }
        if staffed {
            seconds *= (1.0 - amount(perks, Effect::ServiceSpeed)).max(0.2);
        }
        let tickets = self.crowd.customers[index].tickets;
        let mut traded = None;
        if behavior == Some(Behavior::PrizeRedemption) && tickets > 0 {
            let value = tuning.ticket_value
                * (1.0 + bonus.ticket_value)
                * stats.pay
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
        let was = placed.condition;
        placed.condition = (placed.condition - wear).max(0.0);
        if was > 0.0 && placed.condition == 0.0 {
            events.push(Event::Broke {
                name: def.name.clone(),
            });
        }
        let object_at = placed.at;
        let toward = (
            placed.at.x as f32 + 0.5 - (here.x as f32 + 0.5),
            placed.at.y as f32 + 0.5 - (here.y as f32 + 0.5),
        );
        if let Some(base) = traded {
            self.credit_income(LedgerReason::Prize, paid, base);
            self.tickets_redeemed = self.tickets_redeemed.saturating_add(tickets);
            self.hype.add_scaled(REDEEM_HYPE);
            self.xp += tuning.xp_redeem;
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
            self.xp += tuning.xp_play;
            self.hype.on_play(1.0 + bonus.hype);
            events.push(Event::Paid {
                object,
                tile: object_at,
                amount: paid,
            });
        }
        if played && price > 0 {
            let chance = stats.jackpot + total(perks, &self.perks, Effect::Jackpot) + bonus.jackpot;
            if dice.roll() < chance {
                self.last_pop_id += 1;
                self.jackpots += 1;
                self.xp += tuning.xp_jackpot;
                let amount = price * JACKPOT_PAYS;
                self.pops.push(Pop {
                    id: self.last_pop_id,
                    object,
                    tile: object_at,
                    amount,
                    until_tick: clock.after(POP_SECONDS),
                });
                events.push(Event::Jackpot {
                    pop: self.last_pop_id,
                    object,
                    tile: object_at,
                    amount,
                });
            }
        }
        let more_tickets = 1.0 + total(perks, &self.perks, Effect::Tickets);
        let customer = &mut self.crowd.customers[index];
        if traded.is_some() {
            customer.tickets = 0;
            customer.mood = (customer.mood + 8.0).min(100.0);
            customer.emote = Some((Emote::Ticket, clock.after(EMOTE_SECONDS)));
        } else if played && def.tickets_per_use > 0 {
            let won = def.tickets_per_use as f32
                * stats.tickets
                * more_tickets
                * customer.archetype.ticket_mult()
                * if in_fever { FEVER_TICKETS } else { 1.0 };
            customer.tickets = customer.tickets.saturating_add(won.round() as u32);
        }
        customer.spent += if traded.is_some() { 0 } else { price };
        customer.facing = facing_of(toward.0, toward.1);
        customer.activity = Activity::Using {
            object,
            slot,
            until: clock.after(seconds),
        };
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_use(
        &mut self,
        index: usize,
        object: u32,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let here = self.crowd.customers[index].tile();
        let welcome = if self.staff.host_near(here) {
            amount(perks, Effect::Mood)
        } else {
            0.0
        };
        let litter = if self.staff.litter_near(here) {
            crate::staff::LITTER_MOOD
        } else {
            0.0
        };
        let around = welcome - litter + self.vibe_bonus(catalog) + self.combos.bonus(object).mood;
        let found = self.objects.get(object).and_then(|placed| {
            let extra = around + placed.price_mood();
            Some((placed.condition, extra, catalog.item(&placed.item)?))
        });
        let mut ate = false;
        let customer = &mut self.crowd.customers[index];
        if let Some((condition, extra, def)) = found {
            let liked = def.tags.iter().any(|tag| customer.interests.contains(tag));
            customer.fun = (customer.fun + def.gives_fun).min(100.0);
            customer.hunger = (customer.hunger - def.gives_food).max(0.0);
            customer.energy = (customer.energy + def.gives_rest).min(100.0);
            match def.behavior() {
                Some(Behavior::TimedAttraction) => {
                    customer.hunger = (customer.hunger + tuning.hunger_per_play).min(100.0);
                    customer.energy = (customer.energy - tuning.energy_per_play).max(0.0);
                }
                Some(Behavior::FoodService) => {
                    customer.fun = (customer.fun - tuning.second_wind_food).max(0.0);
                    ate = true;
                }
                Some(Behavior::Seating | Behavior::Restroom) => {
                    customer.fun = (customer.fun - tuning.second_wind_rest).max(0.0);
                }
                _ => {}
            }
            customer.patience = (customer.patience + 20.0).min(100.0);
            let delight = 6.0 + 6.0 * condition + if liked { 4.0 } else { 0.0 } + extra;
            customer.mood = (customer.mood + delight).clamp(0.0, 100.0);
            customer.plays += 1;
            if liked || customer.mood >= 85.0 {
                customer.emote = Some((Emote::Heart, clock.after(EMOTE_SECONDS)));
            }
        }
        customer.activity = Activity::Choosing {
            until: clock.after(0.5),
        };
        let vip_done = customer.archetype == Archetype::Vip
            && !customer.tipped
            && customer.plays >= tuning.vip_plays;
        if vip_done {
            customer.tipped = true;
            customer.leave_by = clock.tick;
            customer.mood = 100.0;
        }
        if ate && dice.roll() < tuning.litter_chance {
            self.staff.drop_litter(here, tuning.max_litter);
        }
        if vip_done {
            let tip = tuning
                .vip_min_tip
                .max(2 * self.ledger.base_income_per_minute);
            self.credit_cash(LedgerReason::Tip, tip);
            self.credit_tokens(LedgerReason::Tip, 1);
            self.hype.add(15.0);
            self.xp += tuning.xp_vip;
            self.vips_served += 1;
            self.dirty += 1;
            events.push(Event::VipServed { tile: here, tip });
        }
    }
}
