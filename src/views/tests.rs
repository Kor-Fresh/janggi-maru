use super::*;
use crate::sound::{Event as SoundEvent, Track};

fn frame(ctx: &Context, app: &mut Desktop, events: Vec<Event>) -> FullOutput {
    render(ctx, app, events, vec2(1110., 830.))
}

fn render(ctx: &Context, app: &mut Desktop, events: Vec<Event>, size: Vec2) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        app.keyboard(ctx);
        app.run_time(ctx);
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| app.layout(ui));
        app.show_dialog(ctx);
    })
}

fn control(output: &FullOutput, label: &str) -> Rect {
    output
        .shapes
        .iter()
        .rev()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("화면에 {label} 항목이 없습니다."))
}

fn choose(ctx: &Context, app: &mut Desktop, label: &str) {
    // 창의 크기와 위치가 결정된 뒤 글자 중심을 클릭한다.
    for _ in 0..4 {
        frame(ctx, app, vec![]);
    }
    let pos = control(&frame(ctx, app, vec![]), label).center();
    click(ctx, app, pos.x, pos.y);
}

// 실제 엔진을 실행하지 않고 수신부터 착수까지의 화면 흐름을 검사한다.
fn queue_reply(app: &mut Desktop, action: Action, source: engine::EngineSource) {
    let (tx, result) = channel();
    tx.send(SearchResult::Reply(action, source)).unwrap();
    app.search = Some(Search {
        cancel: Arc::new(AtomicBool::new(false)),
        result,
        ready: Instant::now(),
    });
}

#[test]
fn change_level_and_opening_on_player_card_during_play() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    for (i, label) in LEVELS.into_iter().enumerate() {
        let current = app.game.setup.level;
        choose(&ctx, &mut app, LEVELS[current]);
        let caption = format!(
            "한 난이도  ·  Stockfish 레벨 {}",
            engine::SKILL_LEVELS[current]
        );
        control(&frame(&ctx, &mut app, vec![]), &caption);
        choose(&ctx, &mut app, label);
        assert_eq!(app.game.setup.level, i);
    }
    choose(&ctx, &mut app, "자동");
    choose(&ctx, &mut app, "면상");
    choose(&ctx, &mut app, "새 대국");
    assert_eq!(app.setup.style, Style::MyeonSang);
    assert_eq!(app.setup.formation, [0, 1]);
    choose(&ctx, &mut app, "대국 시작");
    assert_eq!(app.game.setup.level, 4);
    assert_eq!(app.game.setup.style, Style::MyeonSang);
    assert_eq!(app.game.board(), Board::new(0, 1));
    app.gesture(Gesture::Drag(54, 45));
    queue_reply(
        &mut app,
        Action::Play(Move { from: 27, to: 36 }),
        engine::EngineSource::FairyStockfish,
    );
    let output = render(&ctx, &mut app, vec![], vec2(870., 640.));
    assert!(control(&output, "Stockfish").right() < control(&output, "00:00").left());
    let current = app.game.board();
    choose(&ctx, &mut app, "면상");
    choose(&ctx, &mut app, "면포");
    assert_eq!(app.game.board(), current);
    assert_eq!(app.game.setup.level, 4);
    assert_eq!(app.game.setup.style, Style::MyeonPo);
    assert_eq!(app.game.last(), 2);
    assert_eq!(app.last_engine, None);
    assert_eq!(
        records::decode(&records::encode(&app.game)).unwrap().setup,
        app.game.setup
    );
}

#[test]
fn settings_fit_small_window_and_piece_totals_exclude_bonus() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.level = 3;
    let size = vec2(870., 640.);
    let output = render(&ctx, &mut app, vec![], size);
    assert_eq!(
        output
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == "72점"))
            .count(),
        2
    );
    assert!(control(&output, "초고수").right() < control(&output, "자동").left());
    assert!(control(&output, "자동").right() < control(&output, "00:00").left());
    assert!(control(&output, "+ 덤 1.5점").right() < control(&output, "00:00").left());
    app.dirty = true;
    app.new_dialog();
    for _ in 0..3 {
        render(&ctx, &mut app, vec![], size);
    }
    let output = render(&ctx, &mut app, vec![], size);
    assert!(control(&output, "컴퓨터끼리").top() > 0.);
    assert!(control(&output, "대국 시작").bottom() < size.y);
}
fn click(ctx: &Context, app: &mut Desktop, x: f32, y: f32) {
    let pos = pos2(x, y);
    frame(ctx, app, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            }],
        );
    }
    frame(ctx, app, vec![]);
}

