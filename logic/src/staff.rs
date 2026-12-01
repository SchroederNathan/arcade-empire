//! The staff who walk the floor, and the litter that they sweep.
//!
//! Each hired level of a staff perk is one person. A technician walks to the most worn machine
//! and repairs it. A host stands by the longest queue. A cashier staffs the busiest counter. A
//! cleaner sweeps litter. A manager patrols.
use crate::arcade::Arcade;
use crate::catalog::{Behavior, Catalog};
use crate::grid::{Rotation, Tile};
use crate::perks::{count, Effect, Owned, Perks};
use crate::sim::{street_for, walk, Clock, Dice, Event};
use exact_game::Data;

/// Tiles per second.
pub const SPEED: f32 = 3.0;
/// A technician repairs a machine whose condition is below this.
pub const REPAIR_BELOW: f32 = 0.65;
pub const REPAIR_SECONDS: f32 = 3.5;
pub const SWEEP_SECONDS: f32 = 1.5;
/// How far a host calms a queue and litter spoils a play, in tiles, diagonals included.
pub const REACH: i32 = 2;
/// The share of extra takings at a counter with a cashier.
pub const CASHIER_PAY: f32 = 0.15;
/// The mood that litter nearby takes from a play.
pub const LITTER_MOOD: f32 = 2.0;
/// Ticks between two looks for work by an idle member of staff.
const THINK_TICKS: u64 = 30;
/// Seconds before a cashier checks for a busier counter, and a host for a longer queue.
const RECHECK_SECONDS: u32 = 10;
const GREET_SECONDS: u32 = 2;
const PATROL_PAUSE_SECONDS: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Data)]
pub enum StaffRole {
    #[default]
    Technician,
    Host,
    Cashier,
    Cleaner,
    Manager,
}

impl StaffRole {
    pub const ALL: [StaffRole; 5] = [
        Self::Technician,
        Self::Host,
        Self::Cashier,
        Self::Cleaner,
        Self::Manager,
    ];

    /// The perk effect whose levels are this role's head count.
    pub fn effect(self) -> Effect {
        match self {
            Self::Technician => Effect::Repair,
            Self::Host => Effect::Mood,
            Self::Cashier => Effect::ServiceSpeed,
            Self::Cleaner => Effect::Clean,
            Self::Manager => Effect::OfflineRate,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Technician => "technician",
            Self::Host => "host",
            Self::Cashier => "cashier",
            Self::Cleaner => "cleaner",
            Self::Manager => "manager",
        }
    }
}

/// What a member of staff is doing. A job that names a target claims it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum StaffJob {
    #[default]
    Idle,
    Repair {
        object: u32,
    },
    Greet {
        object: u32,
    },
    Serve {
        object: u32,
    },
    Sweep {
        litter: u32,
    },
    Patrol,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct StaffMember {
    pub id: u32,
    pub role: StaffRole,
    /// The floor position in tile units. A tile's centre is at `+ 0.5`.
    pub x: f32,
    pub y: f32,
    /// The tiles still to walk, next first.
    pub path: Vec<Tile>,
    pub facing: Rotation,
    pub job: StaffJob,
    /// Ticks spent at the job's place.
    pub work_ticks: u32,
}

impl StaffMember {
    pub fn tile(&self) -> Tile {
        Tile::new(self.x.floor() as i32, self.y.floor() as i32)
    }

