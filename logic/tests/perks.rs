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
    let mine = owned(&[("posters", 3), ("technician", 2), ("tokens", 1)]);
    assert!((total(&perks, &mine, Effect::Arrivals) - 0.3).abs() < 1e-6);
    assert_eq!(count(&perks, &mine, Effect::Repair), 2, "two technicians");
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
            &owned(&[("technician", 2), ("host", 1), ("posters", 9)])
        ),
        32 + 48 + 28,
        "the second technician draws half more than the first"
    );
    assert_eq!(wages(&perks, &[]), 0);
}

#[test]
fn each_person_of_a_role_draws_half_more_than_the_person_before() {
    let perks = perks();
    let technician = perks.get("technician").unwrap();
    let each: Vec<i64> = (0..5).map(|before| technician.wage_of(before)).collect();
    assert_eq!(each, [32, 48, 72, 108, 162]);
    // The closed form: wage x (1.5 ^ n - 1) / 0.5.
    assert_eq!(each.iter().sum::<i64>(), (32.0 * (1.5_f64.powi(5) - 1.0) / 0.5).round() as i64);
    let full_crew: Vec<Owned> = perks
        .perks
        .iter()
        .filter(|perk| perk.kind == "staff")
        .map(|perk| Owned {
            id: perk.id.clone(),
            level: perk.max_level,
        })
        .collect();
    assert_eq!(wages(&perks, &full_crew), 980, "a full crew costs $980 a minute");
}

#[test]
fn a_broken_row_is_reported() {
    let mut perks = perks();
    let row = |perks: &Perks, id: &str| perks.perks.iter().position(|perk| perk.id == id).unwrap();
    let (technician, host) = (row(&perks, "technician"), row(&perks, "host"));
    let (posters, cashier) = (row(&perks, "posters"), row(&perks, "cashier"));
    perks.perks[technician].effect = "teleport".into();
    perks.perks[host].kind = "robot".into();
    perks.perks[posters].wage_per_minute = 3;
    let copy = perks.perks[cashier].clone();
    perks.perks.push(copy);
    let report = perks.problems().join("\n");
    assert!(report.contains("technician: unknown effect"));
    assert!(report.contains("host: kind is `staff` or `upgrade`"));
    assert!(report.contains("posters: an upgrade draws no wage"));
    assert!(report.contains("cashier: two perks share this id"));
}