#[test]
fn hint_rings_mark_both_ends_and_surround_captures() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let rings = |output: FullOutput| {
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Circle(c) if c.stroke.color == rgb(0x097e71) => Some(c),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(rings(frame(&ctx, &mut app, vec![])).is_empty());
    app.arrow = Some(Move { from: 54, to: 45 });
    let regular = rings(frame(&ctx, &mut app, vec![]));
    assert_eq!(regular.len(), 2);
    assert!(regular.iter().all(|c| c.fill == Color32::TRANSPARENT));
    let empty = regular
        .iter()
        .find(|c| c.center.distance(pos2(82., 484.)) < 2.)
        .unwrap();
    assert!(regular
        .iter()
        .any(|c| c.center.distance(pos2(82., 551.)) < 2. && c.radius > empty.radius));
    app.style.flipped = true;
    app.arrow = Some(Move { from: 54, to: 27 });
    let flipped = frame(&ctx, &mut app, vec![]);
    let targets = piece_centers(&flipped, rect(610., 320., 60., 260.));
    assert_eq!(targets.len(), 2);
    let both = rings(flipped);
    assert_eq!(both.len(), 2);
    // 기물의 글씨는 장기알 두께만큼 교차점보다 살짝 위에 있다.
    for target in targets {
        assert!(both
            .iter()
            .any(|c| c.center.distance(target) < 3. && c.radius > empty.radius));
    }
    app.clear();
    assert!(rings(frame(&ctx, &mut app, vec![])).is_empty());
}

#[test]
fn last_move_keeps_only_the_green_origin_dot() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.computer = None;
    app.play(Action::Play(Move { from: 54, to: 45 }));
    let output = frame(&ctx, &mut app, vec![]);
    let yellow = Color32::from_rgba_unmultiplied(249, 233, 59, 135);
    assert!(!output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,Shape::Rect(r) if r.fill == yellow)));
    assert!(output.shapes.iter().any(|s| matches!(&s.shape,Shape::Circle(c) if c.fill == JADE && c.center.distance(pos2(82., 551.)) < 2.)));
}

fn piece_centers(output: &FullOutput, area: Rect) -> Vec<Pos2> {
    output
        .shapes
        .iter()
        .filter_map(|s| {
            let Shape::Mesh(mesh) = &s.shape else {
                return None;
            };
            let p = mesh.calc_bounds().center();
            area.contains(p).then_some(p)
        })
        .collect()
}

fn assert_pawn_slides_right(ctx: &Context, app: &mut Desktop, row_y: f32) {
    // 가상 시간을 프레임마다 1/60초씩 진행하며 장기판 왼쪽 두 칸의 글씨 위치를 추적한다.
    let path: Vec<_> = (0..24)
        .map(|i| {
            let output = frame(ctx, app, vec![]);
            let centers = piece_centers(&output, rect(50., row_y - 24., 130., 48.));
            assert_eq!(
                centers.len(),
                1,
                "세로 좌표 {row_y}, {i}번째 화면의 기물 위치 {centers:?}"
            );
            centers[0].x
        })
        .collect();
    assert!((path[0] - 82.).abs() < 8., "출발 위치 {path:?}");
    assert!(
        path.iter().any(|x| (103.0..131.0).contains(x)),
        "중간 위치 {path:?}"
    );
    assert!(
        path.windows(2)
            .all(|p| (-0.1..25.).contains(&(p[1] - p[0]))),
        "프레임 사이의 이동 거리 {path:?}"
    );
    assert!(
        (path.last().unwrap() - 152.).abs() < 1.,
        "도착 위치 {path:?}"
    );
}

fn drag(ctx: &Context, app: &mut Desktop, from: Pos2, drop: Pos2) -> FullOutput {
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    frame(ctx, app, vec![Event::PointerMoved(from)]);
    frame(ctx, app, vec![press(from, true)]);
    frame(ctx, app, vec![Event::PointerMoved(drop)]);
    frame(ctx, app, vec![press(drop, false)])
}

