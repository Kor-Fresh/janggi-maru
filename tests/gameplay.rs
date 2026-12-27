use fresh_jangi::{
    domain::{
        board::{Board, Kind, Move, Piece, Side},
        problems::problems,
    },
    store::Game,
    types::{Action, End, Setup},
    utils::{
        clock, coord,
        records::{decode, encode},
    },
};
fn play(g: &mut Game, a: usize, b: usize) {
    g.play(Action::Play(Move { from: a, to: b })).unwrap();
}
fn local() -> Setup {
    Setup {
        computer: None,
        ..Default::default()
    }
}

#[test]
fn switching_players_preserves_board_and_both_computers_keep_playing() {
    let mut g = Game::new(local());
    g.tick(1800);
    play(&mut g, 54, 45);
    let board = g.board();
    for (cho, han) in [(true, false), (false, true), (false, false), (true, true)] {
        g.setup.set_players(cho, han);
        assert_eq!(g.setup.is_computer(Side::Cho), cho);
        assert_eq!(g.setup.is_computer(Side::Han), han);
        assert_eq!(g.ai_turn(), han);
        assert_eq!(g.board(), board);
        assert_eq!(g.clock(), [1800, 0]);
        let restored = decode(&encode(&g)).unwrap();
        assert_eq!(restored.setup, g.setup);
        assert_eq!(restored.ai_turn(), han);
    }
    play(&mut g, 27, 36);
    assert!(g.ai_turn());
    g.undo();
    assert_eq!(g.cursor, 1);
    assert_eq!(g.board(), board);
    assert!(g.ai_turn());
    g.finish(End::Draw);
    assert!(!g.ai_turn());
}

#[test]
fn replay_and_save_keep_notes_times_and_turn() {
    let mut g = Game::new(local());
    g.tick(5_000);
    play(&mut g, 54, 45);
    g.positions[1].note = "왼쪽 졸을 전진".to_owned();
    g.tick(3_050);
    play(&mut g, 27, 36);
    g.tick(1_500);
    g.cursor = 1;
    let saved = encode(&g);
    let mut restored = decode(&saved).unwrap();
    assert_eq!(restored.positions[1].note, "왼쪽 졸을 전진");
    assert_eq!(restored.board(), g.positions[2].board);
    assert_eq!(restored.spent, [6500, 3050]);
    assert_eq!(restored.clock(), [6500, 3050]);
    restored.cursor = 1;
    assert_eq!(restored.clock(), [5000, 0]);
    assert!(restored.play(Action::Pass).is_err());
    restored.branch();
    assert_eq!(restored.spent, [5000, 0]);
    play(&mut restored, 29, 38);
    assert_ne!(restored.board(), g.positions[2].board);
    assert_eq!(restored.last(), 2);
}

#[test]
fn reject_bad_file_and_illegal_play_without_changing_position() {
    let mut g = Game::new(local());
    let start = g.board();
    assert!(g
        .play(Action::Play(Move {
            from: usize::MAX,
            to: 0
        }))
        .is_err());
    assert_eq!(g.board(), start);
    play(&mut g, 54, 45);
    let mut json: serde_json::Value = serde_json::from_str(&encode(&g)).unwrap();
    json["steps"][0][0]["Play"]["to"] = 999.into();
    assert!(decode(&json.to_string()).is_err());
    assert!(decode("").is_err());
    assert!(decode(&encode(&g).replace("\"version\": 1", "\"version\": 2")).is_err());
}
#[test]
fn two_passes_means_points_and_facing_pass_means_draw() {
    let mut g = Game::new(local());
    g.play(Action::Pass).unwrap();
    g.play(Action::Pass).unwrap();
    assert_eq!(g.result.unwrap().winner, Some(Side::Han));
    assert_eq!(g.result.unwrap().reason, End::Points);
    assert_eq!(decode(&encode(&g)).unwrap().result, g.result);
    let mut b = Board::empty(Side::Cho);
    for (n, side) in [(13, Side::Han), (76, Side::Cho)] {
        b.cells[n] = Some(Piece {
            side,
            kind: Kind::King,
        });
    }
    let mut g = Game::from_board(local(), b);
    g.play(Action::Pass).unwrap();
    assert_eq!(g.result.unwrap().reason, End::Facing);
    assert_eq!(decode(&encode(&g)).unwrap().result, g.result);
}
#[test]
fn repeat_three_times_draw_and_undo() {
    let mut g = Game::new(local());
    for _ in 0..2 {
        for (a, b) in [(54, 55), (27, 28), (55, 54), (28, 27)] {
            play(&mut g, a, b);
        }
    }
    assert_eq!(g.result.unwrap().reason, End::Repetition);
    g.undo();
    assert!(g.active());
    assert_eq!(g.cursor, 7);
}
#[test]
fn puzzle_mate_round_trip_and_no_passing_in_check() {
    for problem in problems() {
        let mut g = Game::from_board(local(), problem.board);
        let mv = g
            .board()
            .legal_moves()
            .into_iter()
            .find(|m| {
                let next = g.board().after(*m);
                next.in_check(next.turn) && next.legal_moves().is_empty()
            })
            .unwrap();
        g.play(Action::Play(mv)).unwrap();
        assert_eq!(g.result.unwrap().reason, End::Mate);
        assert!(!g.can_pass());
        assert_eq!(decode(&encode(&g)).unwrap().result, g.result);
    }
    let mut b = Board::new(0, 0);
    b.cells[67] = Some(Piece {
        kind: Kind::Chariot,
        side: Side::Han,
    });
    let mut g = Game::from_board(local(), b);
    assert!(g.active());
    assert!(g.play(Action::Pass).is_err());
}
#[test]
fn undo_returns_to_humans_turn_and_restores_time() {
    let mut g = Game::new(Setup::default());
    let start = g.board();
    g.tick(1000);
    play(&mut g, 54, 45);
    g.tick(530);
    play(&mut g, 27, 36);
    g.undo();
    assert_eq!(g.board(), start);
    assert_eq!(g.spent, [0; 2]);
    play(&mut g, 54, 45);
    g.undo();
    assert_eq!(g.board(), start);
}
#[test]
fn timeout_is_final_and_stored() {
    let mut g = Game::new(Setup {
        minutes: 5,
        ..local()
    });
    g.tick(299_999);
    assert_eq!(clock(g.spent[0], 5), "00:01");
    g.tick(1);
    assert_eq!(g.result.unwrap().reason, End::Time);
    assert_eq!(g.result.unwrap().winner, Some(Side::Han));
    assert!(g.play(Action::Pass).is_err());
    assert_eq!(decode(&encode(&g)).unwrap().result, g.result);
    assert_eq!(coord(89), "09");
    assert_eq!(coord(0), "11");
}
