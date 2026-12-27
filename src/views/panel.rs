use super::*;

#[derive(Clone, Copy, Hash)]
enum AiOption {
    Level,
    Opening,
}

impl Desktop {
    pub(super) fn game_panel(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let small = r.height() < 655.;
        let gap = if small { 12. } else { 18. };
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let mode = if self.reviewing {
            "기보 복기"
        } else if self.game.setup.autoplay_both {
            "컴퓨터끼리"
        } else if self.game.setup.computer.is_some() {
            "컴퓨터 대국"
        } else {
            "2인 대국"
        };
        left(
            &p,
            x + 1.,
            y + 20.,
            mode,
            if w < 342. { 19. } else { 22. },
            INK,
            true,
        );
        if button(
            ui,
            rect(r.right() - 113., y, 113., 41.),
            "새 대국",
            Some(Icon::Plus),
            Tone::Primary,
            true,
        )
        .on_hover_text("Ctrl+N")
        .clicked()
        {
            self.new_dialog()
        }
        let players = rect(x, y + 42. + gap, w, if small { 174. } else { 212. });
        self.players(ui, players);
        let controls = rect(
            x,
            r.bottom() - if small { 61. } else { 73. },
            w,
            if small { 61. } else { 73. },
        );
        let info = rect(
            x,
            players.bottom() + gap,
            w,
            controls.top() - players.bottom() - 2. * gap,
        );
        self.record(ui, info);
        self.controls(ui, controls);
    }
    fn ai_picker(&mut self, ui: &mut Ui, side: Side, option: AiOption, r: Rect) {
        let (level, style) = self.game.setup.ai(side);
        let (title, label, mut index) = match option {
            AiOption::Level => ("난이도", LEVELS[level], level),
            AiOption::Opening => ("기풍", style.name(), style as usize),
        };
        let active = self.editing_game();
        let id = ui.make_persistent_id(("ai_picker", side.index(), option));
        let response = hit(ui, r, active);
        let p = ui.painter();
        if !active {
            if ui.memory(|m| m.is_popup_open(id)) {
                ui.memory_mut(|m| m.close_popup());
            }
            center(p, r, label, 13., GRAY, false);
            return;
        }
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let open = ui.memory(|m| m.is_popup_open(id));
        p.rect_filled(
            r,
            5,
            if open || response.hovered() {
                rgb(0xcce8dd)
            } else {
                MINT
            },
        );
        center(p, r.translate(vec2(-6., 0.)), label, 13., JADE, true);
        let arrow = r.right_center() - vec2(10., 0.);
        for dx in [-3., 3.] {
            line(p, arrow + vec2(dx, -1.), arrow + vec2(0., 2.), 1.5, JADE);
        }
        if !open {
            response.on_hover_text(format!("{} {title} 변경", side.name()));
            return;
        }
        let picked =
            popup_below_widget(ui, id, &response, PopupCloseBehavior::CloseOnClick, |ui| {
                match option {
                    AiOption::Level => {
                        ui.set_width(328.);
                        section(
                            ui,
                            &format!(
                                "{} 난이도  ·  Stockfish 레벨 {}",
                                side.name(),
                                engine::SKILL_LEVELS[level]
                            ),
                        );
                        choices(ui, &LEVELS, &mut index)
                    }
                    AiOption::Opening => {
                        ui.set_width(238.);
                        section(ui, &format!("{} 기풍  ·  초반 20수에 적용", side.name()));
                        choices(ui, &Style::ALL.map(Style::name), &mut index)
                    }
                }
            });
        if picked == Some(true) {
            // 불러온 기보의 나머지 설정은 새 대국 기본값에 덮어쓰지 않는다.
            let (saved_level, saved_style) = self.preferences.ai(side);
            match option {
                AiOption::Level => {
                    self.apply_ai(side, index, style);
                    self.preferences.set_ai(side, index, saved_style);
                }
                AiOption::Opening => {
                    self.apply_ai(side, level, Style::ALL[index]);
                    self.preferences
                        .set_ai(side, saved_level, Style::ALL[index]);
                }
            }
            self.save_preferences();
            if self.preferences_save_failed {
                self.toast("설정을 저장하지 못했습니다. 이번 실행에만 적용됩니다.");
            }
        }
    }
    fn players(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        card(&p, r);
        let b = self.game.board();
        let score_h = if r.height() < 200. { 36. } else { 42. };
        let row = (r.height() - score_h) * 0.5;
        let radius = if row < 80. { 20. } else { 23. };
        let mut toggle = None;
        for top in [true, false] {
            let side = if top != self.style.flipped {
                Side::Han
            } else {
                Side::Cho
            };
            let ai = self.game.setup.is_computer(side);
            // 직전 응수에 사용된 엔진은 해당 수를 둔 쪽에만 표시한다.
            let last_engine = if side == b.turn {
                None
            } else {
                self.last_engine
            };
            let name = if ai {
                match last_engine {
                    Some(engine::EngineSource::FairyStockfish) => "Stockfish",
                    Some(engine::EngineSource::BuiltIn) => "자체 AI",
                    None => "컴퓨터",
                }
            } else if self.game.setup.computer.is_some() {
                "나"
            } else if side == Side::Cho {
                "대국자 1"
            } else {
                "대국자 2"
            };
            let playing = side == b.turn
                && (self.game.result.is_none() || self.game.cursor != self.game.last());
            let tint = if side == Side::Cho {
                rgb(0xecefff)
            } else {
                rgb(0xfbece7)
            };
            let c = side_color(side);
            let x = r.left();
            let y = r.top() + row * if top { 0.5 } else { 1.5 };
            let o = pos2(x + 15. + radius, y);
            if playing {
                let band = rect(x + 1., y - row * 0.5 + 1., r.width() - 2., row - 2.);
                let rad = if top {
                    CornerRadius {
                        nw: 14,
                        ne: 14,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    CornerRadius::ZERO
                };
                p.rect_filled(
                    band,
                    rad,
                    if side == Side::Cho {
                        rgb(0xf1f9f5)
                    } else {
                        rgb(0xfff7f5)
                    },
                );
                p.rect_filled(rect(x, y - 18., 4., 36.), 3, c);
            }
            p.circle_filled(o, radius, tint);
            p.circle_stroke(o, radius, Stroke::new(1_f32, c.gamma_multiply(0.29)));
            board::glyph(
                &p,
                o,
                radius,
                Piece {
                    side,
                    kind: Kind::King,
                },
                self.style.hangul,
                board::stone_color(side),
            );
            let tx = o.x + radius + if r.width() < 332. { 6. } else { 11. };
            let offset = if !ai {
                13.
            } else if row < 80. {
                19.
            } else {
                23.
            };
            let txt = left(
                &p,
                tx,
                y - offset,
                name,
                if ai && row < 80. { 15. } else { 17. },
                INK,
                true,
            );
            if ai {
                let (level, _) = self.game.setup.ai(side);
                self.ai_picker(ui, side, AiOption::Level, rect(tx, y - 10., 63., 20.));
                self.ai_picker(
                    ui,
                    side,
                    AiOption::Opening,
                    rect(tx + 67., y - 10., 50., 20.),
                );
                hit(ui, txt, false).on_hover_ui(|ui| {
                    match last_engine {
                        Some(engine::EngineSource::FairyStockfish) => ui.label(format!(
                            "직전 응수  ·  Fairy-Stockfish 레벨 {}",
                            engine::SKILL_LEVELS[level]
                        )),
                        Some(engine::EngineSource::BuiltIn) => ui.label(
                            "Fairy-Stockfish를 실행할 수 없거나 응답에 문제가 있으면 자체 AI가 대신 둡니다. 남은 시간이 짧을 때도 자체 AI를 사용합니다.",
                        ),
                        None => ui.label("동봉된 Fairy-Stockfish를 우선 사용합니다. 응수 후 사용한 엔진이 표시됩니다."),
                    };
                });
            }
            let pts = format!("{}점", b.score(side));
            let desc = left(&p, tx, y + offset, pts, 14., GRAY, false);
            if b.in_check(side) {
                left(&p, desc.right() + 9., y + offset, "장군", 14., RED, true);
            } else if b.facing() && playing {
                left(&p, desc.right() + 9., y + offset, "빅장", 14., RED, true);
            } else if side == Side::Han {
                left(
                    &p,
                    desc.right() + 8.,
                    y + offset,
                    format!("+ 덤 {}", points(HAN_BONUS_HALF)),
                    12.,
                    GRAY,
                    false,
                );
            }
            let switch = rect(r.right() - 51., y - 19., 38., 38.);
            let editable = self.editing_game();
            let response = button(
                ui,
                switch,
                "",
                Some(if ai { Icon::Monitor } else { Icon::Human }),
                if ai { Tone::Selected } else { Tone::Outline },
                editable,
            );
            if editable {
                let target = if ai {
                    "사람이 두기"
                } else {
                    "컴퓨터가 두기"
                };
                if response
                    .on_hover_text(format!("{} · {target}", side.name()))
                    .clicked()
                {
                    toggle = Some(side);
                }
            }
            let time = clock(self.game.clock()[side.index()], self.game.setup.minutes);
            let clock = label(
                &p,
                pos2(switch.left() - 13., y - 12.),
                Align2::RIGHT_CENTER,
                time,
                19.,
                if playing { c } else { INK },
                true,
            );
            if r.width() > 340. {
                icon(
                    &p,
                    Icon::Clock,
                    pos2(clock.left() - 13., clock.center().y),
                    16.,
                    if playing { c } else { LIGHT },
                );
            }
            if playing {
                let caption = if self.reviewing {
                    "차례"
                } else if ai {
                    "생각 중"
                } else {
                    "둘 차례"
                };
                let tag = rect(clock.right() - 56., y + 3., 56., 21.);
                p.rect_filled(tag, 6, c);
                center(&p, tag, caption, 12., WHITE, true);
            }
        }
        if let Some(side) = toggle {
            let switched = |s| self.game.setup.is_computer(s) != (side == s);
            self.set_players(switched(Side::Cho), switched(Side::Han));
        }
        line(
            &p,
            pos2(r.left() + 1., r.top() + row),
            pos2(r.right() - 1., r.top() + row),
            1.,
            LINE,
        );
        self.score_bar(ui, rect(r.left(), r.bottom() - score_h, r.width(), score_h));
    }
    fn controls(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        if self.reviewing {
            let w = (r.width() - 9.) * 0.5;
            let back = rect(r.left(), r.top(), w, r.height());
            if button(ui, back, "최종 국면", Some(Icon::End), Tone::Outline, true).clicked() {
                self.goto(self.game.last());
                self.reviewing = false;
            }
            if button(
                ui,
                back.translate(vec2(w + 9., 0.)),
                "여기서 계속",
                Some(Icon::Play),
                Tone::Primary,
                true,
            )
            .clicked()
            {
                if self.game.cursor < self.game.last() {
                    self.dialog = Some(Dialog::Continue)
                } else {
                    self.resume()
                }
            }
            return;
        }
        let thinking = self.game.ai_turn();
        let over = self.game.result.is_some();
        let pass = if self.game.board().facing() {
            "빅장 수락"
        } else {
            "한 수 쉼"
        };
        let list = if over {
            [
                (Icon::Undo, "무르기", self.game.last() > 0),
                (Icon::Play, "복기", true),
                (Icon::Save, "저장", true),
                (Icon::Flip, "판 뒤집기", true),
            ]
        } else {
            [
                (Icon::Undo, "무르기", self.game.last() > 0),
                (Icon::Pass, pass, !thinking && self.game.can_pass()),
                (Icon::Hint, "힌트", !thinking),
                (Icon::Flag, "대국 종료", !thinking),
            ]
        };
        let width = (r.width() - 24.) / 4.;
        for (i, (ic, t, ok)) in list.into_iter().enumerate() {
            let cell = rect(
                r.left() + i as f32 * (width + 8.),
                r.top(),
                width,
                r.height(),
            );
            let res = hit(ui, cell, ok);
            let color = if !ok {
                rgb(0xa9b3af)
            } else if i == 3 && !over {
                RED
            } else if i == 2 && !over {
                JADE
            } else {
                INK
            };
            p.rect_filled(cell, 11, if res.hovered() && ok { MINT } else { WHITE });
            border(&p, cell, 11, LINE);
            icon(&p, ic, cell.center() - vec2(0., 11.), 22., color);
            center(&p, cell.translate(vec2(0., 13.)), t, 13.5, color, true);
            if res.clicked() {
                match i {
                    0 => self.undo_dialog(),
                    1 if over => self.goto(0),
                    1 => self.play(Action::Pass),
                    2 if over => {
                        self.save();
                    }
                    2 => {
                        self.analysis = true;
                        self.selected = None;
                        if self.suggestions.is_empty() {
                            self.start_search(false, ui.ctx())
                        } else {
                            self.arrow = Some(self.suggestions[0].0)
                        }
                    }
                    _ if over => self.style.flipped = !self.style.flipped,
                    _ => self.dialog = Some(Dialog::Finish),
                }
            }
        }
    }
    fn record(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        card(&p, r);
        let top = r.top();
        let x = r.left();
        let head = if r.height() < 250. { 44. } else { 53. };
        let bottom = r.bottom() - head;
        let w = (r.width() - 60.) / 2.;
        line(
            &p,
            pos2(x, top + head),
            pos2(r.right(), top + head),
            1.,
            LINE,
        );
        let ply = self.game.cursor;
        let count = match self.game.scoring() {
            Scoring::Kakao if ply <= MOVE_LIMIT => format!("기보 {ply}/{MOVE_LIMIT}수"),
            Scoring::Kakao => format!("연장 {ply}수"),
            Scoring::Standard => format!("기보  {ply}수"),
        };
        for (i, (t, ic)) in [(count, Icon::Record), ("수 분석".to_string(), Icon::Graph)]
            .into_iter()
            .enumerate()
        {
            let tab = rect(x + 10. + w * i as f32, top, w, head);
            let res = hit(ui, tab, true);
            let active = self.analysis == (i == 1);
            let c = if active || res.hovered() { JADE } else { GRAY };
            let tw = p.layout_no_wrap(t.clone(), font(15., true), c).size().x;
            icon(&p, ic, tab.center() - vec2(tw / 2. + 4., 0.), 18., c);
            center(&p, tab.translate(vec2(13., 0.)), t, 15., c, true);
            if active {
                p.rect_filled(
                    rect(tab.left() + 7., tab.bottom() - 2., tab.width() - 14., 3.),
                    2,
                    JADE,
                );
            }
            if res.clicked() {
                self.analysis = i == 1;
                self.arrow = None;
                if self.analysis {
                    self.autoplay = None;
                    if !self.game.ai_turn() || self.reviewing {
                        if self.suggestions.is_empty() {
                            self.start_search(false, ui.ctx())
                        } else {
                            self.arrow = Some(self.suggestions[0].0)
                        }
                    }
                }
            }
        }
        if button(
            ui,
            rect(r.right() - 48., top + (head - 34.) / 2., 35., 34.),
            "",
            Some(Icon::Notes),
            Tone::Plain,
            true,
        )
        .on_hover_text("현재 수 메모")
        .clicked()
        {
            self.note = self.game.here().note.clone();
            self.dialog = Some(Dialog::Note);
        }
        let mut inner = rect(
            x + 12.,
            top + head + 7.,
            r.width() - 24.,
            bottom - top - head - 14.,
        );
        if let Some(result) = self
            .game
            .result
            .filter(|_| self.game.cursor == self.game.last())
        {
            let banner = rect(inner.left(), inner.top(), inner.width(), 32.);
            p.rect_filled(banner, 6, MINT);
            center(&p, banner, self.result_label(result), 14., JADE, true);
            inner.min.y += 36.;
        }
        if !self.game.here().note.is_empty() && inner.height() > 106. {
            let nr = rect(inner.left(), inner.bottom() - 28., inner.width(), 28.);
            p.rect_filled(nr, 6, rgb(0xfff7df));
            let t = self.game.here().note.chars().take(19).collect::<String>();
            left(&p, nr.left() + 8., nr.center().y, t, 13., INK, false);
            if hit(ui, nr, true).clicked() {
                self.note = self.game.here().note.clone();
                self.dialog = Some(Dialog::Note)
            }
            inner.max.y -= 32.;
        }
        if self.analysis {
            self.analysis_area(ui, inner);
        } else if self.game.last() == 0 {
            let o = inner.center();
            if inner.height() >= 146. {
                let a = o - vec2(0., 32.);
                let muted = rgb(0xc5d6cd);
                p.circle_filled(a, 44., rgb(0xf2f6f2));
                for j in [-1., 0., 1.] {
                    line(
                        &p,
                        a + vec2(j * 17., -29.),
                        a + vec2(j * 17., 29.),
                        1.2,
                        muted,
                    );
                    line(
                        &p,
                        a + vec2(-29., j * 17.),
                        a + vec2(29., j * 17.),
                        1.2,
                        muted,
                    );
                }
                for (off, side, c) in [
                    (vec2(12., -9.), Side::Han, rgb(0xbb9188)),
                    (vec2(-9., 9.), Side::Cho, rgb(0x8195c5)),
                ] {
                    let q = a + off;
                    let pts = (0..8)
                        .map(|i| {
                            q + Vec2::angled((i as f32 + 0.5) * std::f32::consts::FRAC_PI_4) * 18.
                        })
                        .collect();
                    p.add(Shape::convex_polygon(pts, WHITE, Stroke::new(1.4_f32, c)));
                    board::glyph(
                        &p,
                        q,
                        16.5,
                        Piece {
                            side,
                            kind: Kind::King,
                        },
                        self.style.hangul,
                        c,
                    );
                }
            }
            let offset = if inner.height() >= 146. { 36. } else { 0. };
            if self.game.result.is_none() {
                let msg = if self.game.ai_turn() {
                    "컴퓨터가 첫 수를 생각 중입니다".to_owned()
                } else {
                    format!("{}의 기물을 선택해 주세요", self.game.board().turn.name())
                };
                center(
                    &p,
                    inner.translate(vec2(0., offset - 5.)),
                    msg,
                    15.,
                    GRAY,
                    true,
                );
                if inner.height() > 100. {
                    center(
                        &p,
                        inner.translate(vec2(0., offset + 21.)),
                        "첫 수부터 기보가 기록됩니다",
                        13.5,
                        GRAY,
                        false,
                    );
                }
            }
        } else {
            let mut go = None;
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ScrollArea::vertical()
                    .id_salt("record-list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for n in 1..=self.game.last() {
                            let (row, res) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 32.),
                                Sense::click(),
                            );
                            if !ui.is_rect_visible(row) && n != self.game.cursor.max(1) {
                                continue;
                            }
                            let p = ui.painter();
                            let prev = &self.game.positions[n - 1].board;
                            let entry = &self.game.positions[n];
                            let selected = self.game.cursor == n;
                            if selected || res.hovered() {
                                p.rect_filled(row, 7, if selected { MINT } else { BG });
                            }
                            if self.scroll_to_cursor
                                && (selected || n == 1 && self.game.cursor == 0)
                            {
                                res.scroll_to_me(Some(Align::Center));
                                self.scroll_to_cursor = false;
                            }
                            let y = row.center().y;
                            label(
                                p,
                                pos2(row.left() + 35., y),
                                Align2::RIGHT_CENTER,
                                n,
                                13.,
                                GRAY,
                                false,
                            );
                            left(
                                p,
                                row.left() + 52.,
                                y,
                                prev.turn.name(),
                                14.,
                                side_color(prev.turn),
                                true,
                            );
                            let desc = match entry.action {
                                Some(Action::Play(m)) => notation(prev, m),
                                _ => "한 수 쉼".into(),
                            };
                            left(p, row.left() + 85., y, desc, 15., INK, selected);
                            if !entry.note.is_empty() {
                                icon(p, Icon::Notes, pos2(row.right() - 56., y), 16., JADE)
                            }
                            if entry.board.in_check(entry.board.turn) {
                                label(
                                    p,
                                    pos2(row.right() - 9., y),
                                    Align2::RIGHT_CENTER,
                                    "장군",
                                    13.,
                                    RED,
                                    true,
                                );
                            } else if let Some(Action::Play(m)) = entry.action {
                                if let Some(pc) = prev.cells[m.to] {
                                    label(
                                        p,
                                        pos2(row.right() - 9., y),
                                        Align2::RIGHT_CENTER,
                                        format!("× {}", korean(pc)),
                                        13.,
                                        GRAY,
                                        false,
                                    );
                                }
                            }
                            if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                go = Some(n)
                            }
                        }
                    });
            });
            if let Some(n) = go {
                self.goto(n)
            }
        }
        line(&p, pos2(x, bottom), pos2(r.right(), bottom), 1., LINE);
        let nav_w = (r.width() - 94.) / 5.;
        let n = self.game.cursor;
        let last = self.game.last();
        let play = if self.autoplay.is_some() {
            Icon::Pause
        } else {
            Icon::Play
        };
        for (k, (ic, t, ok)) in [
            (Icon::Start, "처음으로", n > 0),
            (Icon::Prev, "이전 수", n > 0),
            (play, "자동 복기", last > 0),
            (Icon::Next, "다음 수", n < last),
            (Icon::End, "마지막 수", n < last),
        ]
        .into_iter()
        .enumerate()
        {
            let slot = rect(
                x + 9. + k as f32 * nav_w,
                bottom + (head - 34.) * 0.5,
                nav_w,
                34.,
            );
            if button(ui, slot, "", Some(ic), Tone::Plain, ok)
                .on_hover_text(t)
                .clicked()
            {
                match k {
                    0 => self.goto(0),
                    1 => self.goto(n - 1),
                    3 => self.goto(n + 1),
                    4 => self.goto(last),
                    _ => {
                        if self.autoplay.is_some() {
                            self.autoplay = None
                        } else {
                            self.goto(if n == last { 0 } else { n });
                            self.autoplay = Some(Instant::now() + Duration::from_millis(850));
                        }
                    }
                }
            }
        }
        let flip = rect(r.right() - 73., bottom + (head - 34.) * 0.5, 64., 34.);
        line(
            &p,
            flip.left_center() - vec2(5., 9.),
            flip.left_center() - vec2(5., -9.),
            1.,
            LINE,
        );
        if button(ui, flip, "회전", Some(Icon::Flip), Tone::Plain, true)
            .on_hover_text("판 뒤집기")
            .clicked()
        {
            self.style.flipped = !self.style.flipped
        }
    }

    fn analysis_area(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        if self.search.is_some() {
            center(&p, r, "수를 계산하고 있습니다…", 15., JADE, true);
        } else if self.suggestions.is_empty() {
            if button(
                ui,
                Rect::from_center_size(r.center(), vec2(166., 40.)),
                "현재 국면 분석",
                Some(Icon::Graph),
                Tone::Outline,
                true,
            )
            .clicked()
            {
                self.start_search(false, ui.ctx())
            }
        } else {
            let tall = r.height() > 162.;
            let h = ((r.height() - if tall { 41. } else { 0. }) / 3.).min(49.);
            if tall {
                left(
                    &p,
                    r.left() + 4.,
                    r.top() + 17.,
                    format!(
                        "{}의 추천 수  ·  예상 점수 차",
                        self.game.board().turn.name()
                    ),
                    14.,
                    GRAY,
                    false,
                );
            }
            for (idx, &(m, score)) in self.suggestions.iter().enumerate() {
                let row = rect(
                    r.left(),
                    r.top() + if tall { 37. } else { 0. } + h * idx as f32,
                    r.width(),
                    h - 3.,
                );
                let res = hit(ui, row, true);
                if self.arrow == Some(m) || res.hovered() {
                    p.rect_filled(row, 7, MINT);
                }
                let y = row.center().y;
                left(&p, row.left() + 12., y, idx + 1, 14., GRAY, true);
                left(
                    &p,
                    row.left() + 48.,
                    y,
                    notation(&self.game.board(), m),
                    15.,
                    INK,
                    true,
                );
                let points = if score > 29000 {
                    "외통".into()
                } else if score < -29000 {
                    "패세".into()
                } else {
                    format!("{:+.1}", score as f32 / 100.)
                };
                label(
                    &p,
                    pos2(row.right() - 12., y),
                    Align2::RIGHT_CENTER,
                    points,
                    15.,
                    JADE,
                    true,
                );
                if res.clicked() {
                    self.selected = None;
                    self.arrow = Some(m);
                }
            }
            if r.height() > 236. {
                center(
                    &p,
                    rect(r.left(), r.bottom() - 36., r.width(), 32.),
                    "수를 누르면 장기판에 표시됩니다",
                    13.,
                    GRAY,
                    false,
                );
            }
        }
    }
}
