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
/// The number of customer sprites in the atlas.
pub const LOOKS: u32 = 12;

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
}

impl Crowd {
    pub fn new() -> Self {
        Self {
            satisfaction: 50.0,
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
