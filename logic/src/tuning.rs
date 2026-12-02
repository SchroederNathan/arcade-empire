//! Balance numbers from `tuning.json`.
use exact_game::Data;

pub const TABLE: &str = "tuning.json";

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Tuning {
    pub starting_cash: i64,
    /// The price of the first land tile that the player buys.
    pub land_base_price: i64,
    /// A tile costs the base price times `(1 + bought / land_price_tiles) ^ land_price_power`,
    /// where `bought` counts the tiles bought so far.
    pub land_price_tiles: f32,
    pub land_price_power: f32,
    /// The share of an item's list price, and of the money spent on its levels, that a sale
    /// returns.
    pub sell_refund: f32,
    /// How many construction changes the player can undo.
    pub undo_limit: u32,
    /// The most items that the plot holds. A save of a full plot fits in the host's string.
    pub max_items: u32,
    /// Tiles per second.
    pub customer_speed: f32,
    /// Arrivals per minute for each point of appeal, at a satisfaction of 50.
    pub arrivals_per_appeal: f32,
    /// The most arrivals per minute at level 0, what each level adds, and the top.
    pub arrivals_cap_base: f32,
    pub arrivals_cap_per_level: f32,
    pub arrivals_cap_max: f32,
    /// The share of the posters' extra arrivals that also raises the cap.
    pub posters_cap_share: f32,
    /// The share of a visit's spending that a guest pays when the floor is full.
    pub overflow_share: f32,
    /// The arcade holds this many customers for each place where one can use an item.
    pub customers_per_slot: f32,
    /// The least money that a guest brings.
    pub base_budget: i64,
    /// A guest brings enough money for this many plays at the average price.
    pub plays_wanted: f32,
    /// Need points per minute. Needs run from 0 to 100.
    pub hunger_per_minute: f32,
    pub energy_per_minute: f32,
    /// Need points that each play costs.
    pub hunger_per_play: f32,
    pub energy_per_play: f32,
    /// Fun that a meal or a rest takes away, so that the guest wants more games.
    pub second_wind_food: f32,
    pub second_wind_rest: f32,
    /// Patience points lost per minute while a customer waits in a queue.
    pub patience_per_minute: f32,
    /// Customers that wait for one item before others pick something else.
    pub max_queue: u32,
    /// The experience that level 2 needs.
    pub xp_base: f32,
    /// Each level needs `level ^ xp_growth` times the base.
    pub xp_growth: f32,
    pub max_level: u32,
    /// Experience for each thing that happens in the arcade.
    pub xp_play: f32,
    pub xp_redeem: f32,
    pub xp_quick_fix: f32,
    pub xp_jackpot: f32,
    pub xp_fever: f32,
    pub xp_vip: f32,
    pub xp_combo: f32,
    /// Dollars that the prize counter earns for each ticket.
    pub ticket_value: f32,
    /// A guest with this many tickets goes to the prize counter.
    pub redeem_at: u32,
    /// A guest who is about to leave redeems this many tickets or more.
    pub redeem_leaving: u32,
    /// The chance that a snack leaves litter, and the most litter on the floor.
    pub litter_chance: f32,
    pub max_litter: u32,
    /// The level from which a VIP visits, the seconds between visits, the length of a visit,
    /// the plays that earn the tip, and the least tip.
    pub vip_level: u32,
    pub vip_interval_seconds: u32,
    pub vip_visit_seconds: u32,
    pub vip_plays: u32,
    pub vip_min_tip: i64,
    /// The longest absence that earns money.
    pub offline_cap_hours: f32,
    /// The share of the income rate that an absence earns.
    pub offline_rate: f32,
    /// Seconds between saves while the arcade changes.
    pub autosave_seconds: u32,
}
