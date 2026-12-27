use crate::{
    components::{
        board::{Display, Gesture, PositionView, Surface},
        *,
    },
    router::*,
    sound::{Call, Sound},
};
use eframe::egui::*;
use fresh_jangi::{
    domain::{
        board::{Board, Kind, Move, Piece, Side},
        engine,
        problems::{problems, Problem},
        scoring::{points, Scoring, Trigger, HAN_BONUS_HALF, MATERIAL_LIMIT, MOVE_LIMIT},
    },
    store::Game,
    types::{Action, End, Setup, Style, FORMATIONS, LEVELS},
    utils::{
        clock, korean, notation,
        preferences::{game_path, GamePreferences},
        records,
    },
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};

mod dialogs;
mod panel;
mod scores;
mod sound_credits;
#[cfg(test)]
mod tests;
mod tools;

enum SearchResult {
    Reply(Action, engine::EngineSource),
    Analysis(Vec<(Move, i32)>),
}

struct Search {
    cancel: Arc<AtomicBool>,
    result: Receiver<SearchResult>,
    ready: Instant,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorTool {
    Select,
    Place(Piece),
    Erase,
}

pub struct Desktop {
    sound: Sound,
    game: Game,
    screen: Screen,
    dialog: Option<Dialog>,
    setup: Setup,
    preferences_tab: usize,
    preferences: GamePreferences,
    preferences_path: Option<PathBuf>,
    preferences_save_failed: bool,
    style: Display,
    surface: Surface,
    selected: Option<usize>,
    search: Option<Search>,
    last_engine: Option<engine::EngineSource>,
    suggestions: Vec<(Move, i32)>,
    arrow: Option<Move>,
    analysis: bool,
    autoplay: Option<Instant>,
    reviewing: bool,
    scroll_to_cursor: bool,
    last_tick: Instant,
    notice: Option<(String, Instant)>,
    edit: Board,
    tool: EditorTool,
    problems: Vec<Problem>,
    problem: usize,
    solved: Vec<bool>,
    solved_move: Option<Move>,
    clue: bool,
    note: String,
    dirty: bool,
    allow_exit: bool,
    shot: Option<PathBuf>,
    frame: u32,
}

impl Desktop {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>) -> Self {
        fonts(&cc.egui_ctx);
        let mut app = Self::initial(shot);
        if app.shot.is_none() {
            app.load_preferences(game_path());
            app.sound = Sound::open();
        }
        app
    }
    fn initial(shot: Option<PathBuf>) -> Self {
        let setup = Setup::default();
        let problems = problems();
        Self {
            sound: Sound::default(),
            game: Game::new(setup),
            screen: Screen::Game,
            dialog: None,
            setup,
            preferences_tab: 0,
            preferences: GamePreferences::default(),
            preferences_path: None,
            preferences_save_failed: false,
            style: Display::default(),
            surface: Surface::default(),
            selected: None,
            search: None,
            last_engine: None,
            suggestions: vec![],
            arrow: None,
            analysis: false,
            autoplay: None,
            reviewing: false,
            scroll_to_cursor: false,
            last_tick: Instant::now(),
            notice: None,
            edit: Board::new(0, 0),
            tool: EditorTool::Select,
            problem: 0,
            solved: vec![false; problems.len()],
            problems,
            solved_move: None,
            clue: false,
            note: String::new(),
            dirty: false,
            allow_exit: false,
            shot,
            frame: 0,
        }
    }
    fn toast(&mut self, t: impl Into<String>) {
        self.notice = Some((t.into(), Instant::now() + Duration::from_millis(2700)));
    }
    fn load_preferences(&mut self, path: Option<PathBuf>) {
        self.preferences_path = path;
        if let Some(path) = &self.preferences_path {
            self.preferences = GamePreferences::load(path);
            self.setup = self.new_setup();
            self.game = Game::new(self.setup);
        }
    }

    fn new_setup(&self) -> Setup {
        self.preferences.apply_to(self.game.setup)
    }