fn press_key(ctx: &Context, app: &mut Desktop, key: Key) {
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
        );
    }
}

#[test]
fn release_on_flipped_board_settles_from_the_pointer() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.computer = None;
    app.style.flipped = true;
    let from = pos2(82., 349.);
    let drop = pos2(133., 349.);
    let release = drag(&ctx, &mut app, from, drop);
    assert_eq!(app.game.last_move(), Some(Move { from: 62, to: 61 }));
    let position = |output: &FullOutput| {
        let centers = piece_centers(output, rect(50., 316., 130., 60.));
        assert_eq!(centers.len(), 1);
        centers[0].x
    };
    assert!((position(&release) - drop.x).abs() < 1.);
    let path: Vec<_> = (0..12)
        .map(|_| position(&frame(&ctx, &mut app, vec![])))
        .collect();
    assert!((path[0] - drop.x).abs() < 1.);
    assert!(path.iter().any(|x| (137.0..149.0).contains(x)));
    assert!((path.last().unwrap() - 152.).abs() < 1.);
}

#[test]
fn captured_piece_stays_until_approach_and_review_can_interrupt() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.computer = None;
    for (from, to) in [(54, 45), (27, 36), (45, 36)] {
        app.play(Action::Play(Move { from, to }));
    }
    assert_eq!(app.game.last(), 3);
    let area = rect(55., 389., 54., 122.);
    let start = piece_centers(&frame(&ctx, &mut app, vec![]), area);
    assert_eq!(start.len(), 2);
    assert!((start[0].y - start[1].y).abs() > 60.);
    for _ in 0..16 {
        frame(&ctx, &mut app, vec![]);
    }
    let end = piece_centers(&frame(&ctx, &mut app, vec![]), area);
    assert_eq!(end.len(), 1);
    assert!((end[0].y - 415.).abs() < 5.);
    app.goto(2);
    app.goto(3);
    assert_eq!(piece_centers(&frame(&ctx, &mut app, vec![]), area).len(), 2);
    app.goto(0);
    assert!(piece_centers(&frame(&ctx, &mut app, vec![]), area).is_empty());
}

#[test]
fn player_and_computer_moves_animate_across_the_board() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let audio = app.sound.monitor();
    app.game.setup.computer = None;
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 82., 550.);
    click(&ctx, &mut app, 152., 550.);
    assert_eq!(app.game.last_move(), Some(Move { from: 54, to: 55 }));
    assert_pawn_slides_right(&ctx, &mut app, 550.);

    // 응수만 고정해 계산 시간이나 무작위 후보 선택에 영향받지 않고 실제 응수 처리 경로를 거친다.
    app.game.setup.computer = Some(Side::Han);
    let reply = Move { from: 27, to: 28 };
    queue_reply(&mut app, Action::Play(reply), engine::EngineSource::BuiltIn);
    assert_pawn_slides_right(&ctx, &mut app, 349.);
    control(&frame(&ctx, &mut app, vec![]), "자체 AI");
    assert_eq!(app.game.last_move(), Some(reply));
    assert_eq!(app.game.last(), 2);
    assert!(matches!(
        audio.try_iter().collect::<Vec<_>>().as_slice(),
        [
            SoundEvent::Hit { capture: false },
            SoundEvent::Hit { capture: false }
        ]
    ));
}

#[test]
fn only_committed_moves_trigger_hits_and_restarts_keep_one_sound_session() {
    let mut app = Desktop::initial(None);
    let audio = app.sound.monitor();
    app.game.setup.computer = None;
    app.gesture(Gesture::Drag(54, 81));
    app.play(Action::Play(Move { from: 54, to: 81 }));
    assert_eq!(app.game.last(), 0);
    for (from, to) in [(54, 45), (27, 36), (45, 36)] {
        app.play(Action::Play(Move { from, to }));
    }
    app.play(Action::Pass);
    assert_eq!(app.game.last(), 4);
    app.goto(1);
    app.goto(2);
    app.goto(3);
    assert!(matches!(
        audio.try_iter().collect::<Vec<_>>().as_slice(),
        [
            SoundEvent::Hit { capture: false },
            SoundEvent::Hit { capture: false },
            SoundEvent::Hit { capture: true },
        ]
    ));
    let mut settings = app.sound.settings();
    settings.track = Track::Wind;
    settings.background = true;
    app.sound.apply(settings);
    for _ in 0..3 {
        app.start_game(Game::new(Setup::default()), false);
        app.game.finish(End::Resigned);
    }
    assert!(matches!(audio.try_iter().collect::<Vec<_>>().as_slice(),
        [SoundEvent::Configure(s)] if *s == settings));
}

