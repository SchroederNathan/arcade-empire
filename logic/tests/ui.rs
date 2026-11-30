use arcade_empire_logic::ui::{HudMessage, Tool};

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
    ] {
        assert_eq!(HudMessage::parse(text), None, "{text:?}");
    }
}

#[test]
fn floor_erase_and_land_tools_take_a_one_finger_drag_from_the_camera() {
    let floor = Tool::Floor {
        style: "marble".into(),
    };
    assert!(floor.drags() && Tool::Erase.drags() && Tool::Land.drags());
    for tool in [Tool::Inspect, Tool::Wall, Tool::Door] {
        assert!(!tool.drags(), "{}", tool.name());
    }
    assert_eq!(floor.name(), "floor");
    assert_eq!(Tool::default().name(), "inspect");
}
