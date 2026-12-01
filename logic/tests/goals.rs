mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::goals::{self, GOALS};
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::scene::{Effects, PopupSprite};
use arcade_empire_logic::Arcade;
use common::{post, published_number, start, tap_tile};

#[test]
fn claiming_a_goal_before_completion_is_refused_and_changes_nothing() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = Arcade::starter(&tuning);
    let before = (arcade.cash, arcade.xp, arcade.goal_step);
    let goal = goals::current(&arcade, &catalog, &perks);
    assert_eq!(goal.step, 1);
    assert_eq!(goal.progress, 0);
    assert!(!goal.ready);
    assert!(!goal.done);
    assert_eq!(
        arcade.manage(&catalog, &tuning, &perks, Order::ClaimGoal),
        Err(Refusal::GoalNotReady)
    );
    assert_eq!((arcade.cash, arcade.xp, arcade.goal_step), before);
}

#[test]
fn placing_a_cabinet_completes_the_first_goal_and_claiming_grants_rewards() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = Arcade::starter(&tuning);
    arcade
        .apply(
            &catalog,
            &tuning,
            Command::Place {
                item: "cabinet_retro".into(),
                at: Tile::new(9, 9),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    let goal = goals::current(&arcade, &catalog, &perks);
    assert!(goal.ready);
    assert_eq!(goal.progress, 1);
    let cash_before = arcade.cash;
    let xp_before = arcade.xp;
    arcade.manage(&catalog, &tuning, &perks, Order::ClaimGoal).unwrap();
    assert_eq!(arcade.goal_step, 1);
    assert_eq!(arcade.cash, cash_before + GOALS[0].reward_cash);
    assert_eq!(arcade.xp, xp_before + GOALS[0].reward_xp);
    let next = goals::current(&arcade, &catalog, &perks);
    assert_eq!(next.step, 2);
    assert_eq!(next.title, GOALS[1].title);
}

#[test]
fn finishing_all_goals_marks_done_and_refuses_extra_claims() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = Arcade::starter(&tuning);
    arcade.goal_step = GOALS.len() as u32;
    let goal = goals::current(&arcade, &catalog, &perks);
    assert!(goal.done);
    assert!(!goal.ready);
    assert_eq!(
        arcade.manage(&catalog, &tuning, &perks, Order::ClaimGoal),
        Err(Refusal::AllGoalsDone)
    );
}

#[test]
fn claiming_a_goal_through_the_hud_awards_cash_and_spawns_feedback() {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, 9, 9);
    assert!(
        !game.world().resource::<Effects>().drops.is_empty(),
        "placing a machine queues a drop-in bounce"
    );
    let cash_after_place = published_number(&game, "cash");
    post(&mut game, "claim goal");
    assert_eq!(
        published_number(&game, "cash"),
        cash_after_place + GOALS[0].reward_cash as f64
    );
    assert_eq!(game.world().resource::<Arcade>().goal_step, 1);
    let popups = game.world().query::<&PopupSprite>().iter().count();
    assert!(popups >= 1, "claiming a goal spawns a sparkle popup");
}