#[test]
fn check_escape_and_countercheck_each_trigger_one_call() {
    let mut board = Board::empty(Side::Cho);
    board.cells[75] = Some(Piece {
        side: Side::Cho,
        kind: Kind::King,
    });
    board.cells[5] = Some(Piece {
        side: Side::Han,
        kind: Kind::King,
    });
    board.cells[18] = Some(Piece {
        side: Side::Cho,
        kind: Kind::Chariot,
    });
    let mut app = Desktop::initial(None);
    let events = app.sound.monitor();
    app.start_game(Game::from_board(Setup::default(), board), false);
    app.play(Action::Play(Move { from: 18, to: 0 }));
    assert!(app.game.board().in_check(Side::Han));
    app.play(Action::Pass);
    app.play(Action::Play(Move { from: 5, to: 14 }));
    assert_eq!(app.game.last(), 2);
    app.goto(0);
    app.goto(1);
    app.goto(2);
    assert!(matches!(
        events.try_iter().collect::<Vec<_>>().as_slice(),
        [
            SoundEvent::Hit { capture: false },
            SoundEvent::Announce(Call::Check),
            SoundEvent::Hit { capture: false },
            SoundEvent::Announce(Call::Reply),
        ]
    ));

    // 한의 차가 장군을 건 초의 차를 잡으면서 곧바로 초궁을 공격한다.
    board.turn = Side::Han;
    board.cells[3] = board.cells[18].take();
    board.cells[0] = Some(Piece {
        side: Side::Han,
        kind: Kind::Chariot,
    });
    assert_eq!(board.validate(), Ok(()));
    assert!(board.in_check(Side::Han));
    app.start_game(Game::from_board(Setup::default(), board), false);
    app.play(Action::Play(Move { from: 0, to: 3 }));
    assert!(matches!(
        events.try_iter().collect::<Vec<_>>().as_slice(),
        [
            SoundEvent::Hit { capture: true },
            SoundEvent::Announce(Call::Check)
        ]
    ));
}

#[test]
fn checkmate_is_announced_once_in_game_and_practice() {
    let mut app = Desktop::initial(None);
    let events = app.sound.monitor();
    let board = app.problems[0].board;
    let mate = board
        .legal_moves()
        .into_iter()
        .find(|&m| {
            let b = board.after(m);
            b.in_check(b.turn) && b.legal_moves().is_empty()
        })
        .unwrap();
    app.start_game(Game::from_board(Setup::default(), board), false);
    app.play(Action::Play(mate));
    assert_eq!(app.game.result.unwrap().reason, End::Mate);
    app.switch(Screen::Practice);
    app.gesture(Gesture::Drag(mate.from, mate.to));
    assert!(matches!(
        events.try_iter().collect::<Vec<_>>().as_slice(),
        [
            SoundEvent::Hit { .. },
            SoundEvent::Announce(Call::Mate),
            SoundEvent::Hit { .. },
            SoundEvent::Announce(Call::Mate),
        ]
    ));
}

