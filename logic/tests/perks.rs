use arcade_empire_logic::perks::{level_of, total, wages, Effect, Owned, Perks};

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
    assert_eq!(posters.price_at(0), 300);
    assert_eq!(posters.price_at(1), 540);
    assert_eq!(posters.price_at(2), 972);
}

#[test]
fn an_effect_adds_up_over_the_levels_the_player_owns() {
    let perks = perks();
    let mine = owned(&[("posters", 3), ("technician", 2), ("tokens", 1)]);
    assert!((total(&perks, &mine, Effect::Arrivals) - 0.3).abs() < 1e-6);
    assert!((total(&perks, &mine, Effect::Repair) - 0.008).abs() < 1e-6);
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
        17
    );
    assert_eq!(wages(&perks, &[]), 0);
}

#[test]
fn a_broken_row_is_reported() {
    let mut perks = perks();
    perks.perks[0].effect = "teleport".into();
    perks.perks[1].kind = "robot".into();
    perks.perks[4].wage_per_minute = 3;
    let copy = perks.perks[2].clone();
    perks.perks.push(copy);
    let report = perks.problems().join("\n");
    assert!(report.contains("technician: unknown effect"));
    assert!(report.contains("host: kind is `staff` or `upgrade`"));
    assert!(report.contains("posters: an upgrade draws no wage"));
    assert!(report.contains("cashier: two perks share this id"));
}
