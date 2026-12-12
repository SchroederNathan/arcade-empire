mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::hud::{
    bonus_text, snapshot, unlocks_at, welcome_tip, FeverHud, FranchiseHud, Hud, WelcomeHud,
};
use arcade_empire_logic::ui::{Tool, Ui, Welcome, BANNER_TICKS};
use arcade_empire_logic::Arcade;

fn hud(arcade: &Arcade, ui: &Ui, tick: u64) -> Hud {
    snapshot(
        arcade,
        ui,
        &common::catalog(),
        &common::tuning(),
        &common::perks(),
        &common::combos(),
        tick,
        60,
    )
}

fn place(arcade: &mut Arcade, item: &str, x: i32, y: i32) -> u32 {
    arcade
        .apply(
            &common::catalog(),
            &common::tuning(),
            Command::Place {
                item: item.into(),
                at: Tile::new(x, y),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    arcade.objects.iter().last().unwrap().id
}

fn refresh(arcade: &mut Arcade) {
    arcade.refresh_layout(&common::catalog(), &common::tuning(), &common::combos());
}

fn selecting(id: u32) -> Ui {
    Ui {
        selected: id,
        ..Ui::default()
    }
}

#[test]
fn the_shop_lists_every_item_floor_and_wall_with_its_lock_and_whether_the_player_can_pay() {
    let arcade = Arcade::starter(&common::tuning());
    let shop = hud(&arcade, &Ui::default(), 0).shop;
    let catalog = common::catalog();
    assert_eq!(
        shop.len(),
        catalog.items.len() + catalog.floors.len() + catalog.walls.len()
    );
    let row = |id: &str| shop.iter().find(|row| row.id == id).unwrap();
    let cabinet = row("cabinet_retro");
    assert_eq!(
        (cabinet.name.as_str(), cabinet.category.as_str()),
        ("Retro Cabinet", "arcade")
    );
    assert_eq!(
        (cabinet.price, cabinet.locked, cabinet.affordable),
        (200, false, true)
    );
    let racer = row("racing_sim");
    assert_eq!(
        (racer.level, racer.locked, racer.affordable),
        (7, true, false)
    );
    assert_eq!(row("marble").category, "floor");
    assert_eq!(
        (row("brick").category.as_str(), row("brick").active),
        ("wall", true)
    );
    assert!(!row("neon").active);
}

#[test]
fn the_row_of_the_active_tool_is_marked() {
    let arcade = Arcade::starter(&common::tuning());
    let ui = Ui {
        tool: Tool::Place {
            item: "bench".into(),
            rotation: Rotation::new(0),
        },
        ..Ui::default()
    };
    let hud = hud(&arcade, &ui, 0);
    assert_eq!(hud.tool, "place");
    let active: Vec<&str> = hud
        .shop
        .iter()
        .filter(|row| row.active && row.category != "wall")
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(active, ["bench"]);
}

#[test]
fn the_selected_item_shows_its_condition_takings_and_sale_price() {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade
        .apply(
            &catalog,
            &tuning,
            Command::Place {
                item: "cabinet_retro".into(),
                at: Tile::new(22, 34),
                rotation: Rotation::new(0),
            },
        )
        .unwrap();
    let id = arcade.objects.iter().next().unwrap().id;
    {
        let placed = arcade.objects.get_mut(id).unwrap();
        placed.condition = 0.636;
        placed.uses = 9;
        placed.earned = 18;
    }
    let none = hud(&arcade, &Ui::default(), 0);
    assert_eq!(none.selected.id, 0);
    assert!(none.can_undo);
    let ui = Ui {
        selected: id,
        ..Ui::default()
    };
    let selected = hud(&arcade, &ui, 0).selected;
    assert_eq!(selected.name, "Retro Cabinet");
    assert_eq!(
        (selected.condition, selected.uses, selected.earned),
        (64, 9, 18)
    );
    assert_eq!(selected.sell_price, 100);
}

#[test]
fn a_toast_shows_for_three_seconds() {
    let arcade = Arcade::starter(&common::tuning());
    let mut ui = Ui::default();
    ui.say("You need $120.", 600);
    assert_eq!(hud(&arcade, &ui, 600).toast, "You need $120.");
    assert_eq!(hud(&arcade, &ui, 779).toast, "You need $120.");
    assert_eq!(hud(&arcade, &ui, 780).toast, "");
    assert!(!hud(&arcade, &Ui::default(), 0).can_undo);
}

#[test]
fn the_selected_item_shows_its_price_and_what_a_repair_costs() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = Arcade::starter(&tuning);
    let id = arcade
        .objects
        .add("cabinet_retro", Tile::new(22, 34), Rotation::new(0));
    let ui = Ui {
        selected: id,
        ..Ui::default()
    };
    let fresh = hud(&arcade, &ui, 0).selected;
    assert_eq!(
        (
            fresh.price,
            fresh.price_step,
            fresh.repair_cost,
            fresh.broken
        ),
        (10, 0, 0, false)
    );
    arcade.objects.get_mut(id).unwrap().condition = 0.5;
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            arcade_empire_logic::manage::Order::StepPrice { id, up: true },
        )
        .unwrap();
    let worn = hud(&arcade, &ui, 0);
    assert_eq!((worn.selected.price, worn.selected.price_step), (15, 1));
    assert_eq!(
        (worn.selected.repair_cost, worn.selected.broken),
        (20, false)
    );
    assert_eq!(worn.repair_all, 20);
    assert!(worn.has_worn);
    assert_eq!((worn.items, worn.upkeep, worn.wages), (1, 8, 0));

    arcade.objects.get_mut(id).unwrap().condition = 0.2;
    let failing = hud(&arcade, &ui, 0);
    assert_eq!(failing.repair_all, 32, "a paid repair of a failing machine is not free");
    assert!(failing.has_worn && failing.selected.quick_fix);

    // The upkeep follows the machine's level as its pay does: 8 x 2.86 at level 5.
    arcade.objects.get_mut(id).unwrap().level = 5;
    assert_eq!(hud(&arcade, &ui, 0).upkeep, 23);
}