#[test]
fn sound_dialog_fits_small_window_and_preview_is_temporary() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let audio = app.sound.monitor();
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 983., 34.);
    assert!(app.dialog == Some(Dialog::Sound));
    let size = vec2(870., 640.);
    for _ in 0..4 {
        render(&ctx, &mut app, vec![], size);
    }
    let output = render(&ctx, &mut app, vec![], size);
    for text in [
        "사운드 설정",
        "음원 출처",
        "장군·멍군·외통 음성",
        "70%",
        "25%",
        "닫기",
    ]
    .into_iter()
    .chain(Track::ALL.map(Track::label))
    {
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(control(&output, text)));
    }
    choose(&ctx, &mut app, Track::Rain.label());
    choose(&ctx, &mut app, "닫기");
    assert!(
        matches!(audio.try_iter().last(), Some(SoundEvent::Configure(s)) if s.background && s.track == Track::Rain)
    );
    click(&ctx, &mut app, 983., 34.);
    choose(&ctx, &mut app, "배경음");
    assert!(!app.sound.settings().background);
    choose(&ctx, &mut app, Track::Rain.label());
    assert!(app.sound.settings().background);
    choose(&ctx, &mut app, Track::Gugak.label());
    assert!(
        matches!(audio.try_iter().last(), Some(SoundEvent::Configure(s)) if s.background && s.track == Track::Gugak)
    );
    choose(&ctx, &mut app, "배경음");
    choose(&ctx, &mut app, "미리 듣기");
    assert!(app.sound.previewing());
    assert!(!app.sound.settings().background);
    assert!(matches!(audio.try_iter().last(), Some(SoundEvent::Configure(s)) if s.background));
    choose(&ctx, &mut app, "닫기");
    assert!(!app.sound.previewing());
    assert!(matches!(audio.try_iter().last(), Some(SoundEvent::Configure(s)) if !s.background));
    click(&ctx, &mut app, 983., 34.);
    assert!(app.sound.settings().announcements);
    choose(&ctx, &mut app, "장군·멍군·외통 음성");
    assert!(!app.sound.settings().announcements && app.sound.settings().effects);
    choose(&ctx, &mut app, "장기알 효과음");
    choose(&ctx, &mut app, "배경음");
    assert!(!app.sound.settings().effects && app.sound.settings().background);
    choose(&ctx, &mut app, "전체 음소거");
    assert!(app.sound.settings().muted && app.sound.settings().background);
    choose(&ctx, &mut app, Track::None.label());
    assert!(!app.sound.settings().background);
    choose(&ctx, &mut app, "음원 출처");
    assert!(app.dialog == Some(Dialog::SoundCredits));
    choose(&ctx, &mut app, "사운드 설정으로 돌아가기");
    assert!(app.dialog == Some(Dialog::Sound));
}

#[test]
fn interact_with_board_review_and_practice() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.computer = None;
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 82., 550.);
    assert_eq!(app.selected, Some(54));
    click(&ctx, &mut app, 82., 483.);
    assert_eq!(app.game.last(), 1);
    click(&ctx, &mut app, 82., 349.);
    click(&ctx, &mut app, 82., 415.);
    assert_eq!(app.game.last(), 2);
    click(&ctx, &mut app, 754., 689.);
    assert!(app.reviewing);
    assert_eq!(app.game.cursor, 0);
    click(&ctx, &mut app, 799., 772.);
    assert_eq!(app.game.cursor, 2);
    assert!(!app.reviewing);
    click(&ctx, &mut app, 350., 34.);
    assert!(app.screen == Screen::Practice);
    let b = app.board();
    let mate = b
        .legal_moves()
        .into_iter()
        .find(|m| {
            let n = b.after(*m);
            n.in_check(n.turn) && n.legal_moves().is_empty()
        })
        .unwrap();
    app.gesture(Gesture::Drag(mate.from, mate.to));
    assert!(app.solved[0]);
    click(&ctx, &mut app, 465., 34.);
    assert!(app.screen == Screen::Editor);
    // 편집 도구에서 초의 포를 고른 뒤 판 중앙에 놓는다.
    click(&ctx, &mut app, 998., 289.);
    click(&ctx, &mut app, 361., 415.);
    assert_eq!(
        app.edit.cells[40],
        Some(Piece {
            side: Side::Cho,
            kind: Kind::Cannon,
        })
    );
    click(&ctx, &mut app, 235., 34.);
    assert!(app.screen == Screen::Game);
    assert_eq!(app.game.last(), 2);
    click(&ctx, &mut app, 1030., 112.);
    assert!(app.dialog == Some(Dialog::New));
}

#[test]
fn editor_drag_moves_both_sides_and_swaps_without_losing_pieces() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let audio = app.sound.monitor();
    let original = app.game.board();
    choose(&ctx, &mut app, "판 편집");
    let han = pos2(82., 349.);
    let center = pos2(361., 415.);
    drag(&ctx, &mut app, han, pos2(715., 400.));
    assert_eq!(app.edit, original);
    drag(&ctx, &mut app, han, han + vec2(14., 0.));
    assert_eq!(app.edit, original);
    drag(&ctx, &mut app, han, center);
    let mut expected = original;
    expected.cells.swap(27, 40);
    assert_eq!(app.edit, expected);
    drag(&ctx, &mut app, pos2(82., 550.), center);
    expected.cells.swap(54, 40);
    assert_eq!(app.edit, expected);

    choose(&ctx, &mut app, "판 뒤집기");
    drag(&ctx, &mut app, pos2(641., 349.), pos2(571., 349.));
    expected.cells.swap(54, 55);
    assert_eq!(app.edit, expected);
    assert_eq!(app.selected, Some(55));
    press_key(&ctx, &mut app, Key::Delete);
    expected.cells[55] = None;
    assert_eq!(app.edit, expected);
    assert_eq!(app.game.board(), original);
    assert!(audio.try_recv().is_err());
}

