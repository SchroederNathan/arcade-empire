mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::league::{DURATION, TIERS};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::save;
use arcade_empire_logic::sim::Clock;
use arcade_empire_logic::Arcade;
use common::{rules, Lcg};

#[test]
fn played_games_score_by_season_and_active_combo_even_across_a_reload() {
    let r = rules();
    let mut a = Arcade::starter(&r.tuning);
    assert!(a
        .manage(&r.catalog, &r.tuning, &r.perks, Order::EnterTournament)
        .is_err());
    a.level = 5;
    a.cash = 10000;
    for (i, item) in [
        "cabinet_retro",
        "cabinet_retro",
        "cabinet_retro",
        "claw_plush",
    ]
    .iter()
    .enumerate()
    {
        a.apply(
            &r.catalog,
            &r.tuning,
            Command::Place {
                item: (*item).into(),
                at: Tile::new(21 + i as i32, 33),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    }
    a.manage(&r.catalog, &r.tuning, &r.perks, Order::EnterTournament)
        .unwrap();
    let mut dice = Lcg(73);
    for tick in 1..=DURATION as u64 * 10 {
        a.step(
            &r.catalog,
            &r.tuning,
            &r.perks,
            &r.combos,
            Clock { tick, hz: 10 },
            &mut dice,
        );
        if tick == 600 {
            assert!(a.league.score > 0);
            let saved = save::decode(&save::encode(&a, 1000.0)).unwrap();
            let mut back = save::restore(&saved, &r.catalog, &r.perks).unwrap();
            save::welcome_back(&mut back, &saved, 900_000.0, &r.tuning, &r.perks);
            assert_eq!(back.league, a.league);
            assert_eq!(back.league.left, 120);
            assert_eq!(back.league.hud(5).opponent, 15);
            a = back;
        }
    }
    assert!(a.objects.get(4).unwrap().uses > 0);
    let retro_plays = a
        .objects
        .iter()
        .filter(|item| item.id != 4)
        .map(|item| item.uses)
        .sum::<u32>();
    assert_eq!(a.combo_plays, retro_plays, "only the three connected machines count");
    assert_eq!(a.league.score, 2 * retro_plays);
    assert_eq!(a.league.left, 0);
    assert!(a.league.hud(a.level).won, "{:?}", a.league);
}

#[test]
fn locked_tier_one_time_payout_and_rotation_through_all_four_seasons() {
    let r = rules();
    let mut a = Arcade::starter(&r.tuning);
    let mut total = 0;
    for (i, &(level, name, target, cash, tokens)) in TIERS.iter().enumerate() {
        a.level = level;
        let start = a.cash;
        a.manage(&r.catalog, &r.tuning, &r.perks, Order::EnterTournament)
            .unwrap();
        assert!(a
            .manage(&r.catalog, &r.tuning, &r.perks, Order::EnterTournament)
            .is_err());
        assert!(a
            .manage(&r.catalog, &r.tuning, &r.perks, Order::FinishTournament)
            .is_err());
        a.level = 25;
        let h = a.league.hud(a.level);
        assert_eq!(h.cup, name);
        assert_eq!(
            h.season,
            [
                "Spring Classics",
                "Summer Carnival",
                "Autumn Rally",
                "Winter Lights"
            ][i % 4]
        );
        a.league.left = 0;
        a.league.score = target + 1;
        a.manage(&r.catalog, &r.tuning, &r.perks, Order::FinishTournament)
            .unwrap();
        assert!(a
            .manage(&r.catalog, &r.tuning, &r.perks, Order::FinishTournament)
            .is_err());
        total += tokens;
        assert_eq!((a.cash, a.golden_tokens), (start + cash, total));
        assert!(a.league.hud(a.level).trophies.contains(name));
    }
    let rewards = (a.cash, a.golden_tokens, a.league.wins);
    a.manage(&r.catalog, &r.tuning, &r.perks, Order::EnterTournament)
        .unwrap();
    a.league.score = a.league.hud(a.level).target;
    a.league.left = 0;
    a.manage(&r.catalog, &r.tuning, &r.perks, Order::FinishTournament)
        .unwrap();
    assert_eq!((a.cash, a.golden_tokens, a.league.wins), rewards);
    assert_eq!(a.league.rounds, 6);
}
