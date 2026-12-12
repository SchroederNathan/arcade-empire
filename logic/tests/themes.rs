mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::crowd::{Activity, Archetype, Customer};
use arcade_empire_logic::grid::{Edge, Rotation, Tile};
use arcade_empire_logic::hud;
use arcade_empire_logic::ledger::LedgerReason;
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::save;
use arcade_empire_logic::sim::{Clock, Event};
use arcade_empire_logic::themes::{Perk, THEMES};
use arcade_empire_logic::ui::Ui;
use arcade_empire_logic::Arcade;
use common::{drawn, post, published_number, published_text, start, Loaded, Rules};

fn equip(arcade: &mut Arcade, rules: &Rules, id: &str) -> Result<(), Refusal> {
    arcade.manage(
        &rules.catalog,
        &rules.tuning,
        &rules.perks,
        Order::SetTheme { id: id.into() },
    )
}

fn place(arcade: &mut Arcade, rules: &Rules, item: &str, x: i32, y: i32, turns: u8) -> u32 {
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::Place {
                item: item.into(),
                at: Tile::new(x, y),
                rotation: Rotation::new(turns),
            },
        )
        .unwrap();
    arcade.objects.last_id()
}

fn refresh(arcade: &mut Arcade, rules: &Rules) {
    arcade.refresh_layout(&rules.catalog, &rules.tuning, &rules.combos);
}

fn step(arcade: &mut Arcade, rules: &Rules, tick: u64) -> Vec<Event> {
    arcade.step(
        &rules.catalog,
        &rules.tuning,
        &rules.perks,
        &rules.combos,
        Clock { tick, hz: 60 },
        &mut Loaded(0.015),
    )
}

fn showroom(rules: &Rules) -> Arcade {
    let mut arcade = Arcade::starter(&rules.tuning);
    arcade.cash = 1_000_000;
    arcade.level = rules.tuning.max_level;
    arcade.credit_tokens(LedgerReason::Combo, 100);
    for theme in &THEMES {
        arcade.discovered_combos.insert(theme.discovery.into());
    }
    arcade
}

#[test]
fn requirements_prevent_spending_and_themes_are_permanent_across_saves_and_branches() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    let before = save::encode(&arcade, 1.0);
    assert_eq!(
        equip(&mut arcade, &rules, "missing"),
        Err(Refusal::UnknownStyle)
    );
    assert_eq!(
        equip(&mut arcade, &rules, "retro"),
        Err(Refusal::Locked { level: 2 })
    );
    assert_eq!(save::encode(&arcade, 1.0), before);
    arcade.level = 2;
    assert_eq!(
        equip(&mut arcade, &rules, "retro"),
        Err(Refusal::ThemeDiscovery)
    );
    arcade.discovered_combos.insert("retro_row".into());
    arcade.credit_tokens(LedgerReason::Combo, 3);
    assert_eq!(
        equip(&mut arcade, &rules, "retro"),
        Err(Refusal::NotEnoughTokens { price: 4 })
    );
    assert!(arcade.cosmetics.is_empty());
    assert_eq!(
        (arcade.dirty, arcade.revision, arcade.golden_tokens),
        (0, 1, 3)
    );
    arcade.credit_tokens(LedgerReason::Combo, 1);
    equip(&mut arcade, &rules, "retro").unwrap();
    assert_eq!(arcade.paths_revision, arcade.revision);
    assert_eq!(
        equip(&mut arcade, &rules, "retro"),
        Err(Refusal::NothingToChange)
    );
    assert_eq!((arcade.golden_tokens, arcade.ledger.tokens_spent), (0, 4));
    let saved = save::decode(&save::encode(&arcade, 1.0)).unwrap();
    let mut back = save::restore(&saved, &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.theme().unwrap().id, "retro");
    let spent = back.ledger.tokens_spent;
    back.level = rules.tuning.max_level;
    back.ledger.lifetime_earned = 2_000_000;
    back.manage(
        &rules.catalog,
        &rules.tuning,
        &rules.perks,
        Order::Franchise,
    )
    .unwrap();
    assert_eq!(back.level, 1);
    assert_eq!(back.theme().unwrap().id, "retro");
    equip(&mut back, &rules, "default").unwrap();
    assert!(back.theme().is_none());
    equip(&mut back, &rules, "retro").unwrap();
    assert_eq!(back.cosmetics, ["retro"]);
    assert_eq!((back.golden_tokens, back.ledger.tokens_spent), (0, spent));
}

