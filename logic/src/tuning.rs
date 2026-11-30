//! Balance numbers from `tuning.json`.
use exact_game::Data;

pub const TABLE: &str = "tuning.json";

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Tuning {
    pub starting_cash: i64,
    /// The price of the first land tile that the player buys.
    pub land_base_price: i64,
    /// Each owned tile beyond the starting land adds this much to the next tile's price.
    pub land_price_step: i64,
    /// The share of an item's price that a sale returns.
    pub sell_refund: f32,
    /// How many construction changes the player can undo.
    pub undo_limit: u32,
    /// Tiles per second.
    pub customer_speed: f32,
    /// Arrivals per minute for each point of appeal, at a satisfaction of 50.
    pub arrivals_per_appeal: f32,
    pub max_arrivals_per_minute: f32,
    /// The arcade holds this many customers for each place where one can use an item.
    pub customers_per_slot: f32,
    pub base_budget: i64,
    pub budget_per_level: i64,
    /// Need points per minute. Needs run from 0 to 100.
    pub hunger_per_minute: f32,
    pub energy_per_minute: f32,
    /// Patience points lost per minute while a customer waits in a queue.
    pub patience_per_minute: f32,
    /// Customers that wait for one item before others pick something else.
    pub max_queue: u32,
    /// The experience that level 2 needs.
    pub xp_base: f32,
    /// Each level needs `level ^ xp_growth` times the base.
    pub xp_growth: f32,
    pub max_level: u32,
    /// The longest absence that earns money.
    pub offline_cap_hours: f32,
    /// The share of the income rate that an absence earns.
    pub offline_rate: f32,
    /// Seconds between saves while the arcade changes.
    pub autosave_seconds: u32,
}
