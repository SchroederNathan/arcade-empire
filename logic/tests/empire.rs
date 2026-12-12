mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::crowd::Archetype;
use arcade_empire_logic::empire::{visitors, Portfolio};
use arcade_empire_logic::grid::Rotation;
use arcade_empire_logic::ledger::INCOME_2X;
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::save;
use arcade_empire_logic::Arcade;
use common::{post, rules, start};

#[test]
fn a_branch_keeps_its_own_till_and_cannot_duplicate_rewards_or_passive_income() {
    let r = rules();
    let mut a = Arcade::starter(&r.tuning);
    a.level = 10;
    a.ledger.lifetime_earned = 150_000;
    a.golden_tokens = 10;
    a.apply(
        &r.catalog,
        &r.tuning,
        Command::Place {
            item: "cabinet_retro".into(),
            at: Arcade::START_ROOM.0,
            rotation: Rotation::new(0),
        },
    )
    .unwrap();
    a.ledger.base_income_per_minute = 20;
    let mut map = Portfolio::default();
    let initial = save::encode(&a, 0.);
    assert!(map
        .travel(&mut a, 5, true, 0., &r.catalog, &r.tuning, &r.perks)
        .is_err());
    assert_eq!(save::encode(&a, 0.), initial);
    let (original, _) = map
        .travel(&mut a, 1, true, 0., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(a.location, 1);
    assert_eq!(a.cash, 600);
    assert_eq!(a.franchise_stars, 3);
    a.manage(
        &r.catalog,
        &r.tuning,
        &r.perks,
        Order::UseBoost {
            kind: INCOME_2X.into(),
        },
    )
    .unwrap();
    let mut map = Portfolio::default();
    map.store(0, &original, &r.catalog, &r.perks).unwrap();
    assert_eq!(map.rows(&a, 60_000., &r.tuning, &r.perks)[0].banked, 10);
    map.travel(&mut a, 0, false, 60_000., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(a.objects.len(), 1);
    assert_eq!(a.cash, 410);
    assert_eq!(a.golden_tokens, 5);
    assert_eq!(a.franchise_stars, 3);
    assert!(a.ledger.boost_seconds(INCOME_2X) > 0);
    assert!(map
        .travel(&mut a, 1, true, 60_000., &r.catalog, &r.tuning, &r.perks)
        .is_err());
    map.travel(&mut a, 1, false, 60_000., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    map.travel(&mut a, 0, false, 60_000., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(a.cash, 410);
    assert_eq!(a.ledger.lifetime_earned, 150_010);
    assert_eq!(visitors(1, 0.41), Archetype::Kid);
    assert_eq!(visitors(2, 0.7), Archetype::Pro);
}

#[test]
fn the_host_can_restore_a_dormant_branch_and_its_build_after_a_relaunch() {
    let mut old = start();
    post(&mut old, "start 100000");
    {
        let mut a = old.world_mut().resource_mut::<Arcade>();
        a.level = 10;
        a.ledger.lifetime_earned = 150_000;
    }
    post(&mut old, "tool place cabinet_retro");
    post(&mut old, "confirm");
    post(&mut old, "branch open 2");
    let messages = old.take_messages();
    let venue = messages.iter().find(|m| m.starts_with("venue 0 ")).unwrap();
    let active = messages
        .iter()
        .rev()
        .find_map(|m| m.strip_prefix("save "))
        .unwrap();
    let mut new = start();
    post(&mut new, &format!("load 101000 {active}"));
    post(&mut new, venue);
    assert_eq!(new.world().resource::<Arcade>().location, 2);
    post(&mut new, "branch visit 0");
    let a = new.world().resource::<Arcade>();
    assert_eq!(
        (a.location, a.objects.len(), a.level, a.franchise_stars),
        (0, 1, 10, 3)
    );
}

#[test]
fn local_payroll_fever_and_pending_jackpots_resume_at_the_correct_venue() {
    use arcade_empire_logic::crowd::Pop;
    use arcade_empire_logic::sim::Clock;
    let mut r = rules();
    r.tuning.arrivals_per_appeal = 0.0;
    let mut a = Arcade::starter(&r.tuning);
    a.level = 10;
    a.ledger.lifetime_earned = 150_000;
    a.apply(
        &r.catalog,
        &r.tuning,
        Command::Place {
            item: "cabinet_retro".into(),
            at: Arcade::START_ROOM.0,
            rotation: Rotation::new(0),
        },
    )
    .unwrap();
    a.ledger.minute_ticks = 590;
    a.ledger.minute_operating_income = 64;
    a.ledger.minute_base_income = 52;
    a.ledger.minute_operating_expense = 2;
    a.ledger.minute_repairs = 2;
    a.hype.fever_ticks = 193;
    a.hype.fever_length = 250;
    a.pops.push(Pop {
        amount: 70,
        until_tick: 710,
        ..Pop::default()
    });
    let mut map = Portfolio::default();
    map.travel(&mut a, 1, true, 0., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    for tick in 591..=605 {
        a.step(
            &r.catalog,
            &r.tuning,
            &r.perks,
            &r.combos,
            Clock { tick, hz: 10 },
            &mut common::Lcg(1),
        );
    }
    assert_eq!(a.ledger.minute_ticks, 15);
    map.travel(&mut a, 0, false, 1500., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(a.ledger.minute_ticks, 590);
    assert_eq!(a.hype.fever_ticks, 193);
    assert_eq!(a.ledger.lifetime_earned, 150_070);
    assert_eq!(a.cash, 470);
    for tick in 606..=615 {
        a.step(
            &r.catalog,
            &r.tuning,
            &r.perks,
            &r.combos,
            Clock { tick, hz: 10 },
            &mut common::Lcg(1),
        );
    }
    assert_eq!(a.cash, 462);
    assert_eq!(a.ledger.last_operating_income, 64);
    assert_eq!(a.ledger.last_operating_expense, 10);
    assert_eq!(a.ledger.base_income_per_minute, 14);
    a.objects.get_mut(1).unwrap().condition = 0.;
    map.travel(&mut a, 1, false, 2500., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(map.rows(&a, 62500., &r.tuning, &r.perks)[0].banked, 0);
    map.travel(&mut a, 0, false, 62500., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!((a.cash, a.ledger.lifetime_earned), (462, 150_070));
}