#[test]
fn staff_and_upgrades_are_listed_with_their_level_price_and_lock() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = Arcade::starter(&tuning);
    let rows = hud(&arcade, &Ui::default(), 0).perks;
    assert_eq!(rows.len(), perks.perks.len());
    let technician = rows.iter().find(|row| row.id == "technician").unwrap();
    assert_eq!(
        (technician.kind.as_str(), technician.level, technician.price),
        ("staff", 0, 800)
    );
    assert!(technician.locked && !technician.affordable);
    assert_eq!(technician.wage, 32);
    arcade.level = 2;
    arcade.cash = 1_000;
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            arcade_empire_logic::manage::Order::Hire {
                perk: "technician".into(),
            },
        )
        .unwrap();
    let hud = hud(&arcade, &Ui::default(), 0);
    let technician = hud.perks.iter().find(|row| row.id == "technician").unwrap();
    assert_eq!(
        (technician.level, technician.price, technician.locked),
        (1, 1280, false)
    );
    assert!(!technician.affordable);
    assert_eq!(technician.wage, 48, "the next technician draws half more");
    assert_eq!((hud.cash, hud.wages), (200, 32));
}

#[test]
fn the_hud_shows_the_fever_the_boost_the_tokens_and_the_waiting_jackpots() {
    let mut arcade = Arcade::starter(&common::tuning());
    arcade.hype.charge = 42.4;
    arcade.golden_tokens = 7;
    arcade.ledger.add_boost("income_2x", 90);
    arcade.pops.push(Pop {
        id: 1,
        object: 0,
        tile: Tile::new(22, 34),
        amount: 50,
        until_tick: 600,
    });
    let calm = hud(&arcade, &Ui::default(), 0);
    assert_eq!(
        calm.fever,
        FeverHud {
            charge: 42,
            active: false,
            seconds_left: 0,
            mult: 1.5
        }
    );
    assert_eq!(
        (calm.golden_tokens, calm.boost_2x_left, calm.active_pops),
        (7, 90, 1)
    );
    arcade.hype.fever_ticks = 61;
    let hot = hud(&arcade, &Ui::default(), 0).fever;
    assert_eq!((hot.active, hot.seconds_left), (true, 2));
}

