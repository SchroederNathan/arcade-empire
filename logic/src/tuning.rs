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
}