    fn editing_game(&self) -> bool {
        self.screen == Screen::Game && self.game.active() && !self.reviewing
    }
    fn save_preferences(&mut self) {
        self.preferences_save_failed = self
            .preferences_path
            .as_ref()
            .is_some_and(|path| self.preferences.save(path).is_err());
    }
    fn apply_ai(&mut self, side: Side, level: usize, style: Style) {
        if !self.editing_game() || self.game.setup.ai(side) == (level, style) {
            return;
        }
        // 설정이 바뀐 컴퓨터가 계산 중일 때만 이전 응수를 취소한다.
        if self.game.board().turn == side && self.game.ai_turn() {
            self.clear();
            self.analysis = false;
        }
        if self.game.board().turn != side {
            self.last_engine = None;
        }
        self.game.setup.set_ai(side, level, style);
        self.dirty |= self.game.last() > 0;
    }
    fn clear(&mut self) {
        self.surface.cancel_motion();
        self.selected = None;
        self.arrow = None;
        self.suggestions.clear();
        self.search = None;
        self.last_engine = None;
        self.autoplay = None;
        self.notice = None;
        self.scroll_to_cursor = true;
    }
    fn switch(&mut self, screen: Screen) {
        self.clear();
        self.tool = EditorTool::Select;
        self.screen = screen;
    }
    fn board(&self) -> Board {
        match self.screen {
            Screen::Game => self.game.board(),
            Screen::Practice => {
                let b = self.problems[self.problem].board;
                self.solved_move.map_or(b, |m| b.after(m))
            }
            Screen::Editor => self.edit,
        }
    }
    fn human(&self) -> bool {
        self.game.active() && !self.game.ai_turn() && !self.reviewing
    }
    fn set_players(&mut self, cho_pc: bool, han_pc: bool) {
        if !self.editing_game() {
            return;
        }
        let mut setup = self.game.setup;
        setup.set_players(cho_pc, han_pc);
        if setup == self.game.setup {
            return;
        }
        // 진행 중인 계산 결과가 새 담당자의 차례에 적용되지 않도록 취소한다.
        self.clear();
        self.analysis = false;
        self.game.setup = setup;
        self.setup = setup;
        self.dirty |= self.game.last() > 0;
    }
    fn start_game(&mut self, game: Game, review: bool) {
        self.switch(Screen::Game);
        self.style.flipped =
            game.setup.is_computer(Side::Cho) && !game.setup.is_computer(Side::Han);
        self.setup = game.setup;
        self.game = game;
        self.dirty = false;
        self.reviewing = review;
        self.analysis = false;
        self.dialog = None;
    }
    fn start_search(&mut self, ai: bool, ctx: &Context) {
        if self.search.is_some() {
            return;
        }
        let b = self.game.board();
        let scoring = self.game.scoring();
        let played = self.game.cursor;
        let turn = ai.then(|| self.game.computer_turn());
        // 시간이 얼마 남지 않았다면 응수 연출을 위해 수를 보류하지 않는다.
        let limit = u64::from(self.game.setup.minutes) * 60_000;
        let remaining = limit.saturating_sub(self.game.spent[b.turn.index()]);
        let delay = ai && (limit == 0 || remaining >= 1000);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, result) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let response = match turn {
                Some(turn) => {
                    let Some((action, source)) = turn.choose(&flag) else {
                        return;
                    };
                    SearchResult::Reply(action, source)
                }
                None => SearchResult::Analysis(engine::analyze_at(b, 2, &flag, scoring, played)),
            };
            let _ = tx.send(response);
            ctx.request_repaint();
        });
        self.search = Some(Search {
            cancel,
            result,
            ready: Instant::now() + Duration::from_millis(if delay { 450 } else { 0 }),
        });
    }
    fn play(&mut self, a: Action) {
        self.play_with_source(a, None);
    }
    fn play_with_source(&mut self, a: Action, source: Option<engine::EngineSource>) {
        self.clear();
        let before = self.game.board();
        match self.game.play(a) {
            Ok(()) => {
                self.last_engine = source;
                if let Action::Play(m) = a {
                    self.place(m, before.cells[m.to]);
                    let after = self.game.board();
                    // 외통과 역장군은 같은 수에 멍군을 겹쳐 알리지 않는다.
                    if self.game.result.is_some_and(|r| r.reason == End::Mate) {
                        self.sound.announce(Call::Mate);
                    } else if after.in_check(after.turn) {
                        self.sound.announce(Call::Check);
                    } else if before.in_check(before.turn) {
                        self.sound.announce(Call::Reply);
                    }
                }
                self.dirty = true;
                self.analysis = false;
            }
            Err(e) => self.toast(e),
        }
    }
    fn place(&mut self, m: Move, captured: Option<Piece>) {
        self.sound.hit(captured.is_some());
        self.surface.animate(m, captured);
    }
    fn goto(&mut self, n: usize) {
        self.clear();
        let previous = self.game.cursor;
        self.game.cursor = n.min(self.game.last());
        if self.game.cursor == previous + 1 {
            if let Some(m) = self.game.last_move() {
                self.surface
                    .animate(m, self.game.positions[previous].board.cells[m.to]);
            }
        }
        self.reviewing = true;
        self.analysis = false;
    }
    fn run_time(&mut self, ctx: &Context) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_millis() as u64;
        self.last_tick += Duration::from_millis(elapsed);
        if self.dialog.is_some() || self.screen != Screen::Game {
            return;
        }
        if let Some(t) = self.autoplay {
            if now >= t {
                self.goto(self.game.cursor + 1);
                if self.game.cursor < self.game.last() {
                    self.autoplay = Some(now + Duration::from_millis(1150));
                }
            }
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if !self.reviewing && self.game.active() {
            if self.game.last() > 0 || self.game.setup.minutes > 0 || self.game.ai_turn() {
                self.game.tick(elapsed);
                ctx.request_repaint_after(Duration::from_millis(140));
                if !self.game.active() {
                    self.clear();
                    self.dirty = true;
                    return;
                }
            }
            if self.game.ai_turn() {
                self.start_search(true, ctx);
            }
        }
        if let Some(search) = &self.search {
            ctx.request_repaint_after(Duration::from_millis(35));
            if now < search.ready {
                return;
            }
            let response = match search.result.try_recv() {
                Ok(v) => v,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    self.search = None;
                    self.toast("수 계산을 다시 시도해 주세요.");
                    return;
                }
            };
            self.search = None;
            match response {
                SearchResult::Reply(action, source) => {
                    if self.game.ai_turn() && !self.reviewing {
                        self.play_with_source(action, Some(source));
                    }
                }
                SearchResult::Analysis(picks) => {
                    self.arrow = picks.first().map(|p| p.0);
                    self.suggestions = picks;
                    if self.suggestions.is_empty() {
                        self.toast("이동할 수 있는 기물이 없습니다.")
                    }
                }
            }
        }
    }
    fn gesture(&mut self, g: Gesture) {
        if self.screen == Screen::Editor {
            self.editor_gesture(g);
            return;
        }
        let board = self.board();
        self.arrow = None;
        let to = match g {
            Gesture::Clear => {
                self.selected = None;
                return;
            }
            Gesture::Tap(to) => to,
            Gesture::Drag(from, to) => {
                self.selected = Some(from);
                to
            }
        };
        if let Some(from) = self.selected {
            let m = Move { from, to };
            if board.legal_moves().contains(&m) {
                self.selected = None;
                if self.screen == Screen::Game {
                    self.play(Action::Play(m))
                } else {
                    let next = board.after(m);
                    if next.in_check(next.turn) && next.legal_moves().is_empty() {
                        self.place(m, board.cells[m.to]);
                        self.sound.announce(Call::Mate);
                        self.solved_move = Some(m);
                        self.solved[self.problem] = true;
                        self.notice = None;
                    } else {
                        self.toast("외통이 아닙니다. 다른 수를 찾아보세요.")
                    }
                }
                return;
            }
            if to == from {
                self.selected = None;
                return;
            }
        }
        if board.cells[to].is_some_and(|p| p.side == board.turn) {
            self.selected = Some(to)
        } else if self.selected.is_some() {
            self.toast("그 자리에는 놓을 수 없습니다.")
        }
    }
    fn keyboard(&mut self, ctx: &Context) {
        if self.dialog.is_some() {
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::Escape) {
            self.selected = None;
            self.arrow = None;
            self.autoplay = None;
            if self.screen == Screen::Editor {
                self.editor_gesture(Gesture::Clear);
            }
        }
        if self.screen == Screen::Editor && key(Key::Delete) && !ctx.input(|i| i.pointer.any_down())
        {
            if let Some(n) = self.selected.take() {
                self.edit.cells[n] = None;
                self.notice = None;
            }
        }
        if key(Key::F1) {
            self.dialog = Some(Dialog::Help)
        }
        if ctx.input(|i| i.modifiers.command) {
            if key(Key::N) {
                self.new_dialog()
            }
            if key(Key::S) && self.screen == Screen::Game {
                self.save();
            }
            if key(Key::O) {
                self.open_dialog()
            }
            if key(Key::Z) && self.screen == Screen::Game {
                self.undo_dialog();
            }
        } else if self.screen == Screen::Game {
            if self.game.last() > 0 {
                if key(Key::ArrowLeft) {
                    self.goto(self.game.cursor.saturating_sub(1))
                }
                if key(Key::ArrowRight) {
                    self.goto(self.game.cursor + 1)
                }
                if key(Key::Home) {
                    self.goto(0)
                }
                if key(Key::End) {
                    self.goto(self.game.last())
                }
            }
            if key(Key::Space) && self.human() && self.game.can_pass() {
                self.play(Action::Pass)
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, body: Rect, h: f32) {
        let p = ui.painter().clone();
        let bounds = ui.max_rect();
        p.rect_filled(rect(0., 0., bounds.width(), h), 0, WHITE);
        line(&p, pos2(0., h), pos2(bounds.right(), h), 1., LINE);
        let x = body.left();
        let y = h * 0.5;
        icon(&p, Icon::Logo, pos2(x + 18., y), 36., JADE);
        left(&p, x + 47., y - 1., "장기마루", 21., INK, true);
        let mut a = x + if body.width() < 900. { 149. } else { 176. };
        for (screen, title, symbol, w) in [
            (Screen::Game, "대국", Icon::Board, 78.),
            (Screen::Practice, "묘수 풀이", Icon::Study, 109.),
            (Screen::Editor, "판 편집", Icon::Pen, 94.),
        ] {
            let r = rect(a, 0., w, h);
            let res = hit(ui, r, true);
            let active = screen == self.screen;
            let c = if active || res.hovered() { JADE } else { GRAY };
            let center_y = y;
            icon(&p, symbol, pos2(a + 17., center_y), 19., c);
            left(&p, a + 34., center_y, title, 15.5, c, true);
            if active {
                p.rect_filled(rect(a, h - 3., w, 3.), 2, JADE);
            }
            if res.clicked() && !active {
                if screen == Screen::Editor && self.screen == Screen::Game {
                    self.edit = self.game.board();
                }
                self.switch(screen);
            }
            a += w + if body.width() < 940. { 3. } else { 14. };
        }
        let end = body.right();
        if button(
            ui,
            rect(end - 360., y - 18., 102., 36.),
            "기보 열기",
            Some(Icon::Folder),
            Tone::Plain,
            true,
        )
        .on_hover_text("Ctrl+O")
        .clicked()
        {
            self.open_dialog()
        }
        if button(
            ui,
            rect(end - 255., y - 18., 103., 36.),
            "기보 저장",
            Some(Icon::Save),
            Tone::Plain,
            self.screen == Screen::Game,
        )
        .on_hover_text("Ctrl+S")
        .clicked()
        {
            self.save();
        }
        line(
            &p,
            pos2(end - 139., y - 10.),
            pos2(end - 139., y + 10.),
            1.,
            LINE,
        );
        let speaker = if self.sound.settings().muted {
            Icon::Muted
        } else {
            Icon::Sound
        };
        for (offset, i, t, d) in [
            (121., speaker, "사운드 설정", Dialog::Sound),
            (78., Icon::Gear, "환경 설정", Dialog::Preferences),
            (35., Icon::Help, "도움말  F1", Dialog::Help),
        ] {
            if button(
                ui,
                rect(end - offset, y - 18., 36., 36.),
                "",
                Some(i),
                Tone::Plain,
                true,
            )
            .on_hover_text(t)
            .clicked()
            {
                if d == Dialog::Preferences {
                    self.preferences_tab = 0;
                    self.setup = if self.editing_game() {
                        Setup {
                            scoring: self.game.scoring(),
                            ..self.game.setup
                        }
                    } else {
                        self.new_setup()
                    };
                }
                self.dialog = Some(d)
            }
        }
    }
    fn layout(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let compact = full.height() < 740. || full.width() < 980.;
        let (top, pad, gap) = if compact {
            (58., 16., 18.)
        } else {
            (68., 24., 26.)
        };
        let side = (full.width() * 0.325).clamp(314., 398.);
        let h = (full.height() - top - 2. * pad).min(970.);
        let w = (full.width() - 2. * pad - gap - side).min(h * 1.01);
        let h = h.min(w * 1.14);
        let body =
            Rect::from_center_size(full.center() + vec2(0., top * 0.5), vec2(w + gap + side, h));
        self.header(ui, body, top);
        let r = rect(body.left(), body.top(), w, h);
        let panel = rect(body.right() - side, body.top(), side, h);
        let board = self.board();
        let last = match self.screen {
            Screen::Game => self.game.last_move(),
            Screen::Practice => self.solved_move,
            _ => None,
        };
        let active = match self.screen {
            Screen::Game => self.human(),
            Screen::Practice => self.solved_move.is_none(),
            Screen::Editor => true,
        } && self.dialog.is_none();
        let targets = if let Some(from) = self.selected.filter(|_| self.screen != Screen::Editor) {
            board
                .legal_moves()
                .into_iter()
                .filter(|m| m.from == from)
                .map(|m| m.to)
                .collect()
        } else {
            vec![]
        };
        if let Some(g) = self.surface.show(
            ui,
            r,
            PositionView {
                board,
                style: &self.style,
                selected: self.selected,
                targets: &targets,
                last,
                arrow: self.arrow,
                active,
                editing: self.screen == Screen::Editor,
            },
        ) {
            self.gesture(g);
        }
        match self.screen {
            Screen::Game => self.game_panel(ui, panel),
            Screen::Practice => self.practice_panel(ui, panel),
            Screen::Editor => self.editor_panel(ui, panel),
        }
        if let Some((msg, until)) = &self.notice {
            if *until > Instant::now() {
                let p = ui.painter();
                let box_r = Rect::from_center_size(
                    r.center(),
                    vec2(
                        (p.layout_no_wrap(msg.clone(), font(15., true), WHITE)
                            .size()
                            .x
                            + 46.)
                            .min(r.width()),
                        46.,
                    ),
                );
                p.rect_filled(box_r, 12, Color32::from_rgba_unmultiplied(23, 44, 40, 237));
                center(p, box_r, msg, 15., WHITE, true);
                ui.ctx()
                    .request_repaint_after(until.saturating_duration_since(Instant::now()));
            } else {
                self.notice = None
            }
        }
    }
    fn show_dialog(&mut self, ctx: &Context) {
        if let Some(dialog) = self.dialog {
            self.popup(ctx, dialog);
            self.last_tick = Instant::now();
        }
        if self.dialog != Some(Dialog::Sound) {
            self.sound.stop_preview();
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.shot.is_none()
            && !self.allow_exit
            && self.dirty
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Exit);
        }
        self.keyboard(ctx);
        self.run_time(ctx);
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| self.layout(ui));
        self.show_dialog(ctx);
        if let Some(path) = &self.shot {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame >= 120 && (self.frame - 120) % 60 == 0 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let pixels: Vec<_> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Err(e) = image::save_buffer(
                    path,
                    &pixels,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                ) {
                    eprintln!("화면 저장 오류 {e}");
                    std::process::exit(1)
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if self.frame > 600 {
                std::process::exit(1)
            }
        }
    }
}
