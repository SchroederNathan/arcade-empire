use arcade_empire_logic::atlas::Atlas;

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
}
