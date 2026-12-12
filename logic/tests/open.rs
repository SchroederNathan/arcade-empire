mod common;

use arcade_empire_logic::crowd::{Activity, Customer};
use arcade_empire_logic::iso;
use arcade_empire_logic::scene::{AlertBadge, PopupSprite, Walker};
use arcade_empire_logic::{Arcade, ArcadeEmpire};
use common::{atlas, post, published_number, published_text, start, tap_tile};
use exact_game::{Sim, Sprite, Transform};

fn open_with_cabinets(count: i32) -> Sim<ArcadeEmpire> {
    let mut game = start();
    post(&mut game, "tool place cabinet_retro");
    for i in 0..count {
        let room = Arcade::START_ROOM.0;
        tap_tile(&mut game, room.x + 2 * i, room.y);
    }
    post(&mut game, "tool inspect");
    game
}

fn walkers(game: &Sim<ArcadeEmpire>) -> Vec<(u32, Transform)> {
    game.world()
        .query::<(&Walker, &Transform)>()
        .iter()
        .map(|(_, (walker, transform))| (walker.id, *transform))
        .collect()
}

#[test]
fn customers_come_to_a_machine_and_the_cash_on_the_hud_goes_up() {
    let mut game = open_with_cabinets(1);
    assert_eq!(published_number(&game, "cash"), 400.0);
    assert_eq!(published_number(&game, "customers"), 0.0);
    game.run(45_000.0);
    assert!(published_number(&game, "customers") >= 1.0);
    assert!(published_number(&game, "cash") > 400.0);
    assert!(!walkers(&game).is_empty());
}

#[test]
fn each_customer_has_one_sprite_drawn_where_the_customer_stands() {
    let mut game = open_with_cabinets(2);
    for _ in 0..40 {
        game.run(1_000.0);
        let arcade = game.world().resource::<Arcade>();
        let shown = walkers(&game);
        assert_eq!(shown.len(), arcade.crowd.customers.len());
        for customer in &arcade.crowd.customers {
            let (_, transform) = shown.iter().find(|(id, _)| *id == customer.id).unwrap();
            assert_eq!(
                transform.position.truncate(),
                iso::to_world(customer.x, customer.y)
            );
        }
    }
}

#[test]
fn a_customer_nearer_to_the_viewer_is_drawn_in_front() {
    let mut game = open_with_cabinets(2);
    game.run(30_000.0);
    let arcade = game.world().resource::<Arcade>();
    let shown = walkers(&game);
    for a in &arcade.crowd.customers {
        for b in &arcade.crowd.customers {
            if a.x + a.y > b.x + b.y {
                let z = |id: u32| {
                    shown
                        .iter()
                        .find(|(other, _)| *other == id)
                        .unwrap()
                        .1
                        .position
                        .z
                };
                assert!(z(a.id) > z(b.id));
            }
        }
    }
}

#[test]
fn a_machine_shows_its_active_frames_only_while_a_customer_plays() {
    let mut game = open_with_cabinets(1);
    let atlas = atlas();
    let idle: Vec<[u16; 4]> = atlas
        .frames("machines/cabinet_retro", "idle", 0)
        .iter()
        .map(|frame| frame.frame())
        .collect();
    let active: Vec<[u16; 4]> = atlas
        .frames("machines/cabinet_retro", "active", 0)
        .iter()
        .map(|frame| frame.frame())
        .collect();
    let (mut lit, mut dark) = (0, 0);
    for _ in 0..600 {
        game.run(100.0);
        let frame = game.world().require::<Sprite>("object-1").frame;
        let playing = game.world().resource::<Arcade>().crowd.in_use(1);
        if playing {
            assert!(active.contains(&frame));
            lit += 1;
        } else {
            assert!(idle.contains(&frame));
            dark += 1;
        }
    }
    assert!(lit > 0 && dark > 0, "lit {lit}, dark {dark}");
}

#[test]
fn the_hud_shows_income_satisfaction_and_experience() {
    let mut game = open_with_cabinets(2);
    assert_eq!(published_number(&game, "satisfaction"), 50.0);
    assert_eq!(published_number(&game, "xp_next"), 20.0);
    game.run(125_000.0);
    assert!(published_number(&game, "income") > 0.0);
    assert!(published_number(&game, "xp") + published_number(&game, "level") > 1.0);
    assert!(published_number(&game, "satisfaction") > 50.0);
}

#[test]
fn a_new_level_is_announced() {
    let mut game = open_with_cabinets(2);
    let mut announced = false;
    for _ in 0..300 {
        game.run(1_000.0);
        announced |= published_text(&game, "toast") == "Level 2! New items in the shop.";
    }
    assert!(announced);
    assert!(published_number(&game, "level") >= 2.0);
}

#[test]
fn an_open_arcade_saves_and_a_fresh_process_restores_it() {
    let mut game = open_with_cabinets(2);
    game.run(40_000.0);
    assert!(!walkers(&game).is_empty());
    let saved = game.save().unwrap();
    let mut fresh = start();
    fresh.restore(&saved).unwrap();
    assert_eq!(fresh.world().hash(), game.world().hash());
    game.run(5_000.0);
    fresh.run(5_000.0);
    assert_eq!(fresh.world().hash(), game.world().hash());
}

#[test]
fn a_full_queue_shows_an_alert_until_a_place_opens_up() {
    let mut game = open_with_cabinets(1);
    assert_eq!(game.world().query::<&AlertBadge>().iter().count(), 0);
    {
        let mut arcade = game.world_mut().resource_mut::<Arcade>();
        let crowd = &mut arcade.crowd;
        crowd.customers.push(Customer {
            id: 1,
            x: 21.5,
            y: 34.5,
            activity: Activity::Using { object: 1, slot: 0, until: u64::MAX },
            ..Customer::default()
        });
        for i in 0..common::tuning().max_queue {
            crowd.customers.push(Customer {
                id: i + 2,
                x: 21.5 + i as f32,
                y: 35.5,
                activity: Activity::Waiting { object: 1, since: 0 },
                patience: 100.0,
                ..Customer::default()
            });
        }
        crowd.last_id = crowd.customers.len() as u32;
    }
    game.run(100.0);
    let badges: Vec<_> = game.world().query::<(&AlertBadge, &Sprite)>().iter()
        .map(|(_, (badge, sprite))| (badge.object, sprite.frame))
        .collect();
    assert_eq!(badges, [(1, atlas().find("fx/angry").unwrap().frame())]);
    game.world_mut().resource_mut::<Arcade>().crowd.customers.pop();
    game.run(100.0);
    assert_eq!(game.world().query::<&AlertBadge>().iter().count(), 0);
}

#[test]
fn paying_guests_spawn_floating_coin_popups() {
    let mut game = open_with_cabinets(2);
    let mut saw_popup = false;
    for _ in 0..300 {
        game.run(200.0);
        if game.world().query::<&PopupSprite>().iter().count() > 0 {
            saw_popup = true;
            break;
        }
    }
    assert!(saw_popup, "expected coin popup when a customer plays");
}
