use arcade_empire_logic::atlas::{Atlas, AtlasSprite};

fn atlas() -> Atlas {
    exact_game::json::from_str(include_str!("../../atlas.json")).unwrap()
}

#[test]
fn the_committed_atlas_is_in_name_order_so_lookups_find_every_sprite() {
    let atlas = atlas();
    assert!(atlas.sprites.len() > 100);
    assert!(atlas
        .sprites
        .windows(2)
        .all(|pair| pair[0].name < pair[1].name));
    for sprite in &atlas.sprites {
        assert_eq!(atlas.find(&sprite.name), Some(sprite));
    }
    assert_eq!(atlas.find("machines/does_not_exist/idle.0.0"), None);
}

#[test]
fn every_sprite_lies_inside_the_atlas() {
    let atlas = atlas();
    for sprite in &atlas.sprites {
        assert!(sprite.w > 0 && sprite.h > 0, "{}", sprite.name);
        assert!(
            u32::from(sprite.x) + u32::from(sprite.w) <= atlas.width,
            "{}",
            sprite.name
        );
        assert!(
            u32::from(sprite.y) + u32::from(sprite.h) <= atlas.height,
            "{}",
            sprite.name
        );
    }
}

#[test]
fn an_animation_lists_its_frames_in_order_and_stops_at_the_first_missing_one() {
    let atlas = atlas();
    let active = atlas.frames("machines/cabinet_retro", "active", 0);
    assert_eq!(active.len(), 4);
    assert_eq!(active[0].name, "machines/cabinet_retro/active.0.0");
    assert_eq!(active[1].name, "machines/cabinet_retro/active.0.1");
    assert_eq!(atlas.frames("machines/cabinet_retro", "idle", 3).len(), 2);
    assert!(atlas
        .frames("machines/cabinet_retro", "explode", 0)
        .is_empty());
}

#[test]
fn floor_tiles_are_64_by_32() {
    let atlas = atlas();
    let floor = atlas.find("floors/checker_purple").unwrap();
    assert_eq!((floor.w, floor.h), (64, 32));
    assert_eq!(floor.frame(), [floor.x, floor.y, 64, 32]);
    assert!(floor.hit.is_empty());
    assert!(floor.solid_at(0, 0));
    assert!(floor.solid_at(63, 31));
    assert!(!floor.solid_at(64, 0));
    assert!(!floor.solid_at(0, 32));
}

#[test]
fn solid_at_decodes_row_spans_and_falls_back_to_rect_when_empty() {
    let sprite = AtlasSprite {
        name: "machines/test/idle.0.0".into(),
        page: 0,
        x: 0,
        y: 0,
        w: 64,
        h: 4,
        hit: "000005153f401008".into(),
    };
    // Row 0: empty span 0000
    assert!(!sprite.solid_at(0, 0));
    assert!(!sprite.solid_at(32, 0));
    // Row 1: [5, 21)
    assert!(!sprite.solid_at(4, 1));
    assert!(sprite.solid_at(5, 1));
    assert!(sprite.solid_at(12, 1));
    assert!(sprite.solid_at(20, 1));
    assert!(!sprite.solid_at(21, 1));
    // Row 2: [63, 64)
    assert!(!sprite.solid_at(62, 2));
    assert!(sprite.solid_at(63, 2));
    assert!(!sprite.solid_at(64, 2));
    // Row 3: invalid left >= right (16 >= 8)
    assert!(!sprite.solid_at(10, 3));
    // Out of vertical range
    assert!(!sprite.solid_at(10, 4));
}

#[test]
fn item_idle_sprites_have_silhouette_hit_spans_excluding_transparent_corners() {
    let atlas = atlas();
    for name in [
        "machines/claw_plush/idle.0.0",
        "machines/cabinet_retro/idle.0.0",
        "food/vending_soda/idle.0.0",
        "services/bench/idle.0.0",
        "decor/plant_palm/idle.0.0",
    ] {
        let sprite = atlas.find(name).expect(name);
        assert_eq!(sprite.hit.len(), usize::from(sprite.h) * 4, "{name}");
        // Top corners are guaranteed transparent by the art standard.
        assert!(!sprite.solid_at(0, 0), "{name} top-left");
        assert!(!sprite.solid_at(sprite.w - 1, 0), "{name} top-right");
        // Center body (including claw machine's tinted glass chamber) is solid.
        assert!(sprite.solid_at(sprite.w / 2, sprite.h / 2), "{name} center");
    }
}