#[test]
fn the_combo_book_lists_every_combo_and_marks_the_found_and_the_active_ones() {
    let mut arcade = Arcade::starter(&common::tuning());
    arcade.cash = 5_000;
    let none = hud(&arcade, &Ui::default(), 0);
    assert_eq!(
        (none.combos_total, none.combos_found, none.combos_active),
        (10, 0, 0)
    );
    assert_eq!(none.combos.len(), 10);
    let first = place(&mut arcade, "cabinet_retro", 21, 33);
    place(&mut arcade, "cabinet_retro", 22, 33);
    place(&mut arcade, "cabinet_retro", 23, 33);
    refresh(&mut arcade);
    let found = hud(&arcade, &selecting(first), 0);
    assert_eq!((found.combos_found, found.combos_active), (1, 1));
    let row = |id: &str| found.combos.iter().find(|row| row.id == id).unwrap();
    let retro = row("retro_row");
    assert_eq!(
        (retro.name.as_str(), retro.bonus.as_str()),
        ("Retro Row", "+20% pay")
    );
    assert!(retro.discovered && retro.active && !retro.riddle.is_empty());
    assert!(!row("speedway").discovered && !row("speedway").active);
    assert_eq!(row("speedway").bonus, "+25% pay · -10% play time");
    assert_eq!(found.selected.synergies, ["Retro Row +20%"]);

    let sold = arcade.objects.iter().last().unwrap().id;
    arcade
        .apply(
            &common::catalog(),
            &common::tuning(),
            Command::Sell { id: sold },
        )
        .unwrap();
    refresh(&mut arcade);
    let broken_up = hud(&arcade, &selecting(first), 0);
    assert_eq!((broken_up.combos_found, broken_up.combos_active), (1, 0));
    assert!(broken_up.selected.synergies.is_empty());
    let retro = broken_up
        .combos
        .iter()
        .find(|row| row.id == "retro_row")
        .unwrap();
    assert!(retro.discovered && !retro.active);
}

#[test]
fn a_combo_bonus_names_everything_that_the_combo_gives() {
    let combos = common::combos();
    let text = |id: &str| bonus_text(combos.get(id).unwrap());
    assert_eq!(text("claw_corner"), "+25% pay · +1% jackpot");
    assert_eq!(text("snack_stop"), "+25% pay · +5 mood");
    assert_eq!(text("winners_circle"), "+30% ticket value");
    assert_eq!(text("rhythm_pit"), "+30% pay · +100% Hype");
}

#[test]
fn a_shop_row_hints_at_a_combo_that_one_more_item_completes() {
    let mut arcade = Arcade::starter(&common::tuning());
    arcade.cash = 5_000;
    let hinted = |arcade: &Arcade| -> Vec<String> {
        hud(arcade, &Ui::default(), 0)
            .shop
            .into_iter()
            .filter(|row| row.combo_hint)
            .map(|row| row.id)
            .collect()
    };
    assert!(hinted(&arcade).is_empty(), "an empty floor hints at nothing");
    place(&mut arcade, "cabinet_retro", 21, 33);
    refresh(&mut arcade);
    assert!(
        hinted(&arcade).is_empty(),
        "one cabinet is two items away from Retro Row"
    );
    place(&mut arcade, "cabinet_retro", 22, 33);
    refresh(&mut arcade);
    assert_eq!(
        hinted(&arcade),
        ["cabinet_retro"],
        "a locked item is not hinted"
    );
    arcade.level = 5;
    let open = hinted(&arcade);
    for retro in ["cabinet_retro", "cabinet_puzzle", "cabinet_space", "pinball"] {
        assert!(open.contains(&retro.to_owned()), "{retro} in {open:?}");
    }
    assert!(!open.contains(&"plant_palm".to_owned()));
    assert!(!open.contains(&"claw_plush".to_owned()));

    let mut apart = Arcade::starter(&common::tuning());
    place(&mut apart, "cabinet_retro", 21, 33);
    place(&mut apart, "cabinet_retro", 26, 36);
    refresh(&mut apart);
    assert!(
        hinted(&apart).is_empty(),
        "two cabinets far apart are not one item away"
    );

    place(&mut arcade, "cabinet_retro", 23, 33);
    refresh(&mut arcade);
    assert!(
        !hinted(&arcade).contains(&"cabinet_retro".to_owned()),
        "an active combo needs no hint"
    );
}

