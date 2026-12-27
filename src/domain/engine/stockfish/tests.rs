use super::*;
use crate::{
    domain::{
        board::{Board, Kind, Piece, Side},
        engine::{EngineSource, SKILL_LEVELS},
        problems::problems,
    },
    store::Game,
    types::{Setup, Style},
};
use std::sync::atomic::Ordering;

#[test]
fn position_includes_only_moves_through_the_current_turn() {
    let mut game = Game::new(Setup::default());
    game.play(Action::Play(Move { from: 82, to: 65 })).unwrap();
    game.play(Action::Pass).unwrap();
    game.positions[2].note = "기보에만 남길 메모".into();
    let cmd = position(&game.computer_turn()).unwrap();
    assert_eq!(
        cmd,
        format!("position fen {} moves b1c3 e9e9", fen(&Board::new(0, 0), 0))
    );
    game.cursor = 1;
    assert!(position(&game.computer_turn())
        .unwrap()
        .ends_with("moves b1c3"));
    game.cursor = 0;
    assert!(!position(&game.computer_turn()).unwrap().contains("moves"));
}

#[test]
fn accepts_only_legal_moves_and_a_valid_pass() {
    let game = Game::new(Setup::default());
    let turn = game.computer_turn();
    let legal = turn.board.legal_moves();
    for name in ["(none)", "0000", "a10a9", "a1a1", "e9e9", "e2a3"] {
        assert_eq!(action(&turn, name, &legal), None);
    }
    assert_eq!(action(&turn, "e2e2", &legal), Some(Action::Pass));
    assert_eq!(
        action(&turn, "b1c3", &legal),
        Some(Action::Play(Move { from: 82, to: 65 }))
    );
    let mut checked = turn;
    checked.board.cells[67] = Some(Piece {
        side: Side::Han,
        kind: Kind::Chariot,
    });
    assert_eq!(action(&checked, "e2e2", &checked.board.legal_moves()), None);
}

#[test]
fn pass_does_not_give_up_the_game_on_points() {
    let mut game = Game::from_board(Setup::default(), Board::new(0, 0).pass());
    game.play(Action::Pass).unwrap();
    let turn = game.computer_turn();
    assert!(action(&turn, "e2e2", &turn.board.legal_moves()).is_none());
    let mut game = Game::new(Setup::default());
    game.play(Action::Pass).unwrap();
    let turn = game.computer_turn();
    assert_eq!(
        action(&turn, "e9e9", &turn.board.legal_moves()),
        Some(Action::Pass)
    );
}

#[test]
fn style_candidates_develop_the_correct_piece_for_either_side() {
    for (style, formation, first, follow) in [
        (Style::MyeonPo, 0, "b1c3", "b3e3"),
        (Style::MyeonSang, 1, "c1d3", "b1e3"),
        (Style::Irregular, 0, "a4b4", "a1a5"),
    ] {
        for side in [Side::Cho, Side::Han] {
            let mut b = Board::new(formation, formation);
            b.turn = side;
            for (i, name) in [first, follow].iter().enumerate() {
                let mut mv = parse_move(name).unwrap();
                if side == Side::Han {
                    mv = Move {
                        from: 89 - mv.from,
                        to: 89 - mv.to,
                    };
                }
                let legal = b.legal_moves();
                assert!(legal.contains(&mv));
                let opening = Opening::new(&b, &legal, style, i * 2).unwrap();
                let next = b.after(mv);
                let bonus = opening.preference(&b, mv, &next);
                assert!(bonus > 0);
                let other = legal
                    .iter()
                    .copied()
                    .find(|&m| opening.preference(&b, m, &b.after(m)) == 0)
                    .unwrap();
                let choices = [(other, 0), (mv, bonus)];
                let mut scores = OpeningScores::default();
                for (m, _) in choices {
                    scores.update(
                        &format!("info depth 9 score cp 0 pv {}", move_name(m)),
                        &choices,
                    );
                }
                assert_eq!(scores.select(&choices), Some(mv));
                b = next.pass();
            }
        }
    }
}

#[test]
fn style_never_overrides_mate_or_a_large_loss_or_mixes_depths() {
    let normal = parse_move("e4d4").unwrap();
    let style = parse_move("b1c3").unwrap();
    let choices = [(normal, 0), (style, 80)];
    let mut scores = OpeningScores::default();
    scores.update(
        "info depth 3 multipv 1 score cp 10 nodes 20 pv e4d4",
        &choices,
    );
    scores.update(
        "info depth 3 multipv 2 score cp 2 lowerbound pv b1c3",
        &choices,
    );
    assert_eq!(scores.select(&choices), None);
    scores.update("info depth 3 multipv 2 score cp 2 pv b1c3", &choices);
    assert_eq!(scores.select(&choices), Some(style));
    scores.update("info depth 4 multipv 1 score cp 350 pv e4d4", &choices);
    assert_eq!(scores.select(&choices), Some(style));
    scores.update("info depth 4 multipv 2 score cp 1 pv b1c3", &choices);
    assert_eq!(scores.select(&choices), Some(normal));
    scores.update("info depth 5 multipv 1 score mate 2 pv e4d4", &choices);
    assert_eq!(scores.select(&choices), None);
}