#[test]
fn editor_delete_only_affects_a_selected_piece_outside_dialogs() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let original = app.game.board();
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 82., 550.);
    assert_eq!(app.selected, Some(54));
    press_key(&ctx, &mut app, Key::Delete);
    assert_eq!(app.game.board(), original);
    assert_eq!(app.edit, original);

    choose(&ctx, &mut app, "판 편집");
    click(&ctx, &mut app, 82., 349.);
    assert_eq!(app.selected, Some(27));
    press_key(&ctx, &mut app, Key::F1);
    assert!(app.dialog == Some(Dialog::Help));
    press_key(&ctx, &mut app, Key::Delete);
    assert_eq!(app.edit, original);
    press_key(&ctx, &mut app, Key::Escape);
    assert!(app.dialog.is_none());
    press_key(&ctx, &mut app, Key::Delete);
    let mut expected = original;
    expected.cells[27] = None;
    assert_eq!(app.edit, expected);
    assert_eq!(app.selected, None);

    choose(&ctx, &mut app, "지우개");
    click(&ctx, &mut app, 82., 550.);
    expected.cells[54] = None;
    press_key(&ctx, &mut app, Key::Escape);
    click(&ctx, &mut app, 223., 550.);
    assert_eq!(app.selected, Some(56));
    press_key(&ctx, &mut app, Key::Escape);
    press_key(&ctx, &mut app, Key::Delete);
    assert_eq!(app.edit, expected);
    assert_eq!(app.game.board(), original);
}

#[test]
fn computer_replies_and_stops_in_review() {
    let ctx = Context::default();
    let mut app = Desktop::initial(None);
    app.game.setup.level = 0;
    app.gesture(Gesture::Drag(54, 45));
    queue_reply(
        &mut app,
        Action::Play(Move { from: 27, to: 36 }),
        engine::EngineSource::FairyStockfish,
    );
    let cancelled = app.search.as_ref().unwrap().cancel.clone();
    app.goto(0);
    assert!(cancelled.load(Ordering::Relaxed));
    assert!(app.search.is_none());
    assert_eq!(app.game.cursor, 0);
    app.goto(1);
    app.resume();
    queue_reply(&mut app, Action::Pass, engine::EngineSource::BuiltIn);
    app.run_time(&ctx);
    assert_eq!(app.game.cursor, 2);
    assert_eq!(app.game.here().action, Some(Action::Pass));
    assert_eq!(app.last_engine, Some(engine::EngineSource::BuiltIn));
    assert!(app.human());
    assert!(records::decode(&records::encode(&app.game)).is_ok());
    app.goto(0);
    assert_eq!(app.last_engine, None);
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "동봉된 Fairy-Stockfish 또는 기존 설치본을 실행합니다."]
fn installed_stockfish_plays_first_move_at_god_level() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let setup = Setup {
        computer: Some(Side::Cho),
        level: 4,
        ..Setup::default()
    };
    app.start_game(Game::new(setup), false);
    let start = Instant::now();
    while app.game.last() == 0 && start.elapsed() < Duration::from_secs(12) {
        app.run_time(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.game.last(), 1);
    assert!(app.human());
    assert_eq!(app.last_engine, Some(engine::EngineSource::FairyStockfish));
    control(&frame(&ctx, &mut app, vec![]), "Stockfish");
    assert!(records::decode(&records::encode(&app.game)).is_ok());
}