#[test]
fn the_selected_machine_shows_its_level_its_upgrade_and_its_state() {
    let mut arcade = Arcade::starter(&common::tuning());
    let id = place(&mut arcade, "cabinet_retro", 22, 34);
    let fresh = hud(&arcade, &selecting(id), 0).selected;
    assert_eq!((fresh.level, fresh.max_level), (1, 5));
    assert_eq!((fresh.upgrade_cost, fresh.affordable_upgrade), (200, true));
    assert_eq!((fresh.status.as_str(), fresh.quick_fix), ("idle", false));
    assert!(fresh.income_per_min > 0);
    assert!(fresh.next_income_per_min > fresh.income_per_min);

    arcade.cash = 10;
    assert!(!hud(&arcade, &selecting(id), 0).selected.affordable_upgrade);
    arcade.objects.get_mut(id).unwrap().level = 5;
    let top = hud(&arcade, &selecting(id), 0).selected;
    assert_eq!((top.level, top.upgrade_cost, top.affordable_upgrade), (5, 0, false));
    assert_eq!(top.next_income_per_min, top.income_per_min);
    assert!(top.income_per_min > fresh.next_income_per_min);

    arcade.objects.get_mut(id).unwrap().condition = 0.2;
    let worn = hud(&arcade, &selecting(id), 0).selected;
    assert_eq!((worn.status.as_str(), worn.quick_fix), ("worn", true));
    arcade.objects.get_mut(id).unwrap().condition = 0.0;
    let broken = hud(&arcade, &selecting(id), 0).selected;
    assert_eq!((broken.status.as_str(), broken.quick_fix), ("broken", true));
    assert_eq!(broken.income_per_min, 0);

    arcade.cash = 1000;
    let palm = place(&mut arcade, "plant_palm", 24, 36);
    let decor = hud(&arcade, &selecting(palm), 0).selected;
    assert_eq!((decor.level, decor.max_level, decor.upgrade_cost), (0, 0, 0));
    assert_eq!((decor.status.as_str(), decor.quick_fix), ("idle", false));
    assert_eq!(decor.income_per_min, 0);
}

#[test]
fn a_banner_shows_for_three_and_a_half_seconds_and_then_hides() {
    let (catalog, perks) = (common::catalog(), common::perks());
    let arcade = Arcade::starter(&common::tuning());
    let mut ui = Ui::default();
    let quiet = hud(&arcade, &ui, 0);
    assert!(!quiet.level_up_show && !quiet.combo_show);
    assert_eq!((quiet.level_up_seq, quiet.combo_seq, quiet.gain_seq), (0, 0, 0));

    let unlocks = unlocks_at(&catalog, &perks, 2);
    assert!(unlocks.contains(&catalog.item("cabinet_puzzle").unwrap().name));
    assert!(unlocks.contains(&perks.get("technician").unwrap().name));
    assert!(!unlocks.contains(&catalog.item("racing_sim").unwrap().name));
    ui.cheer.level_up(2, unlocks.clone(), 100);
    ui.cheer.combo("Retro Row".into(), "+20% pay".into(), 130);
    ui.cheer.gained(0);
    ui.cheer.gained(45);
    let shown = hud(&arcade, &ui, 100 + BANNER_TICKS - 1);
    assert!(shown.level_up_show && shown.combo_show);
    assert_eq!((shown.level_up_seq, shown.level_up_to), (1, 2));
    assert_eq!(shown.level_up_unlocks, unlocks);
    assert_eq!(
        (shown.combo_seq, shown.combo_name.as_str(), shown.combo_bonus.as_str()),
        (1, "Retro Row", "+20% pay")
    );
    assert_eq!((shown.gain, shown.gain_seq), (45, 1));
    let later = hud(&arcade, &ui, 100 + BANNER_TICKS);
    assert!(!later.level_up_show && later.combo_show);
    assert!(!hud(&arcade, &ui, 130 + BANNER_TICKS).combo_show);
    assert_eq!(BANNER_TICKS, 210);
}

