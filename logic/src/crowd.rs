//! The customers: who is in the arcade, what each one wants, and what each one is doing.
use crate::grid::{Rotation, Tile};
use exact_game::Data;

/// What a customer is doing. An activity that names an item and a slot holds that slot: no
/// other record of the reservation exists, so the two cannot disagree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub enum Activity {
    /// Walking in from the street.
    #[default]
    Arriving,
    /// Standing still until `until`, then picking what to do next.
    Choosing { until: u64 },
    /// Walking to a reserved place at an item.
    Walking { object: u32, slot: u32 },
    /// Using an item until `until`.
    Using { object: u32, slot: u32, until: u64 },
    /// Waiting for a place at a busy item since `since`.
    Waiting { object: u32, since: u64 },
    /// Walking out to the street.
    Leaving,
}

impl Activity {
    /// The item and slot that the customer holds.
    pub fn holds(&self) -> Option<(u32, u32)> {
        match *self {
            Self::Walking { object, slot } | Self::Using { object, slot, .. } => {
                Some((object, slot))
            }
            _ => None,
        }
    }
}

/// The kind of guest. It sets how much money the guest brings and how the guest behaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Archetype {
    #[default]
    Casual,
    /// Brings less money, loses patience sooner and wins more tickets.
    Kid,
    /// Brings more money and waits longer.
    Pro,
    /// A rare guest in gold. Serve a VIP a few plays within the visit for a large tip.
    Vip,
}

impl Archetype {
    /// What the guest's money is multiplied by.
    pub fn budget_mult(self) -> f32 {
        match self {
            Self::Casual => 1.0,
            Self::Kid => 0.6,
            Self::Pro => 1.6,
            Self::Vip => 6.0,
        }
    }

    /// What the guest's loss of patience in a queue is multiplied by.
    pub fn impatience(self) -> f32 {
        match self {
            Self::Kid => 1.4,
            Self::Pro => 0.7,
            Self::Casual | Self::Vip => 1.0,
        }
    }

    /// What the guest's tickets are multiplied by.
    pub fn ticket_mult(self) -> f32 {
        match self {
            Self::Kid => 1.25,
            _ => 1.0,
        }
    }
}

/// What a guest shows above the head for a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Emote {
    #[default]
    Heart,
    Hungry,
    Tired,
    Angry,
    Vip,
    /// The guest has tickets and found no prize counter.
    NoPrizes,
    Ticket,
}

/// Seconds that an emote stays.
pub const EMOTE_SECONDS: f32 = 2.5;

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Customer {
    pub id: u32,
    /// The floor position in tile units. A tile's centre is at `+ 0.5`.
    pub x: f32,
    pub y: f32,
    /// The tiles still to walk, next first.
    pub path: Vec<Tile>,
    pub facing: Rotation,
    pub activity: Activity,
    /// Needs from 0 to 100. A customer arrives wanting fun, fed and rested.
    pub fun: f32,
    pub hunger: f32,
    pub energy: f32,
    pub patience: f32,
    pub budget: i64,
    pub spent: i64,
    /// The item tags that the customer likes.
    pub interests: Vec<String>,
    /// Which person sprite draws the customer.
    pub look: u32,
    /// From 0 to 100. It starts at 50 and becomes the customer's rating of the visit.
    pub mood: f32,
    /// Items used during the visit.
    pub plays: u32,
    pub archetype: Archetype,
    /// Tickets won and not yet traded at a prize counter.
    pub tickets: u32,
    /// The emote that the guest shows, and the tick when it ends.
    pub emote: Option<(Emote, u64)>,
    /// The tick when the guest goes home whatever happens. Zero for a guest with no limit.
    pub leave_by: u64,
    /// A VIP who has paid the tip.
    pub tipped: bool,
}

impl Customer {
    pub fn tile(&self) -> Tile {
        Tile::new(self.x.floor() as i32, self.y.floor() as i32)
    }

    pub fn is_walking(&self) -> bool {
        !self.path.is_empty()
    }

