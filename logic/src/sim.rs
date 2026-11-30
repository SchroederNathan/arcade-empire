//! One tick of the arcade: customers arrive, choose, walk, play, pay and leave, and the
//! money and the experience follow.
use crate::arcade::Arcade;
use crate::catalog::{Behavior, Catalog, ItemDef};
use crate::crowd::{Activity, Customer, INTERESTS, LOOKS};
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::objects::Placed;
use crate::path::Ground;
use crate::perks::{total, wages, Effect, Perks};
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
    fn after(&self, seconds: f32) -> u64 {
        self.tick + (seconds * self.hz as f32).round().max(1.0) as u64
    }
}

/// Something the player should hear about.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    LevelUp { level: u32 },
    Broke { name: String },
    Paid { object: u32, tile: Tile, amount: i64 },
}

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
    Leave,
}

fn facing_of(dx: f32, dy: f32) -> Rotation {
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

/// The tile on the plot border that a customer walks in from to reach a door.
fn street_for(arcade: &Arcade, door: Edge) -> (Tile, Tile) {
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
        Behavior::TimedAttraction | Behavior::PrizeRedemption => {
            let want = (100.0 - customer.fun) / 100.0;
            if want < BORED_BELOW {
                return 0.0;
            }
            let taste = if liked { 1.5 } else { 1.0 };
            def.appeal as f32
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

    /// Customers that arrive each minute at the present appeal and satisfaction.
    pub fn arrivals_per_minute(&self, catalog: &Catalog, tuning: &Tuning, perks: &Perks) -> f32 {
        let mut appeal = 0.0;
        let mut attractions = 0;
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            appeal += def.decoration as f32 * 0.25;
            if def.behavior() != Some(Behavior::Decoration) && placed.condition > 0.0 {
                appeal += def.appeal as f32;
                attractions += 1;
            }
        }
        if attractions == 0 || self.plot.entrances().next().is_none() {
            return 0.0;
        }
        let mood = 0.5 + self.crowd.satisfaction / 100.0;
        let drawn = 1.0 + total(perks, &self.perks, Effect::Arrivals);
        (tuning.arrivals_per_appeal * appeal * mood * drawn).min(tuning.max_arrivals_per_minute)
    }

    /// The most customers that the arcade holds at once.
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

    /// A path between two tiles. Items block it, and standing customers make it dearer.
    fn route(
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
        clock: Clock,
        dice: &mut dyn Dice,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let dt = 1.0 / clock.hz as f32;
        let covered = self.objects.covered(catalog, None);
        if self.paths_revision != self.revision {
            self.paths_revision = self.revision;
            self.replan(catalog, &covered, clock);
        }
        self.arrive(catalog, tuning, perks, &covered, dt, dice);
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
        let mending = total(perks, &self.perks, Effect::Repair) * dt;
        if mending > 0.0 {
            let worst = self
                .objects
                .iter()
                .filter(|placed| placed.condition < 1.0)
                .min_by(|a, b| a.condition.total_cmp(&b.condition).then(a.id.cmp(&b.id)))
                .map(|placed| placed.id);
            if let Some(placed) = worst.and_then(|id| self.objects.get_mut(id)) {
                placed.condition = (placed.condition + mending).min(1.0);
            }
        }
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
            let due = upkeep + wages(perks, &self.perks);
            let paid = due.min(self.cash.max(0));
            self.cash -= paid;
            self.last_income = self.minute_income;
            self.last_expense = self.minute_expense + paid;
            self.minute_income = 0;
            self.minute_expense = 0;
        }
        while self.level < tuning.max_level && self.xp >= self.xp_needed(tuning) {
            self.xp -= self.xp_needed(tuning);
            self.level += 1;
            events.push(Event::LevelUp { level: self.level });
        }
        events
    }

    fn arrive(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        covered: &[Tile],
        dt: f32,
        dice: &mut dyn Dice,
    ) {
        let rate = self.arrivals_per_minute(catalog, tuning, perks);
        if rate <= 0.0 || self.crowd.customers.len() >= self.customer_limit(catalog, tuning) {
            self.crowd.arrival_progress = 0.0;
            return;
        }
        self.crowd.arrival_progress += rate / 60.0 * dt;
        if self.crowd.arrival_progress < 1.0 {
            return;
        }
        self.crowd.arrival_progress -= 1.0;
        let Some(door) = self.plot.entrances().next() else {
            return;
        };
        let (street, inner) = street_for(self, door);
        let Some(path) = self.route(covered, &[], street, inner) else {
            return;
        };
        let mut pick = |count: usize| ((dice.roll() * count as f32) as usize).min(count - 1);
        let interests = vec![
            INTERESTS[pick(INTERESTS.len())].to_owned(),
            INTERESTS[pick(INTERESTS.len())].to_owned(),
        ];
        let look = pick(LOOKS as usize) as u32;
        let wealth = tuning.base_budget + tuning.budget_per_level * (i64::from(self.level) - 1);
        let richer = 1.0 + total(perks, &self.perks, Effect::Budget);
        self.crowd.last_id += 1;
        self.crowd.customers.push(Customer {
            id: self.crowd.last_id,
            x: street.x as f32 + 0.5,
            y: street.y as f32 + 0.5,
            path,
            facing: Rotation::new(2),
            activity: Activity::Arriving,
            fun: 10.0 + dice.roll() * 20.0,
            hunger: dice.roll() * 50.0,
            energy: 60.0 + dice.roll() * 40.0,
            patience: 100.0,
            budget: ((wealth as f32 + dice.roll() * tuning.base_budget as f32) * richer) as i64,
            spent: 0,
            interests,
            look,
            mood: 50.0,
            plays: 0,
        });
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
            let mut reach = tuning.customer_speed * dt;
            while reach > 0.0 {
                let Some(next) = customer.path.first().copied() else {
                    break;
                };
                let (dx, dy) = (
                    next.x as f32 + 0.5 - customer.x,
                    next.y as f32 + 0.5 - customer.y,
                );
                let distance = (dx * dx + dy * dy).sqrt();
                if distance > 1e-4 {
                    customer.facing = facing_of(dx, dy);
                }
                if distance <= reach {
                    customer.x = next.x as f32 + 0.5;
                    customer.y = next.y as f32 + 0.5;
                    customer.path.remove(0);
                    reach -= distance;
                } else {
                    customer.x += dx / distance * reach;
                    customer.y += dy / distance * reach;
                    reach = 0.0;
                }
            }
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
                self.start_use(index, object, slot, catalog, perks, clock, events);
            }
            Activity::Using { object, until, .. } if clock.tick >= until => {
                self.finish_use(index, object, catalog, perks, clock);
            }
            Activity::Using { .. } => {}
            Activity::Waiting { object, .. } => {
                let id = self.crowd.customers[index].id;
                let first = self.crowd.queue(object).first() == Some(&id);
                let free = self.free_slot(catalog, object);
                let customer = &mut self.crowd.customers[index];
                customer.patience -= tuning.patience_per_minute / 60.0 * dt;
                if customer.patience <= 0.0 {
                    customer.mood = (customer.mood - 20.0).max(0.0);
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
        let choice = self.choose(index, catalog, tuning, perks, covered, dice);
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
            Choice::Leave => {
                if customer.plays == 0 {
                    customer.mood = (customer.mood - 30.0).max(0.0);
                }
                let mood = customer.mood;
                customer.path = way_out.unwrap_or_default();
                customer.activity = Activity::Leaving;
                self.crowd.satisfaction = self.crowd.satisfaction * 0.9 + mood * 0.1;
                self.crowd.served += 1;
            }
        }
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
        let mut wanted: Vec<(f32, &Placed, &ItemDef)> = Vec::new();
        for placed in self.objects.iter().filter(|placed| placed.condition > 0.0) {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            let Some(behavior) = def.behavior() else {
                continue;
            };
            if customer.spent + self.price_of(catalog, perks, placed.id) > customer.budget {
                continue;
            }
            let want = desire(def, behavior, placed, customer);
            if want <= 0.0 {
                continue;
            }
            let far = ((placed.at.x - from.x).abs() + (placed.at.y - from.y).abs()) as f32;
            wanted.push((want - 0.4 * far + dice.roll() * 3.0, placed, def));
        }
        wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        for (_, placed, def) in &wanted {
            let spots = def.interaction_tiles(placed.at, placed.rotation);
            let usable =
                |tile: &Tile| self.plot.has_floor(*tile) && covered.binary_search(tile).is_err();
            let free = (0..def.capacity).find(|slot| {
                !self.crowd.slot_taken(placed.id, *slot) && usable(&spots[*slot as usize])
            });
            if let Some(slot) = free {
                if let Some(path) = self.route(covered, &standing, from, spots[slot as usize]) {
                    return Choice::Use {
                        object: placed.id,
                        slot,
                        path,
                    };
                }
                continue;
            }
            let queue = self.crowd.queue(placed.id);
            if customer.patience <= 0.0 || queue.len() >= tuning.max_queue as usize {
                continue;
            }
            let beside = spots
                .iter()
                .flat_map(|spot| spot.neighbours())
                .filter(|tile| usable(tile) && !spots.contains(tile))
                .find_map(|tile| self.route(covered, &standing, from, tile));
            if let Some(path) = beside {
                return Choice::Wait {
                    object: placed.id,
                    path,
                };
            }
        }
        Choice::Leave
    }

    #[allow(clippy::too_many_arguments)]
    fn start_use(
        &mut self,
        index: usize,
        object: u32,
        slot: u32,
        catalog: &Catalog,
        perks: &Perks,
        clock: Clock,
        events: &mut Vec<Event>,
    ) {
        let here = self.crowd.customers[index].tile();
        let ready = self.slot_tile(catalog, object, slot) == Some(here);
        let def = self
            .objects
            .get(object)
            .filter(|placed| ready && placed.condition > 0.0)
            .and_then(|placed| catalog.item(&placed.item));
        let Some(def) = def else {
            self.crowd.customers[index].activity = Activity::Choosing { until: clock.tick };
            return;
        };
        let price = self.price_of(catalog, perks, object);
        let wear = def.wear_per_use * (1.0 - total(perks, &self.perks, Effect::Wear)).max(0.0);
        let served = matches!(
            def.behavior(),
            Some(Behavior::FoodService | Behavior::PrizeRedemption)
        );
        let quicker = if served {
            (1.0 - total(perks, &self.perks, Effect::ServiceSpeed)).max(0.2)
        } else {
            1.0
        };
        let Some(placed) = self.objects.get_mut(object) else {
            return;
        };
        placed.uses += 1;
        placed.earned += price;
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
        self.cash += price;
        self.minute_income += price;
        self.xp += price as f32;
        if price > 0 {
            events.push(Event::Paid {
                object,
                tile: object_at,
                amount: price,
            });
        }
        let customer = &mut self.crowd.customers[index];
        customer.spent += price;
        customer.facing = facing_of(toward.0, toward.1);
        customer.activity = Activity::Using {
            object,
            slot,
            until: clock.after(def.duration_seconds * quicker),
        };
    }

    fn finish_use(
        &mut self,
        index: usize,
        object: u32,
        catalog: &Catalog,
        perks: &Perks,
        clock: Clock,
    ) {
        let welcome = total(perks, &self.perks, Effect::Mood);
        let found = self.objects.get(object).and_then(|placed| {
            let extra = welcome + placed.price_mood();
            Some((placed.condition, extra, catalog.item(&placed.item)?))
        });
        let customer = &mut self.crowd.customers[index];
        if let Some((condition, extra, def)) = found {
            let liked = def.tags.iter().any(|tag| customer.interests.contains(tag));
            customer.fun = (customer.fun + def.gives_fun).min(100.0);
            customer.hunger = (customer.hunger - def.gives_food).max(0.0);
            customer.energy = (customer.energy + def.gives_rest).min(100.0);
            customer.patience = (customer.patience + 20.0).min(100.0);
            let delight = 6.0 + 6.0 * condition + if liked { 4.0 } else { 0.0 } + extra;
            customer.mood = (customer.mood + delight).clamp(0.0, 100.0);
            customer.plays += 1;
        }
        customer.activity = Activity::Choosing {
            until: clock.after(0.5),
        };
    }
}