#[test]
fn the_franchise_panel_shows_the_stars_and_what_they_add() {
    let mut arcade = Arcade::starter(&common::tuning());
    assert_eq!(
        hud(&arcade, &Ui::default(), 0).franchise,
        FranchiseHud {
            unlocked: false,
            location: 1,
            ..FranchiseHud::default()
        }
    );
    arcade.ledger.lifetime_earned = 150_000;
    assert!(!hud(&arcade, &Ui::default(), 0).franchise.unlocked, "the earnings alone do not open it");
    arcade.level = 10;
    arcade.franchise_stars = 2;
    arcade.stars_awarded = 1;
    arcade.location = 1;
    assert_eq!(
        hud(&arcade, &Ui::default(), 0).franchise,
        FranchiseHud {
            unlocked: true,
            location: 2,
            stars: 2,
            pending_stars: 2,
            bonus_pct: 30,
            next_bonus_pct: 60,
            lifetime: 150_000,
        }
    );
}

#[test]
fn the_welcome_panel_shows_the_time_away_the_money_and_a_tip() {
    let (catalog, perks) = (common::catalog(), common::perks());
    let mut arcade = Arcade::starter(&common::tuning());
    assert_eq!(
        hud(&arcade, &Ui::default(), 0).welcome,
        WelcomeHud::default()
    );
    assert_eq!(
        welcome_tip(&arcade, &catalog, &perks),
        "Place a machine to bring in guests."
    );
    let id = place(&mut arcade, "cabinet_retro", 22, 34);
    assert_eq!(
        welcome_tip(&arcade, &catalog, &perks),
        "Upgrade your busiest machine to earn more every minute."
    );
    arcade.level = 2;
    assert_eq!(
        welcome_tip(&arcade, &catalog, &perks),
        "Hire a technician to keep the machines running while you are away."
    );
    arcade.objects.get_mut(id).unwrap().condition = 0.3;
    assert_eq!(
        welcome_tip(&arcade, &catalog, &perks),
        "A machine is worn. Tap it for a free quick fix and a tip."
    );
    arcade.objects.get_mut(id).unwrap().condition = 0.0;
    let tip = welcome_tip(&arcade, &catalog, &perks);
    assert_eq!(tip, "A machine broke down. Tap it to repair it for free.");
    let mut ui = Ui::default();
    ui.cheer.welcome = Welcome {
        show: true,
        away_minutes: 90,
        earned: 1234,
        tip: tip.clone(),
    };
    assert_eq!(
        hud(&arcade, &ui, 0).welcome,
        WelcomeHud {
            show: true,
            away_minutes: 90,
            earned: 1234,
            tip,
        }
    );
}

#[test]
fn the_hud_shows_the_featured_contract_and_the_whole_board() {
    let mut arcade = Arcade::starter(&common::tuning());
    let start = hud(&arcade, &Ui::default(), 0);
    assert_eq!(start.goal.title, "First cabinet");
    assert_eq!((start.goal.lane, start.goal.lane_name.as_str()), (0, "Growth"));
    assert_eq!((start.goal.progress, start.goal.target, start.goal.ready), (0, 1, false));
    assert_eq!(start.board.lanes.len(), 3);
    let names: Vec<&str> = start.board.lanes.iter().map(|lane| lane.lane_name.as_str()).collect();
    assert_eq!(names, ["Growth", "Mastery", "Operations"]);
    let titles: Vec<&str> = start.board.lanes.iter().map(|lane| lane.title.as_str()).collect();
    assert_eq!(titles, ["First cabinet", "Combo hunter", "First regulars"]);
    assert_eq!(
        (start.board.chapter, start.board.chapter_name.as_str(), start.board.chapter_done, start.board.chapter_total),
        (1, "Opening Night", 0, 9)
    );
    assert_eq!((start.board.bonus_cash, start.board.bonus_tokens, start.board.ready), (150, 5, 0));
    assert_eq!(
        (start.board.lanes[1].reward_cash, start.board.lanes[1].reward_xp, start.board.lanes[1].reward_tokens),
        (60, 5, 1)
    );

    place(&mut arcade, "cabinet_retro", 22, 34);
    arcade.crowd.served = 4;
    let later = hud(&arcade, &Ui::default(), 0);
    assert_eq!(later.board.ready, 1);
    assert!(later.goal.ready && later.board.lanes[0].ready && !later.board.lanes[2].ready);
    assert_eq!((later.board.lanes[2].progress, later.board.lanes[2].target), (4, 5));
    assert_eq!(later.goal, later.board.lanes[0], "the featured contract is the ready lane");
}

