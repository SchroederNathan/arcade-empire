use arcade_empire_logic::grid::Side;
use arcade_empire_logic::ui::{Cheer, HudMessage, Tool, Welcome, BANNER_TICKS};

#[test]
fn hud_messages_parse_to_typed_messages() {
    assert_eq!(HudMessage::parse("tool inspect"), Some(HudMessage::Inspect));
    assert_eq!(
        HudMessage::parse("tool place cabinet_retro"),
        Some(HudMessage::Place {
            item: "cabinet_retro".into()
        })
    );
    assert_eq!(
        HudMessage::parse("tool floor wood_warm"),
        Some(HudMessage::Floor {
            style: "wood_warm".into()
        })
    );
    assert_eq!(HudMessage::parse("tool erase"), Some(HudMessage::Erase));
    assert_eq!(HudMessage::parse("tool land"), Some(HudMessage::Land));
    assert_eq!(HudMessage::parse("tool wall"), Some(HudMessage::Wall));
    assert_eq!(HudMessage::parse("tool door"), Some(HudMessage::Door));
    assert_eq!(
        HudMessage::parse("wallstyle neon"),
        Some(HudMessage::WallStyle {
            style: "neon".into()
        })
    );
    assert_eq!(HudMessage::parse("  rotate "), Some(HudMessage::Rotate));
    assert_eq!(HudMessage::parse("move"), Some(HudMessage::MoveSelected));
    assert_eq!(HudMessage::parse("sell"), Some(HudMessage::SellSelected));
    assert_eq!(HudMessage::parse("deselect"), Some(HudMessage::Deselect));
    assert_eq!(HudMessage::parse("undo"), Some(HudMessage::Undo));
    assert_eq!(HudMessage::parse("repair"), Some(HudMessage::Repair));
    assert_eq!(HudMessage::parse("repair all"), Some(HudMessage::RepairAll));
    assert_eq!(HudMessage::parse("price up"), Some(HudMessage::PriceUp));
    assert_eq!(HudMessage::parse("price down"), Some(HudMessage::PriceDown));
    assert_eq!(
        HudMessage::parse("hire technician"),
        Some(HudMessage::Hire {
            perk: "technician".into()
        })
    );
    assert_eq!(
        HudMessage::parse("dismiss host"),
        Some(HudMessage::Dismiss {
            perk: "host".into()
        })
    );
}

#[test]
fn a_message_the_world_does_not_know_is_ignored() {
    for text in [
        "",
        "tool",
        "tool place",
        "tool place a b",
        "tool fly",
        "explode",
        "undo now",
        "boost",
        "grant",
        "upgrade now",
        "quickfix 3",
        "franchise please",
    ] {
        assert_eq!(HudMessage::parse(text), None, "{text:?}");
    }
}

#[test]
fn floor_erase_land_and_wall_tools_take_a_one_finger_drag_from_the_camera() {
    let floor = Tool::Floor {
        style: "marble".into(),
    };
    let wall = Tool::Wall { side: Side::West };
    assert!(floor.drags() && Tool::Erase.drags() && Tool::Land.drags() && wall.drags());
    for tool in [Tool::Inspect, Tool::Door] {
        assert!(!tool.drags(), "{}", tool.name());
    }
    assert_eq!(wall.name(), "wall", "the HUD knows the tool by one name on both sides");
    assert_eq!(floor.name(), "floor");
    assert_eq!(Tool::default().name(), "inspect");
}

#[test]
fn the_messages_of_the_machine_the_boosts_and_the_franchise_parse() {
    assert_eq!(
        HudMessage::parse("upgrade"),
        Some(HudMessage::UpgradeSelected)
    );
    assert_eq!(
        HudMessage::parse("quickfix"),
        Some(HudMessage::QuickFixSelected)
    );
    assert_eq!(
        HudMessage::parse("boost income_2x"),
        Some(HudMessage::UseBoost {
            kind: "income_2x".into()
        })
    );
    assert_eq!(
        HudMessage::parse("boost fever_now"),
        Some(HudMessage::UseBoost {
            kind: "fever_now".into()
        })
    );
    assert_eq!(HudMessage::parse("franchise"), Some(HudMessage::Franchise));
    assert_eq!(
        HudMessage::parse("grant welcome_tokens"),
        Some(HudMessage::Grant {
            id: "welcome_tokens".into()
        })
    );
}

#[test]
fn dismiss_welcome_closes_the_panel_and_dismiss_with_a_role_lets_staff_go() {
    assert_eq!(
        HudMessage::parse("dismiss welcome"),
        Some(HudMessage::DismissWelcome)
    );
    assert_eq!(
        HudMessage::parse("dismiss cleaner"),
        Some(HudMessage::Dismiss {
            perk: "cleaner".into()
        })
    );
}

#[test]
fn a_celebration_counts_up_and_shows_until_its_tick() {
    let mut cheer = Cheer::default();
    assert!(!cheer.level_up_shown(0) && !cheer.combo_shown(0));
    cheer.level_up(3, "Fighter Cabinet".into(), 100);
    assert!(cheer.level_up_shown(100) && cheer.level_up_shown(100 + BANNER_TICKS - 1));
    assert!(!cheer.level_up_shown(100 + BANNER_TICKS));
    cheer.level_up(4, String::new(), 400);
    assert_eq!((cheer.level_up_seq, cheer.level_up_to), (2, 4));
    cheer.combo("Speedway".into(), "+25% pay".into(), 50);
    assert!(cheer.combo_shown(259) && !cheer.combo_shown(260));
    cheer.gained(-5);
    cheer.gained(0);
    assert_eq!((cheer.gain, cheer.gain_seq), (0, 0));
    cheer.gained(12);
    cheer.gained(30);
    assert_eq!((cheer.gain, cheer.gain_seq), (30, 2));
}

#[test]
fn a_loaded_save_keeps_the_counts_and_drops_the_banners() {
    let mut cheer = Cheer::default();
    cheer.level_up(3, "Fighter Cabinet".into(), 100);
    cheer.combo("Speedway".into(), "+25% pay".into(), 100);
    cheer.gained(40);
    cheer.welcome = Welcome {
        show: true,
        away_minutes: 5,
        earned: 40,
        tip: "Hire a manager.".into(),
    };
    let kept = cheer.counts_only();
    assert_eq!(
        (kept.level_up_seq, kept.combo_seq, kept.gain_seq),
        (1, 1, 1)
    );
    assert!(!kept.level_up_shown(100) && !kept.combo_shown(100));
    assert_eq!(kept.welcome, Welcome::default());
    assert_eq!(kept.gain, 0);
}

#[test]
fn a_claim_names_a_lane_or_leaves_the_choice_to_the_world() {
    assert_eq!(
        HudMessage::parse("claim goal"),
        Some(HudMessage::ClaimGoal { lane: None })
    );
    for lane in 0..3 {
        assert_eq!(
            HudMessage::parse(&format!("claim goal {lane}")),
            Some(HudMessage::ClaimGoal { lane: Some(lane) })
        );
    }
    assert_eq!(HudMessage::parse("claim goal 3"), None, "the board has three lanes");
    assert_eq!(HudMessage::parse("claim goal growth"), None);
    assert_eq!(HudMessage::parse("claim goal -1"), None);
    assert_eq!(HudMessage::parse("claim"), None);
}