#[test]
fn matching_decor_needs_an_open_edge_of_the_rotated_footprint_and_never_stacks() {
    let rules = common::rules();
    let mut arcade = showroom(&rules);
    let id = place(&mut arcade, &rules, "pinball", 23, 35, 1);
    let statue = place(&mut arcade, &rules, "robot_statue", 24, 34, 0);
    equip(&mut arcade, &rules, "luxury").unwrap();
    assert_ne!(arcade.paths_revision, arcade.revision);
    refresh(&mut arcade, &rules);
    assert_eq!(arcade.theme_perk(id), Some(Perk::LuxuryTips));
    let edge = Edge::between(Tile::new(24, 35), Tile::new(24, 34)).unwrap();
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::SetInteriorWall {
                edge,
                present: true,
            },
        )
        .unwrap();
    refresh(&mut arcade, &rules);
    assert_eq!(arcade.theme_perk(id), None);
    arcade
        .apply(&rules.catalog, &rules.tuning, Command::Undo)
        .unwrap();
    place(&mut arcade, &rules, "robot_statue", 23, 34, 0);
    refresh(&mut arcade, &rules);
    assert_eq!(arcade.working_theme_games(), 1);
    arcade
        .apply(&rules.catalog, &rules.tuning, Command::Undo)
        .unwrap();
    arcade
        .apply(
            &rules.catalog,
            &rules.tuning,
            Command::Move {
                id: statue,
                at: Tile::new(25, 34),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    refresh(&mut arcade, &rules);
    assert_eq!(
        arcade.theme_perk(id),
        None,
        "a diagonal is not a shared edge"
    );
}

#[test]
fn all_six_themes_change_actual_plays_and_match_the_codex_catalog_and_art() {
    let rules = common::rules();
    let atlas = common::atlas();
    for (theme, (game, decor)) in THEMES.iter().zip([
        ("cabinet_retro", "plant_palm"),
        ("cabinet_space", "neon_sign"),
        ("claw_plush", "plush_shelf"),
        ("skee_ball", "arcade_sign"),
        ("dance_stage", "lava_lamp"),
        ("pinball", "robot_statue"),
    ]) {
        assert!(rules.combos.get(theme.discovery).is_some());
        assert!(hud::unlocks_at(&rules.catalog, &rules.perks, theme.level).contains(theme.name));
        let def = rules.catalog.item(game).unwrap();
        assert!(def.tags.iter().any(|tag| tag == theme.interest));
        for part in ["banner_n", "banner_w", "rug"] {
            assert!(atlas.find(&format!("themes/{}/{part}", theme.id)).is_some());
        }
        let mut arcade = showroom(&rules);
        if theme.perk == Perk::RhythmHype {
            arcade.location = 2; // Downtown also multiplies Hype from plays.
        }
        let object = place(&mut arcade, &rules, game, 23, 34, 0);
        place(&mut arcade, &rules, decor, 22, 34, 0);
        refresh(&mut arcade, &rules);
        let price = arcade.price_of(&rules.catalog, &rules.perks, object);
        equip(&mut arcade, &rules, theme.id).unwrap();
        let at = def.interaction_tiles(Tile::new(23, 34), Rotation::new(0))[0];
        arcade.crowd.last_id = 1;
        arcade.crowd.customers.push(Customer {
            id: 1,
            x: at.x as f32 + 0.5,
            y: at.y as f32 + 0.5,
            activity: Activity::Walking { object, slot: 0 },
            budget: 10_000,
            archetype: Archetype::Vip,
            plays: rules.tuning.vip_plays - 1,
            ..Customer::default()
        });
        step(&mut arcade, &rules, 1);
        assert_eq!(arcade.theme_perk(object), Some(theme.perk));
        assert_eq!(arcade.working_theme_games(), 1);
        let guest = arcade.crowd.get(1).unwrap();
        let Activity::Using { until, .. } = guest.activity else {
            panic!("no play for {game}")
        };
        match theme.perk {
            Perk::RetroPay => assert!(guest.spent > price),
            Perk::NeonJackpot => assert_eq!(arcade.jackpots, 1),
            Perk::PlushTickets => assert_eq!(guest.tickets, def.tickets_per_use * 3 / 2),
            Perk::SportsSpeed => assert_eq!(
                until,
                1 + (def.duration_seconds * 0.85 * 60.0).round() as u64
            ),
            Perk::RhythmHype => assert_eq!(arcade.hype.charge, 100.0 / arcade.hype.plays_to_fill() * 1.25 * 2.0),
            Perk::LuxuryTips => {
                let served = step(&mut arcade, &rules, until);
                assert!(served.iter().any(|event| matches!(event, Event::VipServed { tip, .. } if *tip == 2 * rules.tuning.vip_min_tip)));
            }
        }
        let ui = Ui {
            selected: object,
            ..Ui::default()
        };
        let hud = hud::snapshot(
            &arcade,
            &ui,
            &rules.catalog,
            &rules.tuning,
            &rules.perks,
            &rules.combos,
            1,
            60,
        );
        assert_eq!(hud.theme_name, theme.name);
        assert_eq!(hud.theme_games, 1);
        assert!(hud.selected.synergies.contains(&theme.name.to_owned()));
        equip(&mut arcade, &rules, "default").unwrap();
        refresh(&mut arcade, &rules);
        assert_eq!(arcade.working_theme_games(), 0);
        assert_eq!(arcade.price_of(&rules.catalog, &rules.perks, object), price);
    }
}

#[test]
fn a_theme_draws_interested_guests_without_replacing_both_interests() {
    let rules = common::rules();
    let mut arcade = showroom(&rules);
    place(&mut arcade, &rules, "cabinet_space", 23, 34, 0);
    equip(&mut arcade, &rules, "neon").unwrap();
    for tick in 1..=2 {
        arcade.crowd.arrival_progress = 1.0;
        step(&mut arcade, &rules, tick);
    }
    assert_eq!(arcade.crowd.get(1).unwrap().interests, ["retro", "retro"]);
    assert_eq!(arcade.crowd.get(2).unwrap().interests, ["retro", "space"]);
}

#[test]
fn the_world_changes_banners_and_mats_when_the_player_switches_themes() {
    let mut game = start();
    post(&mut game, "preset large");
    post(&mut game, "theme retro");
    assert_eq!(published_number(&game, "golden_tokens"), 116.0);
    assert_eq!(published_text(&game, "theme_name"), "Retro Paradise");
    assert!(published_number(&game, "theme_games") >= 1.0);
    assert!(!drawn(&game, "themes/retro/banner_n").is_empty());
    assert!(!drawn(&game, "themes/retro/banner_w").is_empty());
    assert!(!drawn(&game, "themes/retro/rug").is_empty());
    post(&mut game, "theme default");
    assert!(drawn(&game, "themes/retro/banner_n").is_empty());
    assert!(!drawn(&game, "world/mat").is_empty());
    post(&mut game, "theme retro");
    assert_eq!(published_number(&game, "golden_tokens"), 116.0);
}

#[test]
fn branches_share_purchases_but_keep_their_own_look_and_demos_stay_separate() {
    let mut game = start();
    post(&mut game, "start 100000");
    post(&mut game, "preset large");
    post(&mut game, "theme retro");
    post(&mut game, "branch open 2");
    assert_eq!(game.world().resource::<Arcade>().location, 2);
    post(&mut game, "theme default");
    post(&mut game, "branch visit 0");
    assert_eq!(published_text(&game, "theme_name"), "Retro Paradise");
    post(&mut game, "theme neon");
    post(&mut game, "branch visit 2");
    assert_eq!(published_text(&game, "theme_name"), "Original");
    post(&mut game, "theme neon");
    assert_eq!(published_text(&game, "theme_name"), "Neon Cyberpunk");
    assert_eq!(published_number(&game, "golden_tokens"), 110.0);
    post(&mut game, "return career");
    assert_eq!(published_text(&game, "theme_name"), "Original");
    assert!(game.world().resource::<Arcade>().cosmetics.is_empty());
    assert_eq!(published_number(&game, "golden_tokens"), 0.0);
}

#[test]
fn every_late_cabinet_has_a_matching_theme_and_decor_bonus() {
    let rules = common::rules();
    for (game, theme, decor) in [
        ("prism", "retro", "plant_palm"),
        ("pearl", "plush", "plush_shelf"),
        ("vinyl", "rhythm", "lava_lamp"),
        ("turbo", "sports", "arcade_sign"),
        ("orbit", "luxury", "robot_statue"),
        ("encore", "rhythm", "lava_lamp"),
    ] {
        let mut arcade = showroom(&rules);
        equip(&mut arcade, &rules, theme).unwrap();
        let id = place(&mut arcade, &rules, game, 23, 34, 0);
        place(&mut arcade, &rules, decor, 22, 34, 0);
        refresh(&mut arcade, &rules);
        assert_eq!(arcade.theme_perk(id), arcade.theme().map(|t| t.perk), "{game}");
    }
}