#[test]
fn no_style_bias_in_check_or_facing() {
    let mut board = Board::new(0, 0);
    for sq in [31, 58] {
        board.cells[sq] = None;
    }
    assert!(board.facing());
    for style in Style::ALL {
        assert!(Opening::new(&board, &board.legal_moves(), style, 0).is_none());
    }
    board.cells[67] = Some(Piece {
        side: Side::Han,
        kind: Kind::Chariot,
    });
    assert!(board.in_check(board.turn));
    for style in Style::ALL {
        assert!(Opening::new(&board, &board.legal_moves(), style, 0).is_none());
    }
}

fn play_installed(game: &mut Game) -> Action {
    let start = Instant::now();
    let (action, source) = game
        .computer_turn()
        .choose(&AtomicBool::new(false))
        .unwrap();
    eprintln!(
        "레벨 {} · {:?} · {:?} · {:?} · {:?}",
        SKILL_LEVELS[game.setup.level],
        game.setup.style,
        source,
        action,
        start.elapsed()
    );
    assert_eq!(source, EngineSource::FairyStockfish);
    game.play(action).unwrap();
    action
}

#[test]
#[ignore = "Fairy-Stockfish로 양 진영의 다섯 레벨을 검사한다."]
fn installed_levels_and_formations() {
    for level in 0..SKILL_LEVELS.len() {
        let mut game = Game::new(Setup {
            level,
            formation: [level % 4, (level + 1) % 4],
            ..Setup::default()
        });
        if level % 2 == 1 {
            game.play(Action::Pass).unwrap();
        }
        play_installed(&mut game);
    }
}

#[test]
#[ignore = "초가 면포를 준비하고 완성하는 동안 신 단계의 한이 수순을 이어 받는지 확인한다."]
fn installed_god_replies_as_han() {
    let mut game = Game::new(Setup {
        level: 4,
        ..Setup::default()
    });
    for name in ["b1c3", "b3e3"] {
        game.play(Action::Play(parse_move(name).unwrap())).unwrap();
        assert!(game.ai_turn());
        play_installed(&mut game);
        assert_eq!(game.board().turn, Side::Cho);
    }
    let saved = crate::utils::records::encode(&game);
    assert_eq!(
        crate::utils::records::decode(&saved).unwrap().board(),
        game.board()
    );
}

#[test]
#[ignore = "Fairy-Stockfish의 포진 후보 비교와 합법수 처리를 확인한다."]
fn installed_openings() {
    for (style, formation) in [
        (Style::MyeonPo, 0),
        (Style::MyeonSang, 1),
        (Style::Irregular, 0),
    ] {
        let mut game = Game::new(Setup {
            level: 2,
            formation: [formation, 0],
            style,
            ..Setup::default()
        });
        for _ in 0..2 {
            play_installed(&mut game);
            game.play(Action::Pass).unwrap();
        }
        eprintln!("초의 면 배치 {:?}", game.board().cells[67]);
    }
}

#[test]
#[ignore = "공식 XQ 엔진의 장기 신경망이 실제로 활성화되는지 확인한다."]
fn installed_uses_janggi_nnue() {
    let path = super::super::uci::installed_engine().expect("Fairy-Stockfish 경로");
    let mut session = Session::start(&path).expect("장기 엔진 실행");
    let cancel = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_secs(5);
    configure(&mut session, 20, deadline, &cancel).expect("장기 모드 설정");
    session.send("position startpos").unwrap();
    session.send("go depth 3").unwrap();
    let mut enabled = false;
    loop {
        let line = session.read(deadline, &cancel).expect("엔진 응답");
        if line.contains("NNUE evaluation using janggi-85de3dae670a.nnue enabled") {
            eprintln!("{} · {line}", path.display());
            enabled = true;
        }
        if line.starts_with("bestmove ") {
            break;
        }
    }
    assert!(enabled, "장기용 NNUE가 활성화되지 않았습니다.");
}

#[test]
#[ignore = "실제 장기 엔진에서 중도 취소와 정리 시간을 확인한다."]
fn installed_cancellation() {
    let turn = Game::new(Setup {
        level: 4,
        ..Setup::default()
    })
    .computer_turn();
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    std::thread::scope(|scope| {
        let result = scope.spawn(|| turn.choose(&cancel));
        std::thread::sleep(Duration::from_millis(250));
        cancel.store(true, Ordering::Relaxed);
        assert!(result.join().unwrap().is_none());
    });
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
#[ignore = "편집한 외통 국면에서 장기 엔진의 선택을 검사한다."]
fn installed_finds_mate_from_custom_position() {
    let mut game = Game::from_board(
        Setup {
            level: 4,
            style: Style::Irregular,
            ..Setup::default()
        },
        problems()[0].board,
    );
    play_installed(&mut game);
    assert_eq!(game.result.unwrap().reason, crate::types::End::Mate);
}
