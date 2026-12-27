use super::*;

mod sound;

impl Desktop {
    pub(super) fn save(&mut self) -> bool {
        let file = rfd::FileDialog::new()
            .set_title("기보 저장")
            .add_filter("장기마루 기보", &["jangi"])
            .set_file_name(format!("장기-{}수.jangi", self.game.last()))
            .save_file();
        self.last_tick = Instant::now();
        if let Some(mut path) = file {
            if path.extension().is_none() {
                path.set_extension("jangi");
            }
            match std::fs::write(path, records::encode(&self.game)) {
                Ok(()) => {
                    self.dirty = false;
                    self.toast("기보를 저장했습니다.");
                    return true;
                }
                Err(_) => self.toast("저장할 수 없습니다. 다른 위치를 선택해 주세요."),
            }
        }
        false
    }
    pub(super) fn open_dialog(&mut self) {
        if self.dirty {
            self.dialog = Some(Dialog::Open)
        } else {
            self.open()
        }
    }
    fn open(&mut self) {
        self.dialog = None;
        let file = rfd::FileDialog::new()
            .set_title("기보 열기")
            .add_filter("장기 기보", &["jangi", "gib"])
            .add_filter("장기마루 기보", &["jangi"])
            .add_filter("GIB 기보 한 판", &["gib"])
            .pick_file();
        self.last_tick = Instant::now();
        if let Some(path) = file {
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > records::MAX_SIZE as u64) {
                self.toast("기보가 너무 큽니다.");
                return;
            }
            let is_gib = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("gib"));
            match std::fs::read(path)
                .map_err(|_| "파일을 읽을 수 없습니다.".to_string())
                .and_then(|bytes| records::read_bytes(&bytes, is_gib))
            {
                Ok(game) => {
                    self.start_game(game, true);
                    self.goto(0);
                    self.toast(if is_gib {
                        "GIB 수순을 불러왔습니다. 저장하면 장기마루 기보가 됩니다."
                    } else {
                        "기보를 불러왔습니다."
                    })
                }
                Err(e) => self.toast(e),
            }
        }
    }
    pub(super) fn new_dialog(&mut self) {
        self.setup = self.new_setup();
        for side in [Side::Cho, Side::Han] {
            if self.setup.is_computer(side)
                && self.setup.ai(side).1 == Style::MyeonSang
                && self.setup.formation[side.index()] == 0
            {
                self.setup.formation[side.index()] = 1;
            }
        }
        self.dialog = Some(Dialog::New);
    }
    pub(super) fn undo_dialog(&mut self) {
        if self.game.last() > 0 && !self.reviewing {
            self.dialog = Some(Dialog::Undo);
        }
    }
    pub(super) fn resume(&mut self) {
        self.clear();
        if self.game.cursor < self.game.last() || self.game.result.is_some() {
            self.game.branch();
            self.dirty = true;
            if self.game.result.is_some() {
                self.toast("이미 끝난 국면입니다. 이전 수를 선택해 주세요.");
                self.dialog = None;
                return;
            }
        }
        self.reviewing = false;
        self.dialog = None;
    }
    fn game_preferences(&mut self, ui: &mut Ui) {
        section(ui, "점수 모드");
        if self.select_scoring(ui) {
            self.preferences.scoring = self.setup.scoring;
            self.apply_scoring();
            self.save_preferences();
        }
        let hint = if self.preferences_save_failed {
            "저장하지 못했습니다. 이번 실행에만 적용됩니다."
        } else if !self.editing_game() {
            "다음 대국에 사용할 설정을 저장합니다."
        } else {
            "다음 수부터 적용하고 새 대국의 기본값으로 저장합니다."
        };
        ui.label(RichText::new(hint).font(font(13., false)).color(
            if self.preferences_save_failed {
                RED
            } else {
                GRAY
            },
        ));
    }

    fn setup_panel(&mut self, ui: &mut Ui, editor: bool) {
        ui.spacing_mut().item_spacing.y = 4.;
        section(ui, "대국 방식");
        let modes = [(false, true), (true, false), (false, false), (true, true)];
        let players = (
            self.setup.is_computer(Side::Cho),
            self.setup.is_computer(Side::Han),
        );
        let mut mode = modes.iter().position(|&pair| pair == players).unwrap();
        choices(
            ui,
            &["내가 초", "내가 한", "2인 대국", "컴퓨터끼리"],
            &mut mode,
        );
        let (cho, han) = modes[mode];
        self.setup.set_players(cho, han);
        for side in [Side::Cho, Side::Han] {
            if self.setup.is_computer(side) {
                let (level, style) = self.setup.ai(side);
                section(
                    ui,
                    &format!(
                        "{} 컴퓨터  ·  {}  ·  {}",
                        side.name(),
                        LEVELS[level],
                        style.name()
                    ),
                );
            }
        }
        if !editor {
            for (idx, title) in ["초 차림  ·  왼쪽부터", "한 차림  ·  왼쪽부터"]
                .into_iter()
                .enumerate()
            {
                section(ui, title);
                choices(ui, &FORMATIONS, &mut self.setup.formation[idx]);
            }
        }
        section(ui, "각자 제한 시간");
        let times = [0, 5, 10, 20, 30];
        let mut time = times
            .iter()
            .position(|t| *t == self.setup.minutes)
            .unwrap_or(0);
        choices(ui, &["무제한", "5분", "10분", "20분", "30분"], &mut time);
        self.setup.minutes = times[time];
        ui.label("컴퓨터 이름 아래에서 난이도와 기풍을 바꿀 수 있습니다. 점수 모드는 환경 설정에서 선택하세요.");
        if self.dirty {
            ui.colored_label(RED, "시작하면 저장하지 않은 현재 기보가 사라집니다.");
        }
    }
    fn end(&mut self, reason: End) {
        self.clear();
        self.game.finish(reason);
        self.dirty = true;
        self.dialog = None;
    }
    fn primary(&mut self, ui: &mut Ui, t: &str, ic: Option<Icon>, tone: Tone) -> bool {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 41.), Sense::hover());
        button(ui, r, t, ic, tone, true).clicked()
    }
    pub(super) fn popup(&mut self, ctx: &Context, d: Dialog) {
        use Dialog::*;
        let (title, ok) = match d {
            New => ("새 대국", "대국 시작"),
            FromEditor => ("편집한 판으로 대국", "대국 시작"),
            Preferences => ("환경 설정", "닫기"),
            Sound => ("사운드 설정", "닫기"),
            SoundCredits => ("음원 출처", "사운드 설정으로 돌아가기"),
            Help => ("장기 두는 법", "닫기"),
            Finish => ("대국 종료", ""),
            Scores => ("점수 계산", "닫기"),
            Resign => ("기권하시겠습니까?", "기권"),
            Undo => ("한 수 무르기", "무르기"),
            Note => ("기보 메모", "메모 적용"),
            Open => ("기보 열기", "열기"),
            Continue => ("여기서 계속 두기", "계속 두기"),
            Exit => ("대국을 마칠까요?", "저장 없이 종료"),
        };
        let frame = Frame::new().fill(WHITE).corner_radius(17).inner_margin(24);
        let modal = Modal::new(Id::new("dialog")).frame(frame).show(ctx, |ui| {
            self.dialog_content(ctx, ui, d, title, ok);
        });
        if modal.should_close() {
            self.dialog = None;
        }
    }
    fn dialog_content(&mut self, ctx: &Context, ui: &mut Ui, d: Dialog, title: &str, ok: &str) {
        use Dialog::*;
        if ctx.screen_rect().height() < 730. {
            ui.spacing_mut().item_spacing.y = 4.;
        }
        ui.set_width(if matches!(d, Help | New | FromEditor | SoundCredits) {
            448.
        } else {
            410.
        });
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
        left(
            ui.painter(),
            row.left(),
            row.center().y,
            title,
            21.,
            INK,
            true,
        );
        #[cfg(all(windows, feature = "embedded-engine"))]
        if d == Help
            && button(
                ui,
                rect(row.right() - 236., row.top(), 196., 32.),
                "엔진 소스·라이선스 저장",
                Some(Icon::Folder),
                Tone::Plain,
                true,
            )
            .on_hover_text("Fairy-Stockfish 14.0.1 XQ · GPL v3 · 원본 소스와 신경망 포함")
            .clicked()
        {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("엔진 자료를 저장할 폴더 선택")
                .pick_folder()
            {
                let msg = match engine::export_engine_source(&folder) {
                    Ok(()) => "Fairy-Stockfish-14.0.1-XQ 폴더에 저장했습니다.",
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        "같은 이름의 폴더가 있습니다. 다른 위치를 선택하세요."
                    }
                    Err(_) => "저장 공간과 폴더 쓰기 권한을 확인하세요.",
                };
                rfd::MessageDialog::new()
                    .set_title("장기마루")
                    .set_description(msg)
                    .show();
            }
        }
        if d == Sound
            && button(
                ui,
                rect(row.right() - 139., row.top(), 101., 32.),
                "음원 출처",
                Some(Icon::Notes),
                Tone::Plain,
                true,
            )
            .clicked()
        {
            self.dialog = Some(SoundCredits);
        }
        if button(
            ui,
            rect(row.right() - 32., row.top(), 32., 32.),
            "",
            Some(Icon::Close),
            Tone::Plain,
            true,
        )
        .clicked()
        {
            self.dialog = None;
            return;
        }
        ui.add_space(8.);
        match d {
            New | FromEditor => {
                ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 235.).max(345.))
                    .show(ui, |ui| self.setup_panel(ui, d == FromEditor));
            }
            Scores => self.scoring_details(ui, false),
            Sound => self.sound_settings(ui),
            SoundCredits => {
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() - 200.)
                    .show(ui, |ui| self.sound_credits(ui));
                ui.add_space(10.);
                if self.primary(ui, ok, Some(Icon::Prev), Tone::Primary) {
                    self.dialog = Some(Sound);
                }
                return;
            }
            Preferences => {
                ui.spacing_mut().item_spacing.y = 4.;
                choices(ui, &["대국 설정", "장기판 설정"], &mut self.preferences_tab);
                ui.add_space(6.);
                if self.preferences_tab == 0 {
                    self.game_preferences(ui);
                } else {
                    section(ui, "기물 글자");
                    let mut writing = usize::from(self.style.hangul);
                    choices(ui, &["한자", "한글"], &mut writing);
                    self.style.hangul = writing == 1;
                    section(ui, "장기판 색");
                    choices(
                        ui,
                        &["단풍나무", "밝은 자작나무", "호두나무"],
                        &mut self.style.wood,
                    );
                    ui.add_space(4.);
                    ui.checkbox(&mut self.style.coords, "장기판에 좌표 표시");
                    ui.checkbox(&mut self.style.moves, "이동할 수 있는 자리 표시");
                    ui.checkbox(&mut self.style.last, "마지막 수의 출발점에 초록점 표시");
                    ui.checkbox(&mut self.style.flipped, "장기판 뒤집기");
                }
            }
            Help => {
                section(ui, "기물 움직이기");
                ui.label("내 기물을 누른 뒤 도착점을 누르거나 끌어다 놓으세요. 초가 먼저 둡니다. 궁과 사는 자기 궁성의 선을 따라 한 칸씩 갑니다.");
                ui.label("차는 직선으로, 포는 기물을 하나 넘어 이동합니다. 포는 다른 포를 넘거나 잡을 수 없습니다. 마는 한 칸 직진 후 대각선 한 칸, 상은 한 칸 직진 후 대각선 두 칸을 갑니다. 길목이 막히면 갈 수 없습니다.");
                ui.label("졸과 병은 앞이나 옆으로 한 칸 이동하며 상대 궁성에서는 대각선으로도 전진합니다.");
                ui.label("대국자 옆의 사람·모니터 아이콘으로 초와 한을 각각 사람 또는 컴퓨터로 전환할 수 있습니다.");
                section(ui, "승패와 점수");
                ui.label("외통이면 즉시 승패가 결정됩니다. 두 궁이 마주 보면 빅장을 수락하거나 피하세요. 동일 국면 세 번은 무승부입니다.");
                ui.label("점수 계산을 누르면 방식과 기물별 합계를 볼 수 있습니다. 두 방식 모두 한에 1.5점을 더합니다. 카카오장기 방식은 한쪽 기물 10점 이하 또는 200수에도 자동으로 판정합니다.");
                section(ui, "기보와 단축키");
                ui.label("좌표는 위에서부터 행, 왼쪽부터 열 순서입니다. 맨 아래 행은 0입니다. 기보를 누르면 복기가 시작됩니다.");
                ui.label("←  →   한 수씩 복기       Home / End   처음과 끝\nCtrl+N   새 대국       Ctrl+Z   무르기       Space   한 수 쉼\nCtrl+O   기보 열기     Ctrl+S   기보 저장     Esc   선택 취소");
            }
            Note => {
                ui.label(format!("현재 {}수에 대한 메모", self.game.cursor));
                ui.add(
                    TextEdit::multiline(&mut self.note)
                        .char_limit(512)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY)
                        .hint_text("복기할 때 기억해 둘 내용을 적으세요."),
                );
            }
            Undo => {
                ui.label(
                    if self.game.setup.computer.is_some() && !self.game.setup.autoplay_both {
                        "내가 두기 전으로 돌아갑니다. 컴퓨터의 응수도 함께 취소됩니다."
                    } else {
                        "마지막 한 수를 취소합니다."
                    },
                );
            }
            Open => {
                ui.label("다른 기보를 열면 현재 저장하지 않은 진행 상황이 사라집니다.");
            }
            Continue => {
                ui.label("선택한 수 이후의 기보와 메모가 사라집니다. 이 국면에서 계속 둘까요?");
            }
            Exit => {
                ui.label("저장하지 않은 기보가 있습니다.");
            }
            Resign => {
                ui.label(format!(
                    "{} 기권 · {} 승리로 대국을 마칩니다.",
                    self.game.board().turn.name(),
                    self.game.board().turn.other().name()
                ));
            }
            Finish => {
                self.scoring_details(ui, true);
                if self.primary(ui, "점수로 판정", Some(Icon::Graph), Tone::Outline) {
                    self.end(End::Points)
                }
                if self.game.setup.computer.is_none()
                    && self.primary(ui, "합의 무승부", None, Tone::Outline)
                {
                    self.end(End::Draw)
                }
                if self.primary(ui, "기권", Some(Icon::Flag), Tone::Danger) {
                    self.dialog = Some(Resign)
                }
                return;
            }
        }
        ui.add_space(10.);
        if matches!(d, Help | Preferences | Sound | Scores) {
            if self.primary(ui, ok, None, Tone::Primary) {
                self.dialog = None
            }
            return;
        }
        if self.dirty
            && matches!(d, Exit | Continue | Open | New | FromEditor)
            && self.primary(ui, "현재 기보 저장", Some(Icon::Save), Tone::Outline)
            && self.save()
            && d == Exit
        {
            self.allow_exit = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::hover());
        let cancel = rect(bar.left(), bar.top(), bar.width() * 0.38, bar.height());
        if button(ui, cancel, "취소", None, Tone::Outline, true).clicked() {
            self.dialog = None;
            return;
        }
        let submit = Rect::from_min_max(cancel.right_top() + vec2(9., 0.), bar.max);
        if button(
            ui,
            submit,
            ok,
            None,
            if matches!(d, Resign | Exit) {
                Tone::Danger
            } else {
                Tone::Primary
            },
            true,
        )
        .clicked()
        {
            self.dialog = None;
            match d {
                New => self.start_game(Game::new(self.setup), false),
                FromEditor => {
                    self.start_game(Game::from_board(self.setup, self.edit), false);
                    self.dirty = true;
                }
                Open => self.open(),
                Continue => self.resume(),
                Resign => self.end(End::Resigned),
                Undo => {
                    self.clear();
                    self.game.undo();
                    self.dirty = true;
                }
                Exit => {
                    self.allow_exit = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Note => {
                    self.game.positions[self.game.cursor].note = self.note.trim().to_string();
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }
}
