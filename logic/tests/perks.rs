use arcade_empire_logic::perks::{compound, count, level_of, total, wages, Effect, Owned, Perks};

fn perks() -> Perks {
    exact_game::json::from_str(include_str!("../../perks.json")).unwrap()
}

fn owned(levels: &[(&str, u32)]) -> Vec<Owned> {
    levels
        .iter()
        .map(|(id, level)| Owned {
            id: (*id).into(),
            level: *level,
        })
        .collect()
}

#[test]
fn the_committed_perks_have_no_problems() {
    assert_eq!(perks().problems(), Vec::<String>::new());
}

#[test]
fn the_table_has_staff_and_upgrades() {
    let perks = perks();
    assert!(
        perks
            .perks
            .iter()
            .filter(|perk| perk.kind == "staff")
            .count()
            >= 3
    );
    assert!(
        perks
            .perks
            .iter()
            .filter(|perk| perk.kind == "upgrade")
            .count()
            >= 3
    );
}

#[test]
fn each_level_of_a_perk_costs_more_than_the_level_before() {
    let perks = perks();
    let posters = perks.get("posters").unwrap();
    assert_eq!(posters.price_at(0), 450);
    assert_eq!(posters.price_at(1), 765);
    assert_eq!(posters.price_at(2), 1301);
}

#[test]
fn an_effect_adds_up_over_the_levels_the_player_owns() {
    let perks = perks();
    let mine = owned(&[("posters", 3), ("cleaner", 2), ("tokens", 1)]);
    assert!((total(&perks, &mine, Effect::Arrivals) - 0.3).abs() < 1e-6);
    assert_eq!(count(&perks, &mine, Effect::Clean), 2, "two cleaners");
    assert!((compound(&perks, &mine, Effect::Revenue) - 1.08).abs() < 1e-6);
    let two = owned(&[("tokens", 2)]);
    assert!(
        (compound(&perks, &two, Effect::Revenue) - 1.08 * 1.08).abs() < 1e-5,
        "each Token Bonus level multiplies the level before"
    );
    assert_eq!(compound(&perks, &[], Effect::Revenue), 1.0);
    assert_eq!(total(&perks, &mine, Effect::Budget), 0.0);
    assert_eq!(total(&perks, &[], Effect::Arrivals), 0.0);
    assert_eq!(level_of(&mine, "posters"), 3);
    assert_eq!(level_of(&mine, "host"), 0);
}

#[test]
fn only_staff_draw_wages() {
    let perks = perks();
    assert_eq!(
        wages(
            &perks,
            &owned(&[("cleaner", 2), ("host", 1), ("posters", 9)])
        ),
        24 + 36 + 28,
        "the second cleaner draws half more than the first"
    );
    assert_eq!(wages(&perks, &[]), 0);
}

#[test]
fn each_person_of_a_role_draws_half_more_than_the_person_before() {
    let perks = perks();
    let host = perks.get("host").unwrap();
    let each: Vec<i64> = (0..host.max_level).map(|before| host.wage_of(before)).collect();
    assert_eq!(each, [28, 42, 63]);
    // The closed form: wage x (1.5 ^ n - 1) / 0.5.
    assert_eq!(each.iter().sum::<i64>(), (28.0 * (1.5_f64.powi(3) - 1.0) / 0.5).round() as i64);
    let full_crew: Vec<Owned> = perks
        .perks
        .iter()
        .filter(|perk| perk.kind == "staff")
        .map(|perk| Owned {
            id: perk.id.clone(),
            level: perk.max_level,
        })
        .collect();
    assert_eq!(wages(&perks, &full_crew), 558, "a full crew costs $558 a minute");
}

#[test]
fn a_broken_row_is_reported() {
    let mut perks = perks();
    let row = |perks: &Perks, id: &str| perks.perks.iter().position(|perk| perk.id == id).unwrap();
    let (cleaner, host) = (row(&perks, "cleaner"), row(&perks, "host"));
    let (posters, cashier) = (row(&perks, "posters"), row(&perks, "cashier"));
    perks.perks[cleaner].effect = "teleport".into();
    perks.perks[host].kind = "robot".into();
    perks.perks[posters].wage_per_minute = 3;
    let copy = perks.perks[cashier].clone();
    perks.perks.push(copy);
    let report = perks.problems().join("\n");
    assert!(report.contains("cleaner: unknown effect"));
    assert!(report.contains("host: kind is `staff` or `upgrade`"));
    assert!(report.contains("posters: an upgrade draws no wage"));
    assert!(report.contains("cashier: two perks share this id"));
}
