use fresh_jangi::{
    domain::{
        board::{Board, Kind, Move, Piece, Side},
        problems::problems,
        scoring::{Scoring, Trigger},
    },
    store::Game,
    types::{Action, End, Setup},
    utils::{
        coord, gib,
        records::{decode, encode},
    },
};

fn setup(scoring: Scoring) -> Setup {
    Setup {
        computer: None,
        scoring,
        ..Setup::default()
    }
}

fn endgame() -> Board {
    use Kind::*;
    use Side::*;
    let mut b = Board::empty(Cho);
    for (sq, side, kind) in [
        (76, Cho, King),
        (58, Cho, Pawn),
        (72, Cho, Chariot),
        (13, Han, King),
        (3, Han, Guard),
        (25, Han, Cannon),
        (27, Han, Pawn),
    ] {
        b.cells[sq] = Some(Piece { side, kind });
    }
    b.validate().unwrap();
    b
}

fn play(g: &mut Game, from: usize, to: usize) {
    g.play(Action::Play(Move { from, to })).unwrap()
}

#[test]
fn capture_defers_ten_point_adjudication_and_standard_keeps_playing() {
    for mode in [Scoring::Kakao, Scoring::Standard] {
        let mut game = Game::from_board(setup(mode), endgame());
        play(&mut game, 72, 27);
        assert!(game.active());
        assert_eq!(game.board().score(Side::Han), 10);
        play(&mut game, 13, 14);
        if mode == Scoring::Kakao {
            assert_eq!(game.score_trigger(), Some(Trigger::Material));
            let result = game.result.unwrap();
            assert_eq!(result.reason, End::Points);
            assert_eq!(result.winner, Some(Side::Cho));
            assert_eq!(game.score().margin_half(), 7);
            assert!(!game.set_scoring(Scoring::Standard));
        } else {
            assert!(game.active());
            assert_eq!(game.score_trigger(), None);
        }
        let loaded = decode(&encode(&game)).unwrap();
        assert_eq!(loaded.result, game.result);
        assert_eq!(loaded.scoring(), mode);
    }
}

#[test]
fn replay_restores_the_mode_in_effect_at_each_position() {
    let mut game = Game::from_board(setup(Scoring::Standard), endgame());
    play(&mut game, 72, 27);
    play(&mut game, 13, 14);
    assert!(game.set_scoring(Scoring::Kakao));
    play(&mut game, 58, 49);
    assert_eq!(game.score_trigger(), Some(Trigger::Material));
    let mut restored = decode(&encode(&game)).unwrap();
    assert_eq!(restored.result, game.result);
    restored.cursor = 1;
    assert_eq!(restored.scoring(), Scoring::Standard);
    assert!(!restored.set_scoring(Scoring::Kakao));
    restored.cursor = 2;
    assert_eq!(restored.scoring(), Scoring::Kakao);
    restored.branch();
    assert!(restored.active());
    restored.set_scoring(Scoring::Standard);
    play(&mut restored, 58, 49);
    assert!(restored.active());
    assert!(!encode(&restored).contains("scoring_changes"));
}

#[test]
fn quiet_move_two_hundred_ends_only_kakao_and_survives_replay() {
    let mut standard = Game::new(setup(Scoring::Standard));
    let mut kakao = Game::new(Setup {
        computer: None,
        ..Setup::default()
    });
    assert_eq!(kakao.scoring(), Scoring::Kakao);
    let mut record = String::new();
    for ply in 1..=200 {
        assert!(standard.active() && kakao.active());
        // 포획·장군·반복이 없는 합법적인 수순을 두 방식으로 검증한다.
        let b = standard.board();
        let m = b
            .legal_moves()
            .into_iter()
            .find(|m| {
                let n = b.after(*m);
                !n.facing()
                    && b.cells[m.to].is_none()
                    && !n.in_check(n.turn)
                    && !standard.positions.iter().any(|old| old.board == n)
            })
            .unwrap();
        standard.play(Action::Play(m)).unwrap();
        kakao.play(Action::Play(m)).unwrap();
        record.push_str(&format!("{ply}. {}{} ", coord(m.from), coord(m.to)));
    }
    assert!(standard.active());
    assert_eq!(kakao.result.unwrap().winner, Some(Side::Han));
    assert_eq!(kakao.score_trigger(), Some(Trigger::MoveLimit));
    // 같은 수순을 외부 기보로 불러오면 201수도 복원할 수 있어야 한다.
    record.push_str("201. 한수쉼");
    let imported = gib::decode(&record).unwrap();
    assert_eq!(imported.last(), 201);
    assert_eq!(imported.board(), standard.board().pass());
    let mut restored = decode(&encode(&kakao)).unwrap();
    assert_eq!(restored.result, kakao.result);
    restored.undo();
    assert_eq!(restored.cursor, 199);
    assert!(restored.active());
}

#[test]
fn old_records_default_to_standard_and_invalid_changes_are_rejected() {
    let mut game = Game::new(Setup::default());
    play(&mut game, 54, 45);
    let mut file: serde_json::Value = serde_json::from_str(&encode(&game)).unwrap();
    file["setup"].as_object_mut().unwrap().remove("scoring");
    assert_eq!(
        decode(&file.to_string()).unwrap().scoring(),
        Scoring::Standard
    );
    file["scoring_changes"] = serde_json::json!([[2, "Kakao"]]);
    assert!(decode(&file.to_string()).is_err());
}

#[test]
fn checkmate_beats_scoring_and_manual_adjudication_keeps_the_setting() {
    let b = problems()[0].board;
    let mut game = Game::from_board(setup(Scoring::Kakao), b);
    let mate = b
        .legal_moves()
        .into_iter()
        .find(|m| {
            let n = b.after(*m);
            n.in_check(n.turn) && n.legal_moves().is_empty()
        })
        .unwrap();
    game.play(Action::Play(mate)).unwrap();
    assert_eq!(game.result.unwrap().reason, End::Mate);
    let mut manual = Game::new(setup(Scoring::Standard));
    assert!(manual.set_scoring(Scoring::Kakao));
    manual.finish(End::Points);
    let restored = decode(&encode(&manual)).unwrap();
    assert_eq!(restored.scoring(), Scoring::Kakao);
    assert_eq!(restored.result.unwrap().winner, Some(Side::Han));
}