#[test]
#[cfg(target_os = "windows")]
#[ignore = "양쪽 컴퓨터가 동봉 엔진으로 수를 주고받는지 검사합니다."]
fn stockfish_plays_both_sides_until_human_takes_over() {
    let ctx = Context::default();
    let mut app = Desktop::initial(None);
    app.game.setup.set_ai(Side::Cho, 0, Style::MyeonPo);
    app.game.setup.set_ai(Side::Han, 1, Style::Irregular);
    app.set_players(true, true);
    let start = Instant::now();
    for ply in 1..=4 {
        while app.game.last() < ply && start.elapsed() < Duration::from_secs(12) {
            app.run_time(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(app.game.last(), ply);
        assert_eq!(app.last_engine, Some(engine::EngineSource::FairyStockfish));
    }
    app.run_time(&ctx);
    let cancelled = app.search.as_ref().unwrap().cancel.clone();
    app.set_players(false, true);
    assert!(cancelled.load(Ordering::Relaxed));
    assert!(app.human());
    assert_eq!(app.game.last(), 4);
}

#[test]
fn scoring_is_read_only_in_game_and_at_manual_finish() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.game.setup.computer = None;
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 908., 343.);
    assert!(app.dialog == Some(Dialog::Scores));
    assert_no_settings(&ctx, &mut app);
    choose(&ctx, &mut app, "닫기");
    assert!(app.dialog.is_none());
    assert_eq!(app.game.scoring(), Scoring::Kakao);
    click(&ctx, &mut app, 1045., 770.);
    assert!(app.dialog == Some(Dialog::Finish));
    assert_no_settings(&ctx, &mut app);
    choose(&ctx, &mut app, "점수로 판정");
    assert_eq!(app.game.scoring(), Scoring::Kakao);
    assert_eq!(app.game.result.unwrap().reason, End::Points);
}

fn open_preferences(ctx: &Context, app: &mut Desktop) {
    frame(ctx, app, vec![]);
    click(ctx, app, 1026., 34.);
    assert!(app.dialog == Some(Dialog::Preferences));
}

#[test]
fn preferences_show_only_scoring_and_board_options() {
    let ctx = Context::default();
    fonts(&ctx);
    let path = std::env::temp_dir().join(format!("fresh-jangi-game-{}.json", fastrand::u64(..)));
    let mut app = Desktop::initial(None);
    app.load_preferences(Some(path.clone()));
    app.set_players(false, false);
    assert_eq!(app.game.scoring(), Scoring::Kakao);
    open_preferences(&ctx, &mut app);
    let size = vec2(870., 640.);
    for _ in 0..4 {
        render(&ctx, &mut app, vec![], size);
    }
    let output = render(&ctx, &mut app, vec![], size);
    for text in [
        "환경 설정",
        "점수 모드",
        "기본",
        "카카오장기",
        "장기판 설정",
        "닫기",
    ] {
        assert!(
            Rect::from_min_size(Pos2::ZERO, size).contains_rect(control(&output, text)),
            "{text}"
        );
    }
    assert!(!output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, Shape::Text(t) if LEVELS.contains(&t.galley.text()) || Style::ALL.iter().any(|s| s.name() == t.galley.text()))));
    choose(&ctx, &mut app, "장기판 설정");
    control(&frame(&ctx, &mut app, vec![]), "장기판 뒤집기");
    choose(&ctx, &mut app, "대국 설정");
    choose(&ctx, &mut app, "기본");
    choose(&ctx, &mut app, "닫기");
    assert_eq!(app.game.scoring(), Scoring::Standard);
    assert!(!app.dirty);
    let mut restored = Desktop::initial(None);
    restored.load_preferences(Some(path.clone()));
    assert_eq!(restored.game.scoring(), Scoring::Standard);
    restored.new_dialog();
    assert_eq!(restored.setup, restored.game.setup);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn preferences_cancel_old_search_and_preserve_history() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.play(Action::Play(Move { from: 54, to: 45 }));
    app.play(Action::Play(Move { from: 27, to: 36 }));
    app.play(Action::Play(Move { from: 56, to: 47 }));
    let board = app.game.board();
    queue_reply(&mut app, Action::Pass, engine::EngineSource::BuiltIn);
    app.search.as_mut().unwrap().ready = Instant::now() + Duration::from_secs(60);
    let cancelled = app.search.as_ref().unwrap().cancel.clone();
    choose(&ctx, &mut app, "중급");
    choose(&ctx, &mut app, "고수");
    assert!(cancelled.load(Ordering::Relaxed));
    open_preferences(&ctx, &mut app);
    choose(&ctx, &mut app, "기본");
    choose(&ctx, &mut app, "닫기");
    assert_eq!(app.game.board(), board);
    assert_eq!(app.game.setup.level, 2);
    assert_eq!(app.game.positions[1].scoring, Scoring::Kakao);
    assert_eq!(app.game.scoring(), Scoring::Standard);
    let before = records::encode(&app.game);
    app.goto(1);
    open_preferences(&ctx, &mut app);
    choose(&ctx, &mut app, "카카오장기");
    choose(&ctx, &mut app, "닫기");
    assert_eq!(records::encode(&app.game), before);
    app.new_dialog();
    assert_eq!(app.setup.level, 2);
    assert_eq!(app.setup.scoring, Scoring::Kakao);
}

