//! Recent activity per machine, independent of lifetime sales and offline income.
//! Sample the number of occupied places once a second. Never count reservations
//! on the walk over. The rolling minute begins again when a location is loaded.
use crate::catalog::Catalog;
use crate::crowd::{Activity, Crowd, Emote};
use crate::objects::Objects;
use exact_game::Data;

const WINDOW: usize = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Performance {
    pub seconds: u32,
    pub uses: u32,
    pub gross: i64,
    pub upkeep: i64,
    pub repairs: i64,
    /// Machine contribution before shared staff costs, tips and jackpots.
    pub profit: i64,
    pub busy_pct: u32,
}

/// Return the newest 60 samples. Their order doesn't matter for a sum.
fn record<T>(samples: &mut Vec<T>, next: &mut u32, sample: T) {
    if samples.len() < WINDOW {
        samples.push(sample);
    } else {
        samples[*next as usize] = sample;
        *next = (*next + 1) % WINDOW as u32;
    }
}

#[derive(Clone, Copy, Default, Data)]
struct Sample {
    uses: u32,
    sales: i64,
    parts: i64,
    occupied: u32,
    upkeep_rate: i64,
}

#[derive(Default, Data)]
struct Machine {
    id: u32,
    pending: Sample,
    samples: Vec<Sample>,
    next: u32,
    report: Performance,
}

impl Machine {
    fn sample(&mut self, capacity: u32) {
        record(
            &mut self.samples,
            &mut self.next,
            std::mem::take(&mut self.pending),
        );
        let mut total = Sample::default();
        for sample in &self.samples {
            total.uses += sample.uses;
            total.sales += sample.sales;
            total.parts += sample.parts;
            total.occupied += sample.occupied;
            total.upkeep_rate += sample.upkeep_rate;
        }
        let seconds = self.samples.len() as u32;
        // Spread the minute bill across the seconds a machine actually stood.
        // This also handles upgrades and new machines in the middle of a minute.
        let upkeep = (total.upkeep_rate + 30) / 60;
        let slots = (capacity * seconds).max(1);
        self.report = Performance {
            seconds,
            uses: total.uses,
            gross: total.sales,
            upkeep,
            repairs: total.parts,
            profit: total.sales - total.parts - upkeep,
            busy_pct: (100 * total.occupied + slots / 2) / slots,
        };
    }
}

/// Counts events once at the source, even if an emote stays visible for many ticks.
#[derive(Clone, Copy, Default, Data)]
pub struct Reactions {
    pub hungry: u32,
    pub tired: u32,
    pub no_prizes: u32,
    pub no_plays: u32,
    pub lost_patience: u32,
    pub happy: u32,
}

#[derive(Default, Data)]
pub struct Insights {
    machines: Vec<Machine>,
    pending: Reactions,
    reactions: Vec<Reactions>,
    next: u32,
    pub feedback: Reactions,
}

impl Insights {
    fn machine(&mut self, id: u32) -> &mut Machine {
        let at = self
            .machines
            .binary_search_by_key(&id, |m| m.id)
            .unwrap_or_else(|at| {
                self.machines.insert(
                    at,
                    Machine {
                        id,
                        ..Machine::default()
                    },
                );
                at
            });
        &mut self.machines[at]
    }

    pub fn performance(&self, id: u32) -> Performance {
        self.machines
            .binary_search_by_key(&id, |m| m.id)
            .map(|at| self.machines[at].report)
            .unwrap_or_default()
    }

    pub(crate) fn sale(&mut self, id: u32, amount: i64) {
        let pending = &mut self.machine(id).pending;
        pending.sales += amount;
        pending.uses += 1;
    }

    pub(crate) fn repair(&mut self, id: u32, cost: i64) {
        self.machine(id).pending.parts += cost;
    }

    pub(crate) fn quit_queue(&mut self) {
        self.pending.lost_patience += 1;
    }

    pub(crate) fn departure(&mut self, emote: Option<Emote>, plays: u32, mood: f32) {
        match emote {
            Some(Emote::Hungry) => self.pending.hungry += 1,
            Some(Emote::Tired) => self.pending.tired += 1,
            Some(Emote::NoPrizes) => self.pending.no_prizes += 1,
            _ if plays == 0 => self.pending.no_plays += 1,
            _ if mood >= 80.0 => self.pending.happy += 1,
            _ => {}
        }
    }

    pub(crate) fn sample(&mut self, objects: &Objects, catalog: &Catalog, crowd: &Crowd) {
        self.machines.retain(|m| objects.get(m.id).is_some());
        for guest in &crowd.customers {
            if let Activity::Using { object, .. } = guest.activity {
                if guest.path.is_empty()
                    && objects
                        .get(object)
                        .and_then(|p| catalog.item(&p.item))
                        .is_some_and(|d| d.earns())
                {
                    self.machine(object).pending.occupied += 1;
                }
            }
        }
        for item in objects.iter() {
            let Some(def) = catalog.item(&item.item).filter(|def| def.earns()) else {
                continue;
            };
            let machine = self.machine(item.id);
            machine.pending.upkeep_rate = item.upkeep_per_minute(def);
            machine.sample(def.capacity);
        }
        record(
            &mut self.reactions,
            &mut self.next,
            std::mem::take(&mut self.pending),
        );
        let mut total = Reactions::default();
        for r in &self.reactions {
            total.hungry += r.hungry;
            total.tired += r.tired;
            total.no_prizes += r.no_prizes;
            total.no_plays += r.no_plays;
            total.lost_patience += r.lost_patience;
            total.happy += r.happy;
        }
        self.feedback = total;
    }
}