#[test]
fn a_wall_drag_shows_how_many_walls_it_builds_or_removes() {
    use arcade_empire_logic::grid::{Edge, Side};
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    let mut ui = Ui {
        tool: Tool::Wall { side: Side::North },
        dragging: true,
        drag_start: [21.5, 35.1],
        drag_end: [24.5, 35.2],
        ..Ui::default()
    };
    let label = |arcade: &Arcade, ui: &Ui| {
        let hud = hud(arcade, ui, 0);
        (hud.drag_label, hud.drag_ok)
    };
    assert_eq!(label(&arcade, &ui), ("4 walls".to_owned(), true));
    assert_eq!(hud(&arcade, &ui, 0).tool, "wall");
    assert_eq!(hud(&arcade, &ui, 0).active_name, "Interior Wall");
    ui.drag_end = [21.6, 35.2];
    assert_eq!(label(&arcade, &ui), ("1 wall".to_owned(), true));
    // A run across the room closes its back half, and the plan opens a doorway.
    ui.drag_end = [26.5, 35.2];
    assert_eq!(label(&arcade, &ui), ("6 walls + door".to_owned(), true));
    let edges: Vec<Edge> = (21..=24).map(|x| Edge::new(x, 35, Side::North)).collect();
    let run = Command::SetInteriorWalls {
        edges,
        present: true,
        auto_door: true,
    };
    arcade.apply(&catalog, &tuning, run).unwrap();
    // The drag begins on a wall, so it removes the walls that it covers.
    ui.drag_start = [22.5, 35.0];
    ui.drag_end = [26.5, 35.0];
    assert_eq!(label(&arcade, &ui), ("Remove 3 walls".to_owned(), true));
    ui.drag_end = [22.6, 35.0];
    assert_eq!(label(&arcade, &ui), ("Remove 1 wall".to_owned(), true));
    // A run with no floor under it is refused with the reason.
    ui.drag_start = [21.5, 31.0];
    ui.drag_end = [26.5, 31.0];
    let refused = ("A wall needs floor on both sides.".to_owned(), false);
    assert_eq!(label(&arcade, &ui), refused);
    // Without a drag the label is empty.
    ui.dragging = false;
    assert_eq!(label(&arcade, &ui), (String::new(), true));
}

#[test]
fn shop_and_preview_show_the_same_recovery_prices_as_building() {
    let mut arcade = Arcade::starter(&common::tuning());
    arcade.cash = 0;
    let ui = Ui {
        tool: Tool::Place {
            item: "cabinet_retro".into(),
            rotation: Rotation::default(),
        },
        hover: Tile::new(22, 34),
        hovering: true,
        ..Ui::default()
    };
    let offer = hud(&arcade, &ui, 0);
    let row = offer.shop.iter().find(|r| r.id == "cabinet_retro").unwrap();
    assert!(row.affordable && row.detail.contains("Loaner"));
    assert!(offer.ghost_ok && offer.active_name.contains("loaner"));
    assert_eq!((row.price, offer.active_price), (0, 0));
    let id = place(&mut arcade, "cabinet_retro", 22, 34);
    let selected = hud(&arcade, &selecting(id), 0).selected;
    assert!(selected.name.contains("Loaner"));
    assert_eq!(selected.sell_price, 0);
    let next = hud(&arcade, &ui, 0);
    assert_eq!(next.active_price, 236);
    assert!(!next.ghost_ok);

    let mut bare = Arcade::starter(&common::tuning());
    bare.cash = 0;
    bare.apply(
        &common::catalog(),
        &common::tuning(),
        Command::RemoveFloor {
            from: Arcade::START_ROOM.0,
            to: Arcade::START_ROOM.1,
        },
    )
    .unwrap();
    let floor = hud(
        &bare,
        &Ui {
            tool: Tool::Floor {
                style: Arcade::START_FLOOR.into(),
            },
            dragging: true,
            drag_from: Tile::new(24, 37),
            drag_to: Tile::new(24, 38),
            ..Ui::default()
        },
        0,
    );
    let row = floor
        .shop
        .iter()
        .find(|r| r.id == Arcade::START_FLOOR)
        .unwrap();
    assert_eq!((row.price, floor.active_price), (0, 0));
    assert!(row.affordable && floor.drag_ok);
    assert_eq!(floor.drag_label, "+2 floor tiles · $0");
}
