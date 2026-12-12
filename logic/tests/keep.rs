mod common;

use arcade_empire_logic::save::{decode, Save};
use arcade_empire_logic::{Arcade, ArcadeEmpire};
use common::{post, published_number, published_text, start, tap_tile};
use exact_game::{Sim, Transform};

const NOON: f64 = 1_795_996_112_395.0;

fn saves(game: &mut Sim<ArcadeEmpire>) -> Vec<Save> {
    game.take_messages()
        .iter()
        .filter_map(|message| message.strip_prefix("save "))
        .map(|text| decode(text).unwrap())
        .collect()
}

fn latest_save_text(game: &mut Sim<ArcadeEmpire>) -> String {
    let messages = game.take_messages();
    let last = messages
        .iter()
        .rev()
        .find_map(|message| message.strip_prefix("save "));
    last.expect("the world sent no save").to_owned()
}

fn place_cabinet(game: &mut Sim<ArcadeEmpire>) {
    post(game, "tool place cabinet_retro");
    let room = Arcade::START_ROOM.0;
    tap_tile(game, room.x + 1, room.y + 1);
    post(game, "tool inspect");
}

#[test]
fn the_world_says_hello_until_the_host_answers() {
    let mut game = start();
    game.run(2_500.0);
    let greetings = game
        .take_messages()
        .iter()
        .filter(|message| *message == "hello")
        .count();
    assert!(greetings >= 2, "{greetings} greetings");
    post(&mut game, &format!("start {NOON}"));
    game.take_messages();
    game.run(3_000.0);
    assert!(game.take_messages().is_empty());
}

#[test]
fn no_save_is_sent_before_the_host_answers_or_while_nothing_changes() {
    let mut game = start();
    place_cabinet(&mut game);
    game.run(30_000.0);
    assert!(
        saves(&mut game).is_empty(),
        "a save before the host answered"
    );

    let mut idle = start();
    post(&mut idle, &format!("start {NOON}"));
    idle.run(30_000.0);
    assert!(saves(&mut idle).is_empty(), "a save of an unchanged arcade");
}

#[test]
fn a_construction_change_is_saved_within_a_second_with_the_hosts_time() {
    let mut game = start();
    post(&mut game, &format!("start {NOON}"));
    let started = f64::from(game.world().now().seconds());
    place_cabinet(&mut game);
    game.run(1_200.0);
    let sent = saves(&mut game);
    let save = sent.last().expect("no save after a change");
    assert_eq!(save.cash, 400);
    assert_eq!(save.version, arcade_empire_logic::save::VERSION);
    assert_eq!(save.objects.split(',').count(), 1, "one item: {}", save.objects);
    let elapsed_ms = (f64::from(game.world().now().seconds()) - started) * 1000.0;
    assert!(save.saved_at_ms > NOON && save.saved_at_ms <= NOON + elapsed_ms + 100.0);
}

#[test]
fn takings_are_saved_every_ten_seconds() {
    let mut game = start();
    post(&mut game, &format!("start {NOON}"));
    place_cabinet(&mut game);
    game.run(3_000.0);
    game.take_messages();
    game.run(120_000.0);
    let sent = saves(&mut game);
    assert!(
        (4..=12).contains(&sent.len()),
        "{} saves in two minutes",
        sent.len()
    );
    assert!(sent.last().unwrap().cash > 400);
    assert!(sent
        .windows(2)
        .all(|pair| pair[1].saved_at_ms - pair[0].saved_at_ms >= 9_900.0));
}

#[test]
fn a_saved_arcade_loads_into_a_new_game_and_is_drawn() {
    let mut first = start();
    post(&mut first, &format!("start {NOON}"));
    place_cabinet(&mut first);
    first.run(1_500.0);
    let text = latest_save_text(&mut first);

    let mut second = start();
    assert!(second.world().resource::<Arcade>().objects.is_empty());
    // The load is at the moment of the save, so no time away is paid.
    let saved_at = decode(&text).unwrap().saved_at_ms;
    post(&mut second, &format!("load {saved_at} {text}"));
    {
        let arcade = second.world().resource::<Arcade>();
        assert_eq!(arcade.objects.len(), 1);
        assert_eq!(arcade.cash, 400);
    }
    assert_eq!(published_number(&second, "cash"), 400.0);
    assert!(second.world().get::<Transform>("object-1").is_some());
    second.take_messages();
    second.run(3_000.0);
    assert!(!second.take_messages().contains(&"hello".to_owned()));
}

#[test]
fn time_away_pays_and_the_player_is_told() {
    let mut first = start();
    post(&mut first, &format!("start {NOON}"));
    place_cabinet(&mut first);
    first.run(125_000.0);
    let text = latest_save_text(&mut first);
    let saved = decode(&text).unwrap();
    assert!(saved.income_per_minute > 0);

    let mut second = start();
    let hour = 3_600_000.0;
    post(
        &mut second,
        &format!("load {} {text}", saved.saved_at_ms + hour),
    );
    let earned = saved.income_per_minute * 60 / 2;
    assert_eq!(
        published_number(&second, "cash"),
        (saved.cash + earned) as f64
    );
    assert_eq!(
        published_text(&second, "toast"),
        format!("Welcome back! You earned ${earned} while you were away.")
    );
}

#[test]
fn a_save_that_cannot_be_read_leaves_the_arcade_alone_and_tells_the_host() {
    let mut game = start();
    place_cabinet(&mut game);
    game.take_messages();
    post(&mut game, &format!("load {NOON} {{\"version\":99}}"));
    assert!(game.take_messages().contains(&"loadfailed".to_owned()));
    assert_eq!(
        published_text(&game, "toast"),
        "The saved arcade could not be read."
    );
    assert_eq!(game.world().resource::<Arcade>().objects.len(), 1);
    assert_eq!(published_number(&game, "cash"), 400.0);
}

#[test]
fn test_worlds_keep_the_last_career_build_even_before_its_autosave() {
    let mut game = start();
    post(&mut game, &format!("start {NOON}"));
    place_cabinet(&mut game);
    post(&mut game, "preset large");
    let checkpoint = latest_save_text(&mut game);
    assert_eq!(decode(&checkpoint).unwrap().cash, 400);
    assert!(game.world().resource::<Arcade>().franchise_unlocked());
    post(&mut game, "preset small");
    game.run(11_000.);
    assert!(saves(&mut game).is_empty());
    post(&mut game, "return career");
    let back = game.world().resource::<Arcade>();
    assert_eq!(back.objects.len(), 1);
    assert_eq!(back.level, 1);
    assert_eq!(back.golden_tokens, 0);
}