    /// At the job's place and at work, as opposed to walking there.
    pub fn is_working(&self) -> bool {
        self.path.is_empty() && self.job != StaffJob::Idle
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Litter {
    pub id: u32,
    pub tile: Tile,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Staff {
    pub members: Vec<StaffMember>,
    pub litter: Vec<Litter>,
    pub last_id: u32,
    pub last_litter_id: u32,
}

fn within(a: Tile, b: Tile, reach: i32) -> bool {
    (a.x - b.x).abs().max((a.y - b.y).abs()) <= reach
}

impl Staff {
    pub fn count(&self, role: StaffRole) -> usize {
        self.members.iter().filter(|member| member.role == role).count()
    }

    /// Makes the people on the floor match the hired levels. A new member starts at `spawn`; the
    /// newest member of a role leaves first.
    pub fn sync_from_perks(&mut self, perks: &Perks, owned: &[Owned], spawn: Option<Tile>) {
        for role in StaffRole::ALL {
            let wanted = count(perks, owned, role.effect()) as usize;
            while self.count(role) > wanted {
                let newest = self
                    .members
                    .iter()
                    .rposition(|member| member.role == role)
                    .unwrap_or(0);
                self.members.remove(newest);
            }
            let Some(spawn) = spawn else {
                continue;
            };
            while self.count(role) < wanted {
                self.last_id += 1;
                self.members.push(StaffMember {
                    id: self.last_id,
                    role,
                    x: spawn.x as f32 + 0.5,
                    y: spawn.y as f32 + 0.5,
                    ..StaffMember::default()
                });
            }
        }
    }

    /// Whether a host stands within reach of a tile.
    pub fn host_near(&self, tile: Tile) -> bool {
        self.members.iter().any(|member| {
            member.role == StaffRole::Host
                && member.path.is_empty()
                && within(member.tile(), tile, REACH)
        })
    }

    /// Whether a cashier is at work at an item.
    pub fn serving(&self, object: u32) -> bool {
        self.members.iter().any(|member| {
            member.job == StaffJob::Serve { object } && member.path.is_empty()
        })
    }

    pub fn litter_near(&self, tile: Tile) -> bool {
        self.litter.iter().any(|litter| within(litter.tile, tile, REACH))
    }

    /// Leaves litter on a tile, when the tile has none and the floor has room for more.
    pub fn drop_litter(&mut self, tile: Tile, most: u32) -> bool {
        if self.litter.len() >= most as usize || self.litter.iter().any(|l| l.tile == tile) {
            return false;
        }
        self.last_litter_id += 1;
        self.litter.push(Litter {
            id: self.last_litter_id,
            tile,
        });
        true
    }

    /// Sends everyone to look for work again. A layout change calls it.
    pub fn stand_down(&mut self) {
        for member in &mut self.members {
            member.path.clear();
            member.job = StaffJob::Idle;
            member.work_ticks = 0;
        }
    }

    fn claimed(&self, job: StaffJob, except: usize) -> bool {
        self.members
            .iter()
            .enumerate()
            .any(|(index, member)| index != except && member.job == job)
    }
}

impl Arcade {
    /// Advances the staff by one tick.
    pub(crate) fn step_staff(
        &mut self,
        catalog: &Catalog,
        perks: &Perks,
        covered: &[Tile],
        clock: Clock,
        dice: &mut dyn Dice,
        events: &mut Vec<Event>,
    ) {
        let spawn = self
            .plot
            .entrances()
            .next()
            .map(|door| street_for(self, door).1);
        self.staff.sync_from_perks(perks, &self.perks, spawn);
        let reach = SPEED / clock.hz as f32;
        let ticks = |seconds: f32| (seconds * clock.hz as f32).round() as u32;
        for index in 0..self.staff.members.len() {
            let member = &mut self.staff.members[index];
            walk(
                &mut member.x,
                &mut member.y,
                &mut member.path,
                &mut member.facing,
                reach,
            );
            if !member.path.is_empty() {
                continue;
            }
            member.work_ticks = member.work_ticks.saturating_add(1);
            let (id, job, worked) = (member.id, member.job, member.work_ticks);
            let mut done = false;
            match job {
                StaffJob::Idle => {
                    if (clock.tick + u64::from(id) * 7) % THINK_TICKS == 0 {
                        self.find_work(index, catalog, covered, dice);
                    }
                }
                StaffJob::Repair { object } => match self.objects.get_mut(object) {
                    Some(placed) if worked >= ticks(REPAIR_SECONDS) => {
                        placed.condition = 1.0;
                        events.push(Event::Fixed {
                            object,
                            tile: placed.at,
                        });
                        done = true;
                    }
                    Some(_) => {}
                    None => done = true,
                },
                StaffJob::Sweep { litter } => {
                    let there = self.staff.litter.iter().any(|l| l.id == litter);
                    if !there || worked >= ticks(SWEEP_SECONDS) {
                        self.staff.litter.retain(|l| l.id != litter);
                        done = true;
                    }
                }
                StaffJob::Greet { object } => {
                    let recheck = worked % (GREET_SECONDS * clock.hz) == 0;
                    done = recheck && self.crowd.queue(object).is_empty();
                }
                StaffJob::Serve { object } => {
                    if self.objects.get(object).is_none() {
                        done = true;
                    } else if worked >= RECHECK_SECONDS * clock.hz {
                        self.staff.members[index].work_ticks = 0;
                        self.find_work(index, catalog, covered, dice);
                    }
                }
                StaffJob::Patrol => done = worked >= PATROL_PAUSE_SECONDS * clock.hz,
            }
            if done {
                let member = &mut self.staff.members[index];
                member.job = StaffJob::Idle;
                member.work_ticks = 0;
            }
        }
    }

    /// A floor tile beside an item where staff can stand. A cashier stands off the customers'
    /// places when the counter has another side.
    fn post_at(
        &self,
        catalog: &Catalog,
        covered: &[Tile],
        object: u32,
        behind: bool,
        from: Tile,
    ) -> Option<Vec<Tile>> {
        let placed = self.objects.get(object)?;
        let def = catalog.item(&placed.item)?;
        let free = |tile: &Tile| self.plot.has_floor(*tile) && covered.binary_search(tile).is_err();
        let spots = def.interaction_tiles(placed.at, placed.rotation);
        let mut places: Vec<Tile> = Vec::new();
        if behind {
            let mut around: Vec<Tile> = def
                .tiles(placed.at, placed.rotation)
                .flat_map(|tile| tile.neighbours())
                .filter(|tile| free(tile) && !spots.contains(tile))
                .collect();
            around.sort_unstable();
            around.dedup();
            places.extend(around);
        }
        places.extend(spots.iter().copied().filter(|tile| free(tile)));
        places
            .into_iter()
            .find_map(|tile| self.route(covered, &[], from, tile))
    }

    /// Gives an idle member of staff the best job for the role, when one exists and the member
    /// can walk to it.
    fn find_work(&mut self, index: usize, catalog: &Catalog, covered: &[Tile], dice: &mut dyn Dice) {
        let member = &self.staff.members[index];
        let (role, from, current) = (member.role, member.tile(), member.job);
        let assignment: Option<(StaffJob, Vec<Tile>)> = match role {
            StaffRole::Technician => {
                let mut worn: Vec<(f32, u32)> = self
                    .objects
                    .iter()
                    .filter(|placed| placed.condition < REPAIR_BELOW)
                    .filter(|placed| catalog.item(&placed.item).is_some_and(|def| def.earns()))
                    .filter(|placed| {
                        let job = StaffJob::Repair { object: placed.id };
                        !self.staff.claimed(job, index)
                    })
                    .map(|placed| (placed.condition, placed.id))
                    .collect();
                worn.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                worn.into_iter().find_map(|(_, object)| {
                    let path = self.post_at(catalog, covered, object, false, from)?;
                    Some((StaffJob::Repair { object }, path))
                })
            }
            StaffRole::Cleaner => {
                let mut litter: Vec<(i32, u32, Tile)> = self
                    .staff
                    .litter
                    .iter()
                    .filter(|l| !self.staff.claimed(StaffJob::Sweep { litter: l.id }, index))
                    .map(|l| {
                        let far = (l.tile.x - from.x).abs() + (l.tile.y - from.y).abs();
                        (far, l.id, l.tile)
                    })
                    .collect();
                litter.sort_unstable();
                litter.into_iter().find_map(|(_, id, tile)| {
                    let path = self.route(covered, &[], from, tile)?;
                    Some((StaffJob::Sweep { litter: id }, path))
                })
            }
            StaffRole::Host => {
                let mut queues: Vec<(usize, u32)> = self
                    .objects
                    .iter()
                    .map(|placed| (self.crowd.queue(placed.id).len(), placed.id))
                    .filter(|(waiting, object)| {
                        *waiting > 0 && !self.staff.claimed(StaffJob::Greet { object: *object }, index)
                    })
                    .collect();
                queues.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                queues.into_iter().find_map(|(_, object)| {
                    let first = *self.crowd.queue(object).first()?;
                    let waiter = self.crowd.get(first)?;
                    let stands = waiter.path.last().copied().unwrap_or(waiter.tile());
                    let path = stands
                        .neighbours()
                        .into_iter()
                        .filter(|tile| {
                            self.plot.has_floor(*tile) && covered.binary_search(tile).is_err()
                        })
                        .find_map(|tile| self.route(covered, &[], from, tile))?;
                    Some((StaffJob::Greet { object }, path))
                })
            }
            StaffRole::Cashier => {
                let mut counters: Vec<(usize, u32, u32)> = self
                    .objects
                    .iter()
                    .filter(|placed| {
                        catalog.item(&placed.item).is_some_and(|def| {
                            matches!(
                                def.behavior(),
                                Some(Behavior::FoodService | Behavior::PrizeRedemption)
                            )
                        })
                    })
                    .filter(|placed| {
                        !self.staff.claimed(StaffJob::Serve { object: placed.id }, index)
                    })
                    .map(|placed| {
                        let busy = self.crowd.users(placed.id) + self.crowd.queue(placed.id).len();
                        (busy, placed.uses, placed.id)
                    })
                    .collect();
                counters.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
                counters.into_iter().find_map(|(_, _, object)| {
                    let job = StaffJob::Serve { object };
                    if current == job {
                        return Some((job, Vec::new()));
                    }
                    let path = self.post_at(catalog, covered, object, true, from)?;
                    Some((job, path))
                })
            }
            StaffRole::Manager => {
                let floor: Vec<Tile> = self
                    .plot
                    .tiles()
                    .filter(|tile| self.plot.has_floor(*tile) && covered.binary_search(tile).is_err())
                    .collect();
                let pick = ((dice.roll() * floor.len() as f32) as usize).min(floor.len().max(1) - 1);
                floor.get(pick).and_then(|tile| {
                    let path = self.route(covered, &[], from, *tile)?;
                    Some((StaffJob::Patrol, path))
                })
            }
        };
        let member = &mut self.staff.members[index];
        match assignment {
            Some((job, path)) => {
                if job != current || !path.is_empty() {
                    member.work_ticks = 0;
                }
                member.job = job;
                member.path = path;
            }
            None if current != StaffJob::Idle => {
                member.job = StaffJob::Idle;
                member.work_ticks = 0;
            }
            None => {}
        }
    }
}
