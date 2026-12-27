use fresh_jangi::{
    domain::{board::Side, scoring::Scoring},
    store::Game,
    types::{Setup, Style, LEVELS},
    utils::records::{decode, encode, read_bytes, MAX_SIZE},
};

#[test]
fn all_levels_and_styles_round_trip_with_the_selected_side() {
    for computer in [Some(Side::Cho), Some(Side::Han)] {
        for level in 0..LEVELS.len() {
            for style in Style::ALL {
                let setup = Setup {
                    computer,
                    level,
                    style,
                    scoring: Scoring::Kakao,
                    ..Default::default()
                };
                let game = Game::new(setup);
                let restored = read_bytes(encode(&game).as_bytes(), false).unwrap();
                assert_eq!(restored.setup, setup);
                assert_eq!(restored.board(), game.board());
            }
        }
    }
}

#[test]
fn separate_profiles_survive_round_trip_and_invalid_cho_level_is_rejected() {
    let mut setup = Setup::default();
    setup.set_players(true, true);
    setup.set_ai(Side::Han, 3, Style::Irregular);
    setup.set_ai(Side::Cho, 1, Style::MyeonSang);
    let json = encode(&Game::new(setup));
    assert_eq!(decode(&json).unwrap().setup, setup);
    let mut data: serde_json::Value = serde_json::from_str(&json).unwrap();
    data["setup"]["cho_ai"][0] = 5.into();
    assert!(decode(&data.to_string()).is_err());
}

#[test]
fn old_records_use_automatic_style_and_invalid_settings_are_rejected() {
    let old = Game::new(Setup {
        level: 2,
        ..Default::default()
    });
    let mut data: serde_json::Value = serde_json::from_str(&encode(&old)).unwrap();
    data["setup"].as_object_mut().unwrap().remove("style");
    data["setup"]
        .as_object_mut()
        .unwrap()
        .remove("autoplay_both");
    let restored = decode(&data.to_string()).unwrap();
    assert!(!restored.setup.autoplay_both);
    assert_eq!(restored.setup.style, Style::Auto);
    assert_eq!(restored.setup.ai(Side::Cho), (2, Style::Auto));
    assert_eq!(restored.setup.ai(Side::Han), (2, Style::Auto));
    assert_eq!(LEVELS[restored.setup.level], "고수");
    data["setup"]["level"] = 5.into();
    assert!(decode(&data.to_string()).is_err());
    data["setup"]["level"] = 1.into();
    data["setup"]["style"] = "잘못된 값".into();
    assert!(decode(&data.to_string()).is_err());
}

#[test]
fn read_korean_legacy_and_unicode_gib_without_losing_notes() {
    let gib = "[대회명 \"연습\"]\r\n[초차림 \"상마마상\"] [한차림 \"마상상마\"]\r\n1. 71졸72 {첫 수} 2. 41兵42 <7>";
    let (korean, _, error) = encoding_rs::EUC_KR.encode(gib);
    assert!(!error);
    for raw in [korean.as_ref(), gib.as_bytes()] {
        let game = read_bytes(raw, true).unwrap();
        assert_eq!(game.last(), 2);
        assert_eq!(game.scoring(), Scoring::Standard);
        assert_eq!(game.spent, [0, 7000]);
        assert_eq!(game.positions[1].note, "첫 수");
        assert_eq!(game.setup.formation, [1, 0]);
        assert_eq!(decode(&encode(&game)).unwrap().board(), game.board());
    }
    assert!(read_bytes(&[0xff, 0xff], true).is_err());
    assert!(read_bytes(&vec![b' '; MAX_SIZE + 1], true).is_err());
}