fn assert_no_settings(ctx: &Context, app: &mut Desktop) {
    for _ in 0..3 {
        frame(ctx, app, vec![]);
    }
    let output = frame(ctx, app, vec![]);
    assert!(!output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, Shape::Text(t)
        if LEVELS.contains(&t.galley.text()) || t.galley.text() == "기본")));
}

#[test]
fn choose_and_restore_distinct_computer_profiles() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    let path = std::env::temp_dir().join(format!("maru-ai-{}.json", fastrand::u64(..)));
    app.load_preferences(Some(path.clone()));
    app.game.setup.set_players(true, true);
    queue_reply(&mut app, Action::Pass, engine::EngineSource::BuiltIn);
    app.search.as_mut().unwrap().ready = Instant::now() + Duration::from_secs(60);
    let cancelled = app.search.as_ref().unwrap().cancel.clone();
    app.style.flipped = true;
    // 판을 뒤집으면 아래쪽이 한이다. 한의 설정 변경은 초의 계산에 영향을 주지 않는다.
    choose(&ctx, &mut app, "중급");
    choose(&ctx, &mut app, "초고수");
    choose(&ctx, &mut app, "자동");
    choose(&ctx, &mut app, "변칙");
    assert!(!cancelled.load(Ordering::Relaxed));
    choose(&ctx, &mut app, "중급");
    choose(&ctx, &mut app, "초급");
    assert!(cancelled.load(Ordering::Relaxed));
    queue_reply(&mut app, Action::Pass, engine::EngineSource::BuiltIn);
    app.search.as_mut().unwrap().ready = Instant::now() + Duration::from_secs(60);
    let cancelled = app.search.as_ref().unwrap().cancel.clone();
    choose(&ctx, &mut app, "자동");
    choose(&ctx, &mut app, "면포");
    assert!(cancelled.load(Ordering::Relaxed));
    let mut restored = Desktop::initial(None);
    restored.load_preferences(Some(path.clone()));
    for setup in [app.game.setup, restored.game.setup] {
        assert_eq!(setup.ai(Side::Cho), (0, Style::MyeonPo));
        assert_eq!(setup.ai(Side::Han), (3, Style::Irregular));
    }
    let out = render(&ctx, &mut app, vec![], vec2(870., 640.));
    assert_eq!(
        control(&out, "초급").center().y,
        control(&out, "면포").center().y
    );
    assert_eq!(
        control(&out, "초고수").center().y,
        control(&out, "변칙").center().y
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn player_icons_switch_both_sides_without_restarting() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Desktop::initial(None);
    app.play(Action::Play(Move { from: 54, to: 45 }));
    app.play(Action::Play(Move { from: 27, to: 36 }));
    let board = app.game.board();
    frame(&ctx, &mut app, vec![]);
    for (y, cho, han) in [
        (195., false, false),
        (280., true, false),
        (195., true, true),
        (280., false, true),
    ] {
        click(&ctx, &mut app, 1054., y);
        assert_eq!(app.game.setup.is_computer(Side::Cho), cho);
        assert_eq!(app.game.setup.is_computer(Side::Han), han);
        assert_eq!(app.game.ai_turn(), cho);
        assert_eq!(app.game.board(), board);
        assert_eq!(app.game.last(), 2);
    }
    app.style.flipped = true;
    click(&ctx, &mut app, 1054., 280.);
    assert!(app.game.setup.computer.is_none());
    app.goto(1);
    click(&ctx, &mut app, 1054., 195.);
    assert!(app.game.setup.computer.is_none());
}
