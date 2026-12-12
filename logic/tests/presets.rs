mod common;

use arcade_empire_logic::catalog::Behavior;
use arcade_empire_logic::presets::{build_checked, Preset};
use arcade_empire_logic::save::{decode, encode, persisted_bytes, restore};
use arcade_empire_logic::{Arcade, Lens};
use common::{post, rules, start};

#[test]
fn every_preset_builds_without_refusals_activates_combos_and_fits_save_cap() {
    let rules = rules();
    for (preset, min_items, min_combos, min_floor) in [
        (Preset::Small, 25, 4, 100),
        (Preset::Medium, 60, 7, 280),
        (Preset::Large, 150, 10, 900),
    ] {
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
        assert_eq!(back.objects.len(), arcade.objects.len(), "{preset:?}: object count round-trip");
    }
}

#[test]
fn large_preset_showcases_every_item_in_the_catalog() {
    let rules = rules();
    let built = build_checked(
        Preset::Large,
        &rules.catalog,
        &rules.tuning,
        &rules.perks,
        &rules.combos,
    );
    assert!(built.refused.is_empty(), "{:?}", built.refused);
    let placed_ids: std::collections::BTreeSet<&str> = built
        .arcade
        .objects
        .iter()
        .map(|o| o.item.as_str())
        .collect();
    let missing: Vec<&str> = rules
        .catalog
        .items
        .iter()
        .map(|item| item.id.as_str())
        .filter(|id| !placed_ids.contains(id))
        .collect();
    assert_eq!(missing, Vec::<&str>::new(), "Large preset covers every catalog item");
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
