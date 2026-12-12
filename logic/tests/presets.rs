mod common;

use arcade_empire_logic::catalog::Behavior;
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::presets::{build_checked, Preset};
use arcade_empire_logic::save::{decode, encode, persisted_bytes, restore};
use arcade_empire_logic::tour::{house_combo, Tour, HOUSE, SPOTLIGHT, STAGES};
use arcade_empire_logic::{Arcade, Lens};
use common::{post, rules, start};

#[test]
fn every_preset_builds_without_refusals_activates_combos_and_fits_save_cap() {
    let rules = rules();
    for (preset, min_items, min_combos, min_floor) in [
        (Preset::Small, 25, 4, 100),
        (Preset::Medium, 60, 7, 280),
        (Preset::Large, 150, 10, 900),
        (Preset::Festival, 150, 10, 900),
    ] {
        assert_eq!(Preset::parse(preset.name()), Some(preset));
        let built = build_checked(
            preset,
            &rules.catalog,
            &rules.tuning,
            &rules.perks,
            &rules.combos,
        );
        assert!(
            built.refused.is_empty(),
            "{preset:?} had refused build steps: {:?}",
            built.refused
        );
        let arcade = built.arcade;
        if matches!(preset, Preset::Large | Preset::Festival) {
            let festival = preset == Preset::Festival;
            assert_eq!(arcade.level, if festival { 25 } else { 10 });
            for item in &rules.catalog.items {
                assert_eq!(
                    arcade.objects.copies(&item.id) > 0,
                    festival || item.unlock_level <= arcade.level,
                    "{preset:?} must showcase every unlocked item: {}",
                    item.id
                );
            }
        }
        if preset != Preset::Festival {
            assert_eq!(arcade.tour, Tour::default());
        }
        assert_eq!(
            arcade.ledger.last_operating_income - arcade.ledger.last_operating_expense,
            arcade.ledger.base_income_per_minute,
            "{preset:?} should only deduct running costs once"
        );
        assert!(
            arcade.objects.len() >= min_items,
            "{preset:?}: expected at least {min_items} items, got {}",
            arcade.objects.len()
        );
        assert!(
            arcade.plot.floor_count() >= min_floor,
            "{preset:?}: expected at least {min_floor} floor tiles, got {}",
            arcade.plot.floor_count()
        );
        assert!(
            arcade.combos.active.len() >= min_combos,
            "{preset:?}: expected at least {min_combos} active combos, got {} ({:?})",
            arcade.combos.active.len(),
            arcade
                .combos
                .active
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            !arcade.crowd.customers.is_empty(),
            "{preset:?}: warmup must populate active customers"
        );
        assert!(
            !arcade.staff.members.is_empty(),
            "{preset:?}: hired staff must be walking the floor"
        );
        assert!(
            arcade.undo.is_empty(),
            "{preset:?}: preset starts with a clean undo stack"
        );
        // Every non-decoration placed item must have at least one open interaction tile.
        for placed in arcade.objects.iter() {
            let def = rules.catalog.item(&placed.item).unwrap();
            if def.behavior() == Some(Behavior::Decoration) {
                continue;
            }
            let body: Vec<_> = def.tiles(placed.at, placed.rotation).collect();
            let spots = def.interaction_tiles(placed.at, placed.rotation);
            assert!(
                spots.iter().any(|spot| arcade.plot.open_to(&body, *spot)),
                "{preset:?}: {} at {:?} has no open interaction tile",
                placed.item,
                placed.at
            );
        }
        // The compact save must fit well under Exact's 16,384-byte persist limit and round-trip.
        let encoded = encode(&arcade, 1_000_000.0);
        let quoted = persisted_bytes(&encoded);
        assert!(
            quoted <= 12_000,
            "{preset:?}: save is {quoted} JSON-quoted bytes (expected <= 12,000)"
        );
        let decoded = decode(&encoded).unwrap();
        let back = restore(&decoded, &rules.catalog, &rules.perks).unwrap();
        assert_eq!(back.plot, arcade.plot, "{preset:?}: plot round-trip");
        assert_eq!(back.tour, arcade.tour, "{preset:?}: tour round-trip");
        assert_eq!(back.objects.len(), arcade.objects.len(), "{preset:?}: object count round-trip");
    }
}

#[test]
fn festival_offers_both_finale_routes_and_keeps_its_rewards_out_of_the_career() {
    let r = rules();
    let mut career = Arcade::starter(&r.tuning);
    career.level = 2;
    career.tour = Tour { route: SPOTLIGHT, score: 1, honors: 1 << 1, ..Tour::default() };
    let mut game = start();
    post(&mut game, &format!("load 1000 {}", encode(&career, 1000.)));
    post(&mut game, "preset festival");
    game.take_messages(); // The host can receive a career checkpoint on entry.
    assert!(game.world().resource::<Lens>().view.zoom <= 0.5);
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        assert_eq!((arcade.location, arcade.level), (0, 25));
        assert_eq!(arcade.tour, Tour { stage: STAGES - 1, ..Tour::default() });
        let hud = arcade.tour.hud(arcade.location, arcade.level);
        assert!(hud.open && !hud.ready);
        assert!(arcade.combos.is_active(house_combo(arcade.location, hud.stage).unwrap()));
        for route in [SPOTLIGHT, HOUSE] {
            arcade.manage(&r.catalog, &r.tuning, &r.perks, Order::BookTour { route }).unwrap();
        }
        arcade.tour.bonus = hud.house_target;
        arcade.manage(&r.catalog, &r.tuning, &r.perks, Order::ClaimTour).unwrap();
        assert_eq!(arcade.tour.honors, 1);
    }
    game.run(1_100.); // Pass the one-second save interval for a revised layout.
    assert!(!game.take_messages().iter().any(|msg| msg.starts_with("save ")));
    post(&mut game, "return career");
    let back = game.world().resource::<Arcade>();
    assert_eq!(back.tour, career.tour);
    assert_eq!(back.golden_tokens, career.golden_tokens);
    assert_eq!(back.cash, career.cash);
    assert_eq!(back.level, career.level);
    assert!(back.objects.is_empty());
}

#[test]
fn posting_preset_messages_loads_each_world_and_frames_the_camera() {
    let mut game = start();
    for (msg, min_items, max_zoom) in [
        ("preset small", 25, 1.0),
        ("preset medium", 60, 0.8),
        ("preset large", 150, 0.5),
    ] {
        post(&mut game, msg);
        game.run(20.0);
        let arcade = game.world().resource::<Arcade>();
        assert!(
            arcade.objects.len() >= min_items,
            "{msg}: got {} items",
            arcade.objects.len()
        );
        let zoom = game.world().resource::<Lens>().view.zoom;
        assert!(zoom <= max_zoom, "{msg}: expected camera zoom <= {max_zoom}, got {zoom}");
    }
    post(&mut game, "preset starter");
    game.run(20.0);
    assert_eq!(game.world().resource::<Arcade>().objects.len(), 0);
}