    pub fn is_still(&self) -> bool {
        matches!(
            self.activity,
            Activity::Using { .. } | Activity::Waiting { .. }
        ) && self.path.is_empty()
    }
}

/// The interests a customer can have. Items name the same tags.
pub const INTERESTS: [&str; 8] = [
    "retro", "action", "prizes", "skill", "racing", "rhythm", "puzzle", "sport",
];
/// The number of customer sprites in the atlas. The last `VIP_LOOKS` are the golden VIPs.
pub const LOOKS: u32 = 12;
pub const VIP_LOOKS: u32 = 2;
/// The most customers that walk the floor at once, whatever the size of the arcade. Guests
/// beyond it pay a share of a visit without a walker.
pub const MAX_WALKERS: usize = 48;

/// How far the next arrival has come while the arcade is closed. A guest waits at the door, so
/// the first one walks in soon after the first machine stands.
pub const FIRST_GUEST: f32 = 0.8;

/// A jackpot that waits on the floor. It pays `amount` when its time ends, and more when the
/// player collects it first.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Pop {
    pub id: u32,
    pub object: u32,
    pub tile: Tile,
    pub amount: i64,
    pub until_tick: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Crowd {
    pub customers: Vec<Customer>,
    pub last_id: u32,
    /// Fractions of an arrival carried from tick to tick.
    pub arrival_progress: f32,
    /// From 0 to 100: a moving average of the ratings of customers who left.
    pub satisfaction: f32,
    /// Customers who have left since the game began.
    pub served: u32,
    /// Ticks of active play toward the next VIP visit, carried across reloads.
    pub vip_ticks: u64,
}

impl Crowd {
    pub fn new() -> Self {
        Self {
            satisfaction: 50.0,
            arrival_progress: FIRST_GUEST,
            ..Self::default()
        }
    }

    pub fn get(&self, id: u32) -> Option<&Customer> {
        self.customers.iter().find(|customer| customer.id == id)
    }

    /// Whether a customer holds a slot of an item.
    pub fn slot_taken(&self, object: u32, slot: u32) -> bool {
        self.customers
            .iter()
            .any(|customer| customer.activity.holds() == Some((object, slot)))
    }

    /// How many customers hold a slot of an item.
    pub fn users(&self, object: u32) -> usize {
        self.customers
            .iter()
            .filter(|customer| {
                customer
                    .activity
                    .holds()
                    .is_some_and(|held| held.0 == object)
            })
            .count()
    }

    /// Whether a customer is using an item now, as opposed to walking to it.
    pub fn in_use(&self, object: u32) -> bool {
        self.customers.iter().any(|customer| {
            matches!(customer.activity, Activity::Using { object: used, .. } if used == object)
                && customer.path.is_empty()
        })
    }

    /// The customers that wait for an item, longest wait first.
    pub fn queue(&self, object: u32) -> Vec<u32> {
        let mut waiting: Vec<(u64, u32)> = self
            .customers
            .iter()
            .filter_map(|customer| match customer.activity {
                Activity::Waiting {
                    object: wanted,
                    since,
                } if wanted == object => Some((since, customer.id)),
                _ => None,
            })
            .collect();
        waiting.sort_unstable();
        waiting.into_iter().map(|(_, id)| id).collect()
    }

    /// Queue sizes for floor alerts and the busiest line in Manage.
    pub fn queue_lengths(&self) -> std::collections::BTreeMap<u32, u32> {
        let mut lines = std::collections::BTreeMap::new();
        for customer in &self.customers {
            if let Activity::Waiting { object, .. } = customer.activity {
                *lines.entry(object).or_default() += 1;
            }
        }
        lines
    }

    pub fn has_vip(&self) -> bool {
        self.customers
            .iter()
            .any(|customer| customer.archetype == Archetype::Vip)
    }

    /// The tiles where a customer stands still, in order.
    pub fn standing(&self) -> Vec<Tile> {
        let mut tiles: Vec<Tile> = self
            .customers
            .iter()
            .filter(|customer| customer.is_still())
            .map(Customer::tile)
            .collect();
        tiles.sort_unstable();
        tiles
    }
}
